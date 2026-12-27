//! The window thread's half: a frame of the match mixed for its ears.

use super::aboard::{self, Sources};
use super::arriving::{differs, rooms_of, Arriving};
use super::hearing::{Hearing, Latest, Shared};
use super::turns::{Standing, Turns};
use super::{Heard, Loaded};
use drawing::axes;
use drawing::room_sound::RoomSound;
use drawing::sound_cue::SoundCue;
use glam::{Mat4, Vec3};
use shoal_audio::{Controller, Space};
use sim::match_config::MatchConfig;
use sound::acoustics;
use sound::ambience::Surroundings;
use sound::captions::Captions;
use sound::kept::Kept;
use sound::readings::{self, Sinking};
use sound::score::{self, Moment, Stakes};
use sound::{Cue, CueKind, CuePlayed, Ears, MatchSound};
use std::sync::atomic::Ordering;
use std::sync::{Arc, OnceLock};

/// Metres off a room bursting stuns the ears in full, those it fades over, and seconds it lasts.
const STUNS_WITHIN: f32 = 3.0;
const STUNS_FADES: f32 = 5.0;
const STUNNED_FOR: f32 = 2.6;
/// Seconds the blast itself is heard whole for, before they dull.
const STUNS_AFTER: f32 = 0.22;

/// A room burst beside the ears: how hard, 0 to 1, and the seconds since.
#[derive(Clone, Copy, Default)]
struct Stun {
    hard: f32,
    since: f32,
}

impl Stun {
    fn now(&self) -> f32 {
        let dulled = self.since - STUNS_AFTER;
        if dulled < 0.0 {
            return 0.0;
        }
        self.hard * (1.0 - dulled / STUNNED_FOR).max(0.0)
    }

    /// A room burst `away` metres off, heard at `gain`.
    fn burst(&mut self, away: f32, gain: f32) {
        let off = (away - STUNS_WITHIN).max(0.0);
        let hard = gain.min(1.0) * (-off / STUNS_FADES).exp();
        if hard > self.now() {
            *self = Stun { hard, since: 0.0 };
        }
    }
}

/// What a frame of the match tells the score.
#[derive(Default)]
pub(super) struct ForScore {
    /// Each with the seconds until its blow.
    pub moments: Vec<(Moment, f32)>,
    /// Hz the listener's ears are dulled to, under water or by a blast.
    pub dulled: Option<f32>,
    /// A replay was sought back over a second.
    pub sought_back: bool,
}

/// The match's mix on the window thread.
pub struct MatchAudio {
    config: Arc<MatchConfig>,
    /// The first in a match watched.
    pub(super) local_seat: i32,
    pub(super) watched: bool,
    /// Match seconds a second heard.
    pub pace: f32,
    pub(super) shared: Arc<Shared>,
    pub(super) sound: Option<MatchSound>,
    pub(super) rooms: Arc<OnceLock<RoomSound>>,
    pub(super) space: Space,
    sources: Sources,
    /// [`score::tension`], 0 outside a live match.
    pub(super) tension: f32,
    turns: Turns,
    read_tick: i32,
    sinking: Sinking,
    pub(super) captions: Captions,
    /// Her gulls', where each flies in the world.
    pub(super) cries: Vec<Vec3>,
    stun: Stun,
    pub heard: Heard,
}

impl MatchAudio {
    pub(super) fn new(config: &Arc<MatchConfig>, local_seat: i32) -> MatchAudio {
        let watched = local_seat < 0;
        let local_seat = local_seat.max(0);
        MatchAudio {
            config: Arc::clone(config),
            local_seat,
            watched,
            pace: 1.0,
            shared: Arc::new(Shared::new(local_seat)),
            sound: None,
            rooms: rooms_of(config),
            space: Space::OPEN,
            sources: Sources::of(&config.ship),
            tension: 0.0,
            turns: Turns::default(),
            read_tick: -1,
            sinking: Sinking::default(),
            captions: Captions::default(),
            cries: Vec::new(),
            stun: Stun::default(),
            heard: Heard::default(),
        }
    }

