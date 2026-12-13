//! A player's end of the match (D11; the Unity port's `MatchClient`).

use crate::contact_watch::ContactWatch;
use crate::net_rules::NetRules;
use crate::snapshot_entries::SnapshotEntries;
use crate::snapshot_history::SnapshotHistory;
use crate::wire_codec::WireCodec;
use indexmap::IndexMap;
use shoal_net::Transport;
use sim::input_frame::InputFrame;
use sim::input_source::InputSource;
use sim::match_config::MatchConfig;
use sim::match_sim::MatchSim;
use sim::match_state::MatchPhase;
use sim::player_state::{Cause, PlayerAction, PlayerBody};
use sim::prop_state::PropBody;
use sim::sim_event::{EventKind, SimEvent};
use sim::sim_math::SimMath;
use sim::snapshot_field::{field, SnapValue, Snapshot};
use sim::vec2i::Vec2i;
use sim::vec3::Vec3;
use std::collections::VecDeque;
use std::sync::Arc;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reconciled {
    NothingNew,
    Trusted,
    Rewound,
}

struct Noted {
    seat: Snapshot,
    props: Vec<Arc<Snapshot>>,
    railing_hp: SnapValue,
    bonuses: SnapValue,
}

/// Over an instant wire, no lead nor delay: the view is the host's snapshot of the same beat.
pub struct MatchClient {
    pub config: Arc<MatchConfig>,
    /// Ask it what the data and the ship are, never what a seat does.
    pub sim: MatchSim,
    /// -1 to only watch.
    pub seat: i32,
    /// What the scene draws away over `correction_time` (D12).
    pub correction: Vec3,
    pub how_reconciled: Reconciled,
    /// R7.
    pub resim_ticks: i32,
    rules: NetRules,
    wire: Box<dyn Transport + Send>,
    host: i32,
    codec: WireCodec,
    watch: ContactWatch,
    source: Option<Box<dyn InputSource>>,
    history: SnapshotHistory,
    /// Ticks; none over an instant wire.
    lead_ticks: i32,
    slack_ticks: i32,
    interp_ticks: i32,
    /// The next tick a frame is sampled for: the prediction is stepped up to it.
    sampled: i32,
    /// From the oldest a reset or a packet needs.
    frames: IndexMap<i32, InputFrame>,
    last_frame: Option<InputFrame>,
    /// What a trusted prediction could get wrong unseen (other seats are `ContactWatch`'s).
    predicted: IndexMap<i32, Noted>,
    reset_from: i32,
    ack: i32,
    /// Ticks to sample beyond this beat's one (positive), or beats to hold (negative).
    shift: i32,
    /// The first tick sent at the lead the last shift set: a report of an older frame predates it.
    settle_from: i32,
    view_tick: i32,
    /// Events of later ticks wait for a snapshot.
    events_through: i32,
    pending: VecDeque<Arc<Snapshot>>,
    view: Arc<Snapshot>,
}

