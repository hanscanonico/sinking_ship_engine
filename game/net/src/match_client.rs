//! A player's end of the match (D11; the Unity port's `MatchClient`): `sample` sends this seat's
//! frames ahead of the host, within the lead band; `step` takes in the host's snapshots, predicts
//! this seat over its own frames since the newest and draws the others `interp_delay` behind.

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

/// How the last `step` met the newest snapshot: none had come, the prediction agreed with it and
/// stood, or it was reset to it and re-run.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reconciled {
    NothingNew,
    Trusted,
    Rewound,
}

/// One tick of the prediction as noted: this seat's record, the crates', the railings' and the
/// bonuses aboard.
struct Noted {
    seat: Snapshot,
    props: Vec<Arc<Snapshot>>,
    railing_hp: SnapValue,
    bonuses: SnapValue,
}

/// Over an instant wire the lead and the delay are none: the view is the host's snapshot of the
/// same beat, nothing re-run. A reset is skipped where nothing could change (R7, `trusted`). The
/// view is a snapshot (D5); the verdict and the events are the host's, as the view reaches them.
pub struct MatchClient {
    pub config: Arc<MatchConfig>,
    /// The prediction: the newest snapshot re-run over this seat's frames since — that snapshot
    /// itself, when only watching. Ask it what the data and the ship are, never what a seat does.
    pub sim: MatchSim,
    /// The seat this client plays, or -1 to only watch.
    pub seat: i32,
    /// How far the last reset moved this seat's predicted body: what the scene draws away over
    /// `correction_time` (D12).
    pub correction: Vec3,
    pub how_reconciled: Reconciled,
    /// The ticks the last `step` re-ran after a reset (R7).
    pub resim_ticks: i32,
    rules: NetRules,
    wire: Box<dyn Transport + Send>,
    host: i32,
    codec: WireCodec,
    watch: ContactWatch,
    source: Option<Box<dyn InputSource>>,
    history: SnapshotHistory,
    /// The lead band and the interpolation delay, in ticks: the rules', or none over an instant wire.
    lead_ticks: i32,
    slack_ticks: i32,
    interp_ticks: i32,
    /// The next tick a frame is sampled for: the prediction is stepped up to it.
    sampled: i32,
    /// This seat's frames by tick, from the oldest a reset or a packet needs.
    frames: IndexMap<i32, InputFrame>,
    last_frame: Option<InputFrame>,
    /// The prediction by tick, from the newest snapshot's on: what a trusted prediction could get
    /// wrong unseen (the other seats are `ContactWatch`'s; the rest cannot part).
    predicted: IndexMap<i32, Noted>,
    /// The tick of the snapshot the prediction was last reset to.
    reset_from: i32,
    ack: i32,
    /// Ticks to sample beyond this beat's one (positive), or beats to hold (negative).
    shift: i32,
    /// The first tick sent at the lead the last shift set: a report of an older frame predates it.
    settle_from: i32,
    /// The tick the other seats are drawn at.
    view_tick: i32,
    /// The highest tick the events of are known; those of later ticks wait for a snapshot.
    events_through: i32,
    pending: VecDeque<Arc<Snapshot>>,
    view: Arc<Snapshot>,
}

impl MatchClient {
    /// A client of a config whose host is a peer on a wire, playing a seat with a source's frames
    /// — or watching when it is -1 — from the match's first tick, or a snapshot a tool jumped it
    /// to (`MatchJump`). It speaks a codec, a tool's own, or with none the match's.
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

    /// The match as this player sees it now: a snapshot, its tick the prediction's.
    pub fn view(&self) -> &Arc<Snapshot> {
        &self.view
    }

    /// Whether the view has reached the host's verdict.
    pub fn is_over(&self) -> bool {
        phase_of(&self.view) == MatchPhase::Ended as i32
    }

    /// The newest tick the host has stepped to that this client knows of.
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

    /// The second half of a beat: what the host sent taken in, the prediction brought up to the
    /// ticks sampled, the view a tick on. Returns the events the view reached.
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

    /// Takes in every snapshot that came; true when one is newer than any before.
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

    /// Shifts the sampling so a frame arrives mid-band, when the one just heard of arrived
    /// early ticks ahead of need outside it.
    fn keep_lead(&mut self, early: i32) {
        let most = self.lead_ticks + self.slack_ticks;
        if early >= self.lead_ticks && early <= most {
            return;
        }

        self.shift = ((self.lead_ticks + most) >> 1) - early;
        self.settle_from = self.sampled + SimMath::max_i32(self.shift, 0);
    }

    /// Meets the newest snapshot: trusts the prediction where nothing can have changed it, else
    /// resets to the snapshot and re-runs this seat's frames from its tick on, which the host
    /// had not stepped when it sent it. Frames before it are in it.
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
            // Behind a snapshot the frames sampled had not reached — after a stall — the seat
            // leaps to it, and is drawn there smoothly too.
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

    /// Whether the prediction can stand against the newest snapshot: it ran past the snapshot's
    /// tick and has not ended, was reset under `trust_limit` before, had then what the snapshot
    /// has, and nothing in either can have come near this seat since.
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

    /// Whether the newest snapshot has this seat, the crates, the railings and the bonuses
    /// aboard as predicted at its tick, within a quantum. A crate the prediction never moved
    /// from the entry it was reset to, which came again, is that very entry: passed over unread.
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

    /// Steps the prediction over a tick with this seat's frame for it.
    fn step_prediction(&mut self, tick: i32) {
        let mut row: Vec<Option<InputFrame>> = vec![None; self.config.seats as usize];
        if let Some(frame) = self.frames.get(&tick) {
            row[self.seat as usize] = Some(*frame);
        }

        self.sim.step(&row);
        self.note_prediction(None);
    }

    /// Notes the prediction at its tick; its crates the entries of the snapshot it was just reset
    /// to, when it was: each is what that crate's `to_dict` hands out as it stands
    /// (`MatchState::from_dict`), so they are not asked again one by one.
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

    /// The packet of this seat's newest frames — the last `input_redundancy` of them, none the
    /// host has applied — oldest first.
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
            let bytes = self.codec.encode_inputs(&frames);
            self.wire.send(self.host, &bytes);
        }
    }

    /// This seat's last frame again, for a tick; standing still before any.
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

    /// The view: the host's match at the view tick, its events those reached — and, until the
    /// host's verdict is reached, this seat as predicted, at the prediction's tick and phase. A
    /// predicted end is not the host's, so it shows as play going on.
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

/// Whether every number a snapshot holds for one of the sim's enums names one: C# casts a
/// forged one and plays on, where the sim's `from_dict` would panic. A part from the C#.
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