    /// For `MatchLoop::hearing` before the match ticks; one per match.
    pub(super) fn hearing(&self) -> Hearing {
        Hearing::new(&self.config, self.local_seat, &self.shared)
    }

    /// Its own sounds in the head, its room and water heard; `None` for the free camera.
    pub fn set_listener_seat(&self, seat: Option<usize>) {
        let seat = seat.map_or(-1, |s| s as i32);
        self.shared.listener_seat.store(seat, Ordering::Relaxed);
    }

    /// The match has stepped, so there is something to hear of it.
    pub(super) fn begun(&self) -> bool {
        self.shared.published().latest.is_some()
    }

    pub(super) fn stop(&mut self, ctl: &mut Controller) {
        if let Some(sound) = &mut self.sound {
            sound.stop(ctl);
        }
    }

    /// `musicless`: the music is off, so the match's end rings as an effect.
    pub(super) fn on_frame(
        &mut self,
        ctl: &mut Controller,
        loaded: &mut Loaded,
        dt: f32,
        eye: Vec3,
        piece: &dyn Fn(i32) -> Mat4,
        musicless: bool,
    ) -> ForScore {
        self.captions.pass(dt);
        let (cues, latest) = self.shared.taken();
        let latest = latest.as_deref();
        let seat = self.shared.listener_seat.load(Ordering::Relaxed);
        let rooms = Arc::clone(&self.rooms);
        let arriving = Arriving::new(rooms.get(), latest, seat, eye, piece);
        let mut told = ForScore::default();

        self.start(ctl, loaded);
        for cue in &cues {
            *self.heard.kind(format!("{:?}", cue.kind)) += 1;
            self.heard.cues += 1;
            let mapped = readings::cue_of(cue, Vec3::ZERO);
            if let Some(ends) = Moment::of(mapped.kind).filter(|_| !musicless) {
                self.heard.sounded += 1;
                told.moments.push((ends, 0.0));
            } else {
                self.cue(ctl, loaded, cue, mapped, &arriving);
            }
        }
        self.gulls(ctl, loaded, &arriving);

        let mut surroundings = Surroundings {
            above_sea: eye.y - readings::EYE_HEIGHT as f32,
            ..Surroundings::default()
        };
        let (mut bonuses, mut pours) = (Vec::new(), Vec::new());
        let mut sought = None;
        let mut kept = Kept::default();
        if let Some(latest) = latest {
            surroundings = self.surroundings(ctl, latest, &arriving);
            bonuses = aboard::bonuses(latest, &arriving);
            sought = latest
                .sought
                .map(|(bonus, on, distance)| (arriving.place(axes::point(bonus.at), on), distance));
            pours = aboard::pours(latest, &arriving);
            kept = self.sources.kept(latest, &arriving);
            kept.body = readings::body(
                &latest.snapshot,
                seat,
                &self.config.rules,
                self.config.bonus_rules.as_ref(),
                surroundings.under,
            );
            let stakes = readings::stakes(
                &latest.snapshot,
                latest.struck.is_some(),
                &surroundings,
                self.sound.as_ref().map_or(0.0, MatchSound::heat),
                kept.body,
            );
            self.tension = stakes.as_ref().map_or(0.0, score::tension);
            told.sought_back = self.turns.sought_back(latest.tick);
            if let Some(stakes) = stakes {
                let lead = loaded.kit.music.moments.struck.blow;
                told.moments.extend(self.turn(latest, &stakes, seat, lead));
            }
        }
        surroundings.stunned = self.stun.now();
        self.stun.since += dt;
        kept.pours = &pours;
        if let Some(sound) = &mut self.sound {
            let heard = sound::Heard {
                surroundings,
                aboard: &bonuses,
                sought,
                kept,
            };
            let beds = sound.update(ctl, &mut loaded.clips, &loaded.kit, dt, heard);
            told.dulled = beds.dulled();
        }
        told
    }