impl MatchClient {
    /// `from`: a snapshot a tool jumped it to (`MatchJump`); `codec`: a tool's, or the match's.
    #[expect(
        clippy::too_many_arguments,
        reason = "the C# constructor's arguments, in its order"
    )]
    pub fn new(
        match_config: &Arc<MatchConfig>,
        net_rules: NetRules,
        wire: Box<dyn Transport + Send>,
        host_peer: i32,
        own_seat: i32,
        source: Option<Box<dyn InputSource>>,
        from: Option<&Snapshot>,
        codec: Option<WireCodec>,
    ) -> MatchClient {
        let codec = codec
            .unwrap_or_else(|| WireCodec::new(&WireCodec::match_hash(match_config, &net_rules)));
        let instant = wire.instant();
        let lead_ticks = if instant { 0 } else { net_rules.lead_ticks() };
        let slack_ticks = if instant { 0 } else { net_rules.slack_ticks() };
        let interp_ticks = if instant { 0 } else { net_rules.interp_ticks() };
        let mut sim = match from {
            Some(from) if !from.is_empty() => MatchSim::from_snapshot(from, match_config),
            _ => MatchSim::create(match_config),
        };
        let watch = ContactWatch::new(match_config, &sim.schedule);
        let sampled = sim.state.tick;
        let history = SnapshotHistory::new(sim.snapshot());
        let mut client = MatchClient {
            config: Arc::clone(match_config),
            sim,
            seat: own_seat,
            correction: Vec3::ZERO,
            how_reconciled: Reconciled::NothingNew,
            resim_ticks: 0,
            rules: net_rules,
            wire,
            host: host_peer,
            codec,
            watch,
            source,
            history,
            lead_ticks,
            slack_ticks,
            interp_ticks,
            sampled,
            frames: IndexMap::new(),
            last_frame: None,
            predicted: IndexMap::new(),
            reset_from: sampled,
            ack: -1,
            shift: 0,
            settle_from: 0,
            view_tick: sampled - interp_ticks,
            events_through: -1,
            pending: VecDeque::new(),
            view: Arc::new(Snapshot::new()),
        };
        client.note_prediction(None);
        client.view = Arc::new(client.compose(Vec::new()));
        client
    }

    /// Its tick the prediction's.
    pub fn view(&self) -> &Arc<Snapshot> {
        &self.view
    }

    pub fn is_over(&self) -> bool {
        phase_of(&self.view) == MatchPhase::Ended as i32
    }

    pub fn host_tick(&self) -> i32 {
        field(self.history.newest(), "tick").as_i32()
    }

    /// The first half of a beat: this seat's frames for the ticks the lead runs to, sent to the host.
    pub fn sample(&mut self) {
        let newest = Arc::clone(self.history.newest());
        if self.seat < 0 || phase_of(&newest) == MatchPhase::Ended as i32 {
            return;
        }

        let mut ticks = 1;
        if self.shift > 0 {
            ticks += self.shift;
            self.shift = 0;
        } else if self.shift < 0 {
            ticks = 0;
            self.shift += 1;
        }

        let cap = field(&newest, "tick").as_i32() + self.rules.prediction_cap_ticks();
        let mut made = false;
        for _ in 0..ticks {
            if self.sampled >= cap {
                break;
            }

            let sampled = self
                .source
                .as_mut()
                .and_then(|source| source.next_frame(self.sampled));
            let frame = sampled.unwrap_or_else(|| self.repeat(self.sampled));
            self.frames.insert(self.sampled, frame);
            self.last_frame = Some(frame);
            self.sampled += 1;
            made = true;
        }

        if made {
            self.send();
        }
    }

    /// The second half of a beat; returns the events the view reached.
    pub fn step(&mut self) -> Vec<SimEvent> {
        self.correction = Vec3::ZERO;
        self.resim_ticks = 0;
        self.how_reconciled = Reconciled::NothingNew;
        let newer = self.receive();
        if newer {
            let newest = Arc::clone(self.history.newest());
            self.reconcile(&newest);
        }

        while self.seat >= 0 && self.sim.state.tick < self.sampled && !self.sim.is_over() {
            self.step_prediction(self.sim.state.tick);
        }

        self.view_tick += 1;
        if newer {
            let behind = self.host_tick() - self.interp_ticks - self.view_tick;
            if SimMath::abs_i32(behind) > self.interp_ticks {
                self.view_tick += behind;
            } else if SimMath::abs_i32(behind) >= 2 {
                self.view_tick += SimMath::sign_i32(behind);
            }
        }

        let mut events = Vec::new();
        let mut reached = Vec::new();
        while self
            .pending
            .front()
            .is_some_and(|entry| field(entry, "tick").as_i32() < self.view_tick)
        {
            let entry = self.pending.pop_front().expect("a pending event");
            events.push(SimEvent::from_dict(&entry));
            reached.push(entry);
        }

        self.view = Arc::new(self.compose(reached));
        if let Some(source) = self.source.as_mut() {
            let pose = self
                .sim
                .schedule
                .pose_at(field(&self.view, "tick").as_i32());
            source.observe(&self.view, &pose);
        }

        events
    }

    /// True when one is newer than any before.
    fn receive(&mut self) -> bool {
        let mut newer = false;
        for packet in self.wire.receive() {
            if packet.peer != self.host {
                continue;
            }

            let Some(got) = self.codec.decode_snapshot(&packet.bytes) else {
                continue;
            };
            if !readable(&got.snapshot) || !self.history.add(&got.snapshot) {
                continue;
            }

            newer = true;
            let tick = field(&got.snapshot, "tick").as_i32();
            for entry in field(&got.snapshot, "events").as_records().iter() {
                if field(entry, "tick").as_i32() > self.events_through {
                    self.pending.push_back(Arc::clone(entry));
                }
            }

            self.events_through = SimMath::max_i32(self.events_through, tick - 1);
            self.ack = SimMath::max_i32(self.ack, got.ack);
            if got.heard >= self.settle_from {
                self.keep_lead(got.early);
            }
        }

        newer
    }

    /// Shifts the sampling so a frame arrives mid-band, when the one just heard of fell outside it.
    fn keep_lead(&mut self, early: i32) {
        let most = self.lead_ticks + self.slack_ticks;
        if early >= self.lead_ticks && early <= most {
            return;
        }

        self.shift = ((self.lead_ticks + most) >> 1) - early;
        self.settle_from = self.sampled + SimMath::max_i32(self.shift, 0);
    }

    /// Trusts the prediction, or resets to the snapshot and re-runs this seat's frames from its tick.
    fn reconcile(&mut self, newest: &Arc<Snapshot>) {
        let from = field(newest, "tick").as_i32();
        let reached = self.sim.state.tick;
        if self.trusted(newest) {
            self.how_reconciled = Reconciled::Trusted;
        } else {
            self.how_reconciled = Reconciled::Rewound;
            let was = self.own_pos();
            self.sim.restore(newest);
            self.reset_from = from;
            self.predicted.clear();
            self.note_prediction(Some(field(newest, "props").as_records()));
            for tick in from..reached {
                if self.sim.is_over() {
                    break;
                }

                self.step_prediction(tick);
            }

            self.resim_ticks = SimMath::max_i32(reached - from, 0);
            // After a stall, behind a snapshot the sampling had not reached, it is drawn smooth too.
            if reached >= from || self.sampled < from {
                self.correction = self.own_pos() - was;
            }
        }

        self.predicted.retain(|tick, _| *tick >= from);
        let oldest = SimMath::min_i32(
            from,
            SimMath::max_i32(self.ack + 1, self.sampled - self.rules.input_redundancy),
        );
        self.frames.retain(|tick, _| *tick >= oldest);
    }

    /// It agreed at the snapshot's tick, was reset under `trust_limit` ago, and nothing came near.
    fn trusted(&mut self, newest: &Arc<Snapshot>) -> bool {
        let from = field(newest, "tick").as_i32();
        let reached = self.sim.state.tick;
        if self.seat < 0 || reached <= from || phase_of(newest) == MatchPhase::Ended as i32 {
            return false;
        }

        if self.sim.is_over() || from - self.reset_from >= self.rules.trust_ticks() {
            return false;
        }

        match self.predicted.get(&from) {
            Some(then) if self.agrees(newest, then) => {}
            _ => return false,
        }

        let path: Vec<Vec3> = (from..reached + 1)
            .map(|tick| field(&self.predicted[&tick].seat, "pos").as_vec3())
            .collect();
        let here = [*path.last().expect("a path")];
        if !self.watch.clear(newest, self.seat, &path, 0) {
            return false;
        }

        let now = self.sim.snapshot();
        self.watch.clear(&now, self.seat, &here, reached - from)
    }

    /// A crate never moved since the reset is the very entry that came again: passed unread.
    fn agrees(&self, newest: &Snapshot, then: &Noted) -> bool {
        let seats = field(newest, "seats").as_records();
        if self.seat as usize >= seats.len()
            || !WireCodec::within_quantum("seats", &seats[self.seat as usize], &then.seat)
        {
            return false;
        }

        if !WireCodec::field_within_quantum(
            "snapshot",
            "railing_hp",
            newest.get("railing_hp"),
            Some(&then.railing_hp),
        ) {
            return false;
        }

        if !SnapshotEntries::same_value(newest.get("bonuses"), Some(&then.bonuses)) {
            return false;
        }

        let crates = field(newest, "props").as_records();
        let held = &then.props;
        if crates.len() != held.len() {
            return false;
        }

        crates.iter().zip(held).all(|(crate_, kept)| {
            Arc::ptr_eq(crate_, kept) || WireCodec::within_quantum("props", crate_, kept)
        })
    }

    fn step_prediction(&mut self, tick: i32) {
        let mut row: Vec<Option<InputFrame>> = vec![None; self.config.seats as usize];
        if let Some(frame) = self.frames.get(&tick) {
            row[self.seat as usize] = Some(*frame);
        }

        self.sim.step(&row);
        self.note_prediction(None);
    }

    /// `restored` crates are what their `to_dict` would hand out (`MatchState::from_dict`).
    fn note_prediction(&mut self, restored: Option<&Arc<Vec<Arc<Snapshot>>>>) {
        if self.seat < 0 {
            return;
        }

        let state = &mut self.sim.state;
        let props: Vec<Arc<Snapshot>> = match restored {
            Some(restored) if !restored.is_empty() => restored.to_vec(),
            _ => state
                .props
                .iter_mut()
                .map(|crate_| crate_.to_dict())
                .collect(),
        };
        let bonuses: Vec<Arc<Snapshot>> = state
            .bonuses
            .iter()
            .map(|bonus| Arc::new(bonus.to_dict()))
            .collect();
        let noted = Noted {
            seat: state.seats[self.seat as usize].to_dict(),
            props,
            railing_hp: SnapValue::Amounts(Arc::new(state.railing_hp.clone())),
            bonuses: SnapValue::Records(Arc::new(bonuses)),
        };
        self.predicted.insert(state.tick, noted);
    }

    /// The last `input_redundancy` frames, none the host has applied, oldest first.
    fn send(&mut self) {
        let first = SimMath::max_i32(self.ack + 1, self.sampled - self.rules.input_redundancy);
        let mut frames = Vec::new();
        let mut tick = self.sampled - 1;
        while tick >= first {
            let Some(frame) = self.frames.get(&tick) else {
                break;
            };
            frames.push(*frame);
            tick -= 1;
        }

        frames.reverse();
        if !frames.is_empty() {
            let bytes = self
                .codec
                .encode_inputs_holding(&frames, self.codec.newest_taken());
            self.wire.send(self.host, &bytes);
        }
    }

    /// Standing still before any.
    fn repeat(&self, tick: i32) -> InputFrame {
        match self.last_frame {
            None => InputFrame::new(self.seat, tick, Vec2i::ZERO, 0, 0),
            Some(last) => InputFrame::new(self.seat, tick, last.move_, last.buttons, last.look_yaw),
        }
    }

    fn own_pos(&self) -> Vec3 {
        if self.seat < 0 {
            return Vec3::ZERO;
        }

        self.sim.state.seats[self.seat as usize].pos
    }

    /// Until the host's verdict, this seat as predicted; a predicted end shows as play going on.
    fn compose(&self, reached: Vec<Arc<Snapshot>>) -> Snapshot {
        let mut view = self.history.at(self.view_tick);
        view.insert("events".into(), SnapValue::Records(Arc::new(reached)));
        if self.seat < 0 || phase_of(&view) == MatchPhase::Ended as i32 {
            return view;
        }

        view.insert("tick".into(), SnapValue::Int(self.sim.state.tick));
        let predicted = match self.sim.state.phase {
            MatchPhase::Ended => MatchPhase::Live,
            phase => phase,
        };
        view.insert("phase".into(), SnapValue::Int(predicted as i32));
        if let Some(SnapValue::Records(seats)) = view.get_mut("seats") {
            Arc::make_mut(seats)[self.seat as usize] =
                Arc::new(self.sim.state.seats[self.seat as usize].to_dict());
        }

        view
    }
}

