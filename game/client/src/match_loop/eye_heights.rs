//! How high a seat's eye goes over its feet, and how far it may lean, as her solids let it.

use super::Shows;
use sim::eye_clearance::EyeRooms;
use sim::faces::Faces;
use sim::player_state::PlayerBody;
use sim::{eye_clearance, Vec3};

/// Her solids as the eye meets them, kept, and where the seat stood the tick before (ADR 0079).
#[derive(Default)]
pub(crate) struct EyeHeights {
    rooms: EyeRooms,
    pub(super) was: Option<Stood>,
    /// Whose eye leant how many metres the tick before.
    leant: Option<(i32, f64)>,
}

/// Feet in the frame `up`.
#[derive(Clone, Copy)]
pub(super) struct Stood {
    seat: i32,
    piece: i32,
    up: i32,
    tick: i32,
    feet: Vec3,
    sloped: bool,
}

impl EyeHeights {
    /// `Seen::eye_hold`: eased from the tick before's, whole where the eye was another seat's.
    pub(super) fn hold(&mut self, shows: Shows, seat: i32, room: f64) -> f64 {
        let Some((whole, leans)) = eye_leans(shows, seat, room) else {
            self.leant = None;
            return 1.0;
        };
        let lean = match self.leant {
            Some((same, was)) if same == seat => drawing::eye_hold::leant(was, leans),
            _ => leans[1],
        };
        self.leant = Some((seat, lean));
        (lean / whole).clamp(0.0, 1.0)
    }

    /// `Seen::eye_room` and `eye_wanted`; off its feet or climbing, its whole height.
    pub(super) fn of(&mut self, shows: Shows, seat: i32) -> (f64, f64) {
        let state = shows.state;
        let on_its_feet = usize::try_from(seat)
            .ok()
            .and_then(|s| state.seats.get(s))
            .filter(|p| !p.is_out() && p.body == PlayerBody::Grounded && !p.is_climbing());
        let Some(p) = on_its_feet else {
            self.was = None;
            return (eye_clearance::EYE_HEIGHT, eye_clearance::EYE_HEIGHT);
        };
        let up = state
            .up
            .get(p.piece.max(0) as usize)
            .copied()
            .unwrap_or(0)
            .max(0);
        let faces = if p.piece <= 0 {
            shows.sim.faces.clone()
        } else {
            shows.sim.pieces.borrow_mut().faces(p.piece)
        };
        let layout = faces.borrow_mut().layout(up);
        let surfaces = faces.borrow_mut().surfaces(up, None);
        let held = surfaces.borrow();
        // Her blockers as the sim stands them now: a fallen funnel's only to where it broke off.
        let top_of = held.tops_of(&layout);
        let rules = &shows.sim.config.rules;
        let feet = Faces::to_frame(up) * p.pos;
        let stood = Stood {
            seat,
            piece: p.piece,
            up,
            tick: state.tick,
            feet,
            sloped: held.is_ramp(p.surface),
        };
        // Its going, from where it stood the tick before: none after a cut or a carry.
        let going = match self.was.replace(stood) {
            Some(was)
                if (was.seat, was.piece, was.up, was.tick + 1)
                    == (seat, p.piece, up, state.tick) =>
            {
                let gone = feet - was.feet;
                // Off a ramp its rise is a step taken, not a way it goes on rising (ADR 0269).
                let rise = if was.sloped || stood.sloped {
                    gone.y
                } else {
                    0.0
                };
                Vec3::new(gone.x, rise, gone.z) * f64::from(sim::ticks::Ticks::RATE)
            }
            _ => Vec3::ZERO,
        };
        let room = self.rooms.of(p.piece, up, &layout);
        let may = room.eye_height_with(feet, rules.step_height, &top_of);
        let ahead = room.eye_height_ahead(feet, going, rules.step_height, &top_of);
        let crawling = rules.height_at(&held, feet) < rules.body_height;
        (may, eye_clearance::settled(ahead, crawling))
    }
}

/// Metres the eye, over its feet by the world's up, leans on a listing ship, and may (`leans`).
pub(super) fn eye_leans(shows: Shows, seat: i32, room: f64) -> Option<(f64, [f64; 2])> {
    let seat = usize::try_from(seat)
        .ok()
        .and_then(|s| shows.state.seats.get(s))?;
    let up = shows
        .state
        .up
        .get(seat.piece.max(0) as usize)
        .copied()
        .unwrap_or(0)
        .max(0);
    let pose = shows.pose().of_piece(seat.piece);
    // The world's up, so high, in her piece's ship space; then all in the seat's frame.
    let world_up = pose.transform.basis.transposed() * Vec3::UP;
    let to_frame = Faces::to_frame(up);
    let rise = world_up * eye_clearance::reach((to_frame * world_up).y, room);
    let feet = to_frame * seat.pos;
    let wanted = to_frame * (seat.pos + rise);
    let upright = Vec3::new(feet.x, wanted.y, feet.z);
    let lean = upright.distance_to(wanted);
    if lean < 1e-3 {
        return None;
    }
    let faces = if seat.piece <= 0 {
        shows.sim.faces.clone()
    } else {
        shows.sim.pieces.borrow_mut().faces(seat.piece)
    };
    let surfaces = faces.borrow_mut().surfaces(up, None);
    let leans = drawing::eye_hold::leans(&surfaces.borrow(), &pose, feet, wanted);
    Some((lean, leans))
}