    fn start(&mut self, ctl: &mut Controller, loaded: &mut Loaded) {
        let ears = Ears {
            listener_seat: None,
            local_seat: usize::try_from(self.local_seat).ok(),
        };
        let seed = self.config.match_seed as u64;
        self.sound.get_or_insert_with(|| {
            MatchSound::start(ctl, &mut loaded.clips, &loaded.kit, true, ears, seed)
        });
    }

    /// Whether it sounded.
    fn play(&mut self, ctl: &mut Controller, loaded: &mut Loaded, cue: &Cue) -> bool {
        let Some(sound) = &mut self.sound else {
            return false;
        };
        match sound.play_cue(ctl, &mut loaded.clips, &loaded.kit, cue) {
            CuePlayed::Sounded(_) => true,
            CuePlayed::Silent => false,
            CuePlayed::Missing(name) => {
                *self.heard.missing.entry(name).or_default() += 1;
                false
            }
        }
    }

    fn cue(
        &mut self,
        ctl: &mut Controller,
        loaded: &mut Loaded,
        cue: &SoundCue,
        mut mapped: Cue,
        arriving: &Arriving,
    ) {
        if cue.positional {
            let at = axes::point(cue.position);
            let heard = arriving.hear(mapped.kind, at, cue.piece);
            let source = arriving.place(at, cue.piece);
            self.captions
                .hear(mapped.kind, source, arriving.eye, heard.gain);
            if mapped.kind == CueKind::Burst {
                self.stun.burst(source.distance(arriving.eye), heard.gain);
            }
            mapped.at = heard.at;
            mapped.gain *= heard.gain;
            mapped.hz = heard.hz;
        }
        if self.play(ctl, loaded, &mapped) {
            self.heard.sounded += 1;
        }
    }

    /// The open air's: under a deck they come as faint as the sky does.
    fn gulls(&mut self, ctl: &mut Controller, loaded: &mut Loaded, arriving: &Arriving) {
        let open = 1.0 - arriving.shelter();
        for at in std::mem::take(&mut self.cries) {
            *self.heard.kind("Gull".into()) += 1;
            let cry = Cue {
                kind: CueKind::Gull,
                seat: None,
                at,
                positional: true,
                gain: 0.25 + 0.75 * open,
                on: sound::Ground::Wood,
                heavy: false,
                hz: None,
            };
            self.play(ctl, loaded, &cry);
        }
    }

    /// The water and the room about the ears, the room's echo set with it.
    fn surroundings(
        &mut self,
        ctl: &mut Controller,
        latest: &Latest,
        arriving: &Arriving,
    ) -> Surroundings {
        let on = arriving.on;
        let pose = latest.pose.of_piece(on);
        let eye = arriving.eye.as_dvec3();
        let eye = sim::Vec3::new(eye.x, eye.y, eye.z);
        if latest.tick != self.read_tick {
            self.read_tick = latest.tick;
            let in_ship = readings::in_ship(&pose, eye);
            self.sinking = readings::read_sinking(&latest.pose, &latest.before, on, in_ship);
        }
        let under = readings::ears_under(&pose, eye);
        let space = arriving.space(&pose, under);
        if differs(self.space, space) {
            self.space = space;
            ctl.set_space(space, acoustics::SPACE_RAMP);
        }
        readings::surroundings(eye.y, under, arriving.shelter(), self.sinking)
    }

    /// `lead`: the seconds the score needs before the ice's blow.
    fn turn(
        &mut self,
        latest: &Latest,
        stakes: &Stakes,
        seat: i32,
        lead: f32,
    ) -> Option<(Moment, f32)> {
        let own = if self.watched { seat } else { self.local_seat };
        let now = Standing {
            tick: latest.tick,
            hit: latest.hit,
            left: stakes.left,
            seat: own,
            out: readings::is_out(&latest.snapshot, own),
        };
        self.turns.of(now, lead, self.pace)
    }
}