fn phase_of(snapshot: &Snapshot) -> i32 {
    field(snapshot, "phase").as_i32()
}

/// Every enum number names one: C# casts a forged one and plays on, where `from_dict` would panic.
fn readable(snapshot: &Snapshot) -> bool {
    let int = |entry: &Snapshot, key: &str| match entry.get(key) {
        Some(SnapValue::Int(value)) => Some(*value),
        _ => None,
    };
    let records = |key: &str| match snapshot.get(key) {
        Some(SnapValue::Records(entries)) => Some(Arc::clone(entries)),
        _ => None,
    };
    let (Some(seats), Some(props), Some(events)) =
        (records("seats"), records("props"), records("events"))
    else {
        return false;
    };
    int(snapshot, "phase")
        .and_then(MatchPhase::from_i32)
        .is_some()
        && seats.iter().all(|seat| {
            int(seat, "out_cause").and_then(Cause::from_i32).is_some()
                && int(seat, "state").and_then(PlayerBody::from_i32).is_some()
                && int(seat, "action")
                    .and_then(PlayerAction::from_i32)
                    .is_some()
        })
        && props
            .iter()
            .all(|prop| int(prop, "state").and_then(PropBody::from_i32).is_some())
        && events.iter().all(|event| {
            int(event, "kind").and_then(EventKind::from_i32).is_some()
                && int(event, "cause").and_then(Cause::from_i32).is_some()
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use indexmap::IndexMap;

    fn record(pairs: &[(&str, i32)]) -> Arc<Snapshot> {
        Arc::new(
            pairs
                .iter()
                .map(|(key, value)| ((*key).to_string(), SnapValue::Int(*value)))
                .collect::<IndexMap<_, _>>(),
        )
    }

    fn snapshot(phase: i32, seat_body: i32, event_kind: i32) -> Snapshot {
        let mut made = Snapshot::new();
        made.insert("phase".into(), SnapValue::Int(phase));
        let seat = record(&[("out_cause", 0), ("state", seat_body), ("action", 0)]);
        made.insert("seats".into(), SnapValue::Records(Arc::new(vec![seat])));
        let prop = record(&[("state", 0)]);
        made.insert("props".into(), SnapValue::Records(Arc::new(vec![prop])));
        let event = record(&[("kind", event_kind), ("cause", 0)]);
        made.insert("events".into(), SnapValue::Records(Arc::new(vec![event])));
        made
    }

    #[test]
    fn a_forged_enum_makes_a_snapshot_unreadable() {
        assert!(readable(&snapshot(0, 0, 0)));
        assert!(!readable(&snapshot(99, 0, 0)));
        assert!(!readable(&snapshot(0, -1, 0)));
        assert!(!readable(&snapshot(0, 0, 9999)));
    }
}
