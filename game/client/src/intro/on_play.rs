//! The film on the running game: rolled each frame, and what it has of her drawn, lit and heard.

use super::props::Holder;
use super::reel::{placed, Hers, Lamp, On, Set, Shot};
use super::rocket::Shines;
use super::studio::Studio;
use super::{
    boat, boil, cast, eyes_of, flood, gush, looks, plate, wake, Film, Intro, SeaNow, Stage, Turn,
    ARC_REACHES, COOLED, EYES, FILAMENT, NEST_BELL, ROCKET_REACHES,
};
use crate::applied;
use crate::audio::Audio;
use crate::flow::Press;
use crate::her_frame::HerFrame;
use crate::her_lights::ids;
use crate::match_loop::Control;
use crate::match_start::{Hookup, MatchStart};
use crate::play::Play;
use crate::sinking::water::Told;
use crate::sinking::{self, LeftOut};
use drawing::dusk::TimeOfDay;
use drawing::fx_cue::FxCue;
use drawing::sprites::Sprite;
use glam::{Mat4, Vec3};
use shoal_app::Ctx;
use shoal_render::{
    kelvin, DrawItem, FoamPatch, LightKind, LightShadow, LocalLight, OceanSettings, Renderer,
    LAYER_INSIDE, LAYER_OPEN_AIR,
};
use sim::player_state::PlayerBody;
use sim::ticks::Ticks;
use std::sync::Arc;

impl Play {
    pub fn play_intro(&mut self, ctx: &mut Ctx, film: Film) {
        // Hers was a clear night, whatever the settings have; `Effect::StopMatch` puts theirs back.
        self.room_time = Some(TimeOfDay::Night);
        self.sky.time = TimeOfDay::Night;
        self.light_sky(0.0);
        let sea = film.reel.sea;
        ctx.renderer.ocean = Some(OceanSettings {
            wind_speed: sea.wind,
            swell_height: sea.swell,
            foam: sea.foam,
            ..OceanSettings::default()
        });
        self.dress(ctx.renderer, Arc::clone(&film.config));
        if let Some(audio) = &mut self.audio {
            audio.begin_film();
        }
        let studio = self.start.studio.as_deref().map(Studio::new);
        self.intro = Some(Intro::begin(film, &self.pool, studio));
    }

    pub fn filming(&self) -> bool {
        self.intro.as_ref().is_some_and(Intro::rolls)
    }

    /// The film's own step, before the match shown is read.
    pub fn roll(&mut self, ctx: &mut Ctx, dt: f64) {
        let Some(intro) = &mut self.intro else {
            return;
        };
        let sinking = self.her.sinking.as_ref();
        let held = sinking.and_then(|view| match view.show.track() {
            Some(_) => view.held_by(),
            None => Some("her plan"),
        });
        let mute = self.audio.as_mut().is_some_and(Audio::loads);
        let held = held.or(mute.then_some("its sounds"));
        match intro.step(dt, !self.her.is_pending(), held) {
            Turn::Rolls if self.start.clock.framed() && intro.loads() => {
                // A film's frames outrun what is loaded: its card is held in real time.
                std::thread::sleep(std::time::Duration::from_millis(80));
            }
            Turn::Rolls => {}
            Turn::Cut(take) => self.cut_to(ctx, take),
            Turn::Pace(pace) => {
                if let Some(ticking) = &self.view.ticking {
                    ticking.control(Control::Pace(pace));
                }
            }
            Turn::Into(folder) => self.dev.record_into(&folder),
            Turn::Quit => ctx.exit(),
            Turn::Over => self.ask_flow(ctx, |flow| flow.press(Press::SkipIntro)),
        }
        if self.intro.as_ref().is_some_and(|i| i.stage == Stage::Done) {
            self.end_film(ctx.renderer);
        }
        self.score_film();
    }

    /// What it brought goes with it.
    fn end_film(&mut self, r: &mut Renderer) {
        let Some(intro) = self.intro.take() else {
            return;
        };
        let before = (r.held(), r.skinned_held());
        intro.props.free(r);
        intro.torrents.free(r);
        if let Some(people) = &mut self.her.people {
            people.dismiss(r);
        }
        let after = (r.held(), r.skinned_held());
        log::info!("intro: over, held before and after it let go: {before:?} {after:?}");
    }

    /// The act due begun, once there are sounds to play.
    fn score_film(&mut self) {
        let (Some(intro), Some(audio)) = (&mut self.intro, &mut self.audio) else {
            return;
        };
        let due = intro.act_due().filter(|_| audio.is_loaded());
        let due = due.filter(|due| intro.act.as_deref() != Some(due));
        if let Some(due) = due.map(str::to_owned) {
            audio.film_score(Some(&due));
            intro.act = Some(due);
        }
    }

    fn cut_to(&mut self, ctx: &mut Ctx, mut take: MatchStart) {
        if let Some(sinking) = &mut self.her.sinking {
            sinking.show.scene.framed = self.start.clock.framed();
        }
        let (her, start, view) = (&self.her, &self.start, &self.view);
        let made = take.poll(|| Hookup {
            sinking: her
                .sinking
                .as_ref()
                .map(crate::sinking::SinkingView::ticker),
            hearing: None,
            words: None,
            speed: start.speed,
            steps: Arc::clone(&view.steps),
        });
        match made {
            Some(Ok(made)) => {
                let ticking = made.start(Arc::clone(&self.start.clock));
                let shot = self.intro.as_ref().and_then(Intro::shot);
                ticking.control(Control::Pace(shot.map_or(1.0, |shot| shot.pace.at(0.0))));
                self.view.ticking = Some(ticking);
                self.view.free = true;
                self.view.lit = -1;
            }
            Some(Err(why)) => {
                log::error!("the intro ends early, a shot's match failed: {why}");
                self.ask_flow(ctx, |flow| flow.press(Press::SkipIntro));
            }
            None => {}
        }
    }

    /// Her halves put where the shot has them, over the match's, before anything reads her place.
    pub fn film_gape(&mut self) {
        let Some(intro) = self.intro.as_ref() else {
            return;
        };
        let seconds = if intro.loads() { 0.0 } else { intro.seconds };
        let gape = intro.shot().and_then(|shot| shot.gape.as_ref());
        // Read afresh each frame only while a match ticks: swung twice, they would go on opening.
        let game = self
            .view
            .game
            .as_mut()
            .filter(|_| self.view.ticking.is_some());
        if let (Some(gape), Some(game)) = (gape, game) {
            for seen in [&mut game.then, &mut game.now] {
                seen.pose = gape.swung(&seen.pose, seconds);
            }
        }
    }

    /// The piece of her the shot is played on: all of her till she parts.
    pub fn film_piece(&self) -> i32 {
        let shot = self.intro.as_ref().and_then(Intro::shot);
        let game = self.view.game.as_ref();
        let parted = game.is_some_and(|game| !game.now.pose.pieces.is_empty());
        shot.filter(|_| parted).map_or(0, |shot| shot.piece)
    }

    /// How thick the water an eye is in lies before it, of hers, and its silt.
    pub fn film_water(&self) -> (f32, f32) {
        let seen = self.intro.as_ref().and_then(Intro::seen);
        seen.map_or((1.0, 0.0), |(looks, _)| {
            (looks.murk.unwrap_or(1.0), looks.silt.unwrap_or(0.0))
        })
    }

    /// That piece in the world.
    fn film_her(&self) -> Mat4 {
        self.film_hers(self.film_piece())
    }

    /// A piece of her in the world; all of her before she parts, or for a piece she has not.
    fn film_hers(&self, piece: i32) -> Mat4 {
        let game = self.view.game.as_ref();
        let game = game.filter(|game| (1..=game.now.pose.pieces.len()).contains(&(piece as usize)));
        let Some(game) = game else {
            return self.ship_matrix();
        };
        let (at, turn) = crate::view::place(&game.then, &game.now, piece, self.view.alpha);
        crate::view::matrix(at, turn)
    }

    fn film_pieces(&self) -> Hers {
        let her = self.film_her();
        let intro = self.intro.as_ref();
        let boats = intro.map_or([None; boat::MOST], |intro| intro.boats);
        Hers {
            her,
            pieces: [0, 1, 2].map(|piece| self.film_hers(piece)),
            boats: boats.map(|boat| boat.unwrap_or(her)),
        }
    }

    /// The shot's own lamps, and her furnaces' light as much as it leaves them.
    pub fn film_lamps(&mut self, out: &mut Vec<LocalLight>) {
        let Some(intro) = &self.intro else {
            return;
        };
        let Some(shot) = intro.shot() else {
            return;
        };
        let hers = self.film_pieces();
        let (her, seconds) = (hers.her, intro.seconds);
        let fires = intro.seen().map_or(1.0, |(looks, _)| looks.fires(seconds));
        let hot = |light: &&mut LocalLight| ids::FIRES.contains(&light.id);
        for light in out.iter_mut().filter(hot) {
            light.intensity *= fires;
        }
        let lamps = shot.lamps.iter().enumerate();
        out.extend(lamps.filter_map(|(index, lamp)| {
            let space = hers.space(shot.on, None, lamp.rides);
            lit(index, lamp, space, seconds)
        }));
        let rockets = shot.rockets.iter().map(|rocket| {
            let shines = rocket.shines(seconds)?;
            let at = placed(shot.on, shines.at.to_array(), her);
            Some((Shines { at, ..shines }, ROCKET_REACHES))
        });
        let arcs = shot.sparks.iter();
        let arcs = arcs.map(|arcs| Some((arcs.shines(&hers, shot.on, seconds)?, ARC_REACHES)));
        let bursts = rockets.chain(arcs).enumerate();
        out.extend(bursts.filter_map(|(index, burst)| {
            let (shines, range) = burst?;
            Some(LocalLight {
                id: ids::film(shot.lamps.len() + index),
                kind: LightKind::Point,
                position: shines.at,
                direction: Vec3::NEG_Y,
                color: shines.colour,
                intensity: shines.candela,
                range,
                radius: 2.0,
                shadow: None,
                layers: LAYER_INSIDE | LAYER_OPEN_AIR,
                bounces: false,
            })
        }));
    }

    /// Over the sky's light, made this frame.
    pub fn film_light(&mut self) {
        let her = self.film_her();
        let Some((looks, on)) = self.intro.as_ref().and_then(Intro::seen) else {
            return;
        };
        looks.light(&mut self.light, on, her);
        // Told, it stands over the match's: a shot's lamps may outlast her generators.
        let seconds = self.intro.as_ref().map_or(0.0, |intro| intro.seconds);
        self.mains = looks.mains(seconds).unwrap_or(self.mains);
        self.failing = looks.failing(seconds);
    }

    /// Once her own glow is in the light, and the eye in its place.
    pub fn film_glow(&mut self) {
        if let Some((looks, _)) = self.intro.as_ref().and_then(Intro::seen) {
            self.light.glow *= looks.glow.unwrap_or(1.0);
            self.light.soft = looks.soft(&self.camera);
        }
    }

    /// The share of day its spray shines of: all of it in a match.
    pub fn film_day(&self) -> f32 {
        let seen = self.intro.as_ref().and_then(Intro::seen);
        seen.map_or(1.0, |(looks, _)| looks.day.unwrap_or(0.0))
    }

    /// The shot's exposure, grade and lens over the night's.
    pub fn film_glass(&self, r: &mut Renderer, dt: f32) {
        let seen = self.intro.as_ref().and_then(Intro::seen);
        r.set_light_shadow_size(seen.and_then(|(looks, _)| looks.shadows).unwrap_or(0));
        if let (Some(intro), Some(flow)) = (&self.intro, &self.flow) {
            // Recorded, a frame may take as long as it likes: only one played live is drawn smaller.
            let live = intro.studio.is_none() && !self.start.clock.framed();
            let share = seen.and_then(|(looks, _)| looks.scale.filter(|_| live));
            r.set_render_scale(applied::render_scale(flow.settings()) * share.unwrap_or(1.0));
            let (wide, high) = r.size();
            r.barred = match intro.rolls() {
                true => plate::barred(wide as f32 / high.max(1) as f32),
                false => 0.0,
            };
        }
        let Some((looks, on)) = seen else {
            return;
        };
        let brightness = self.flow.as_ref().map_or(0.0, |f| f.settings().brightness);
        if let Some(exposure) = looks.exposure(brightness) {
            r.exposure = exposure;
        }
        if let Some(grade) = looks.graded() {
            r.grade = grade;
        }
        let her = self.film_her();
        let (eyes, intro) = (self.seats_eyes(), self.intro.as_ref());
        let extras = intro.map_or(&[][..], |intro| &intro.eyes);
        let set = Set {
            her,
            boat: None,
            seat: &|whom| eyes_of(whom, &eyes, extras),
            sea: &|_| 0.0,
            felt: 0.0,
        };
        let seconds = self.intro.as_ref().map_or(0.0, |intro| intro.seconds);
        r.post_fx = looks.glass(seconds, &self.camera, on, &set, dt);
    }

    /// Its own people, posed for the frame its eye was just put to.
    pub fn film_people(&mut self, r: &mut Renderer) {
        let hers = self.film_pieces();
        let her = hers.her;
        let (Some(intro), Some(people), Some(game)) =
            (&mut self.intro, &mut self.her.people, &self.view.game)
        else {
            return;
        };
        let acted = intro.acted(&hers, &intro.eyes);
        people.act(r, &acted, &game.now);
        if intro.studio.is_some() && intro.kept() {
            let Some(shot) = intro.shot() else { return };
            let back = match shot.on {
                On::Sea => Mat4::IDENTITY,
                On::Her => her.inverse(),
            };
            for (extra, grip) in shot.extras.iter().zip(people.grips()) {
                let [left, right] = grip.palms.map(|palm| back.transform_point3(palm.at));
                let head = back.transform_point3(grip.head);
                log::info!(
                    "studio: {} head {head:.2} hands {left:.2} {right:.2}",
                    extra.who
                );
            }
            // What falls and sinks, for a water simulated about it (tools/film_water/paths.py).
            let sinking = self.her.sinking.as_ref();
            let funnels = sinking.map_or(&[][..], |view| &view.show.scene.frame.funnels);
            let lies = |place: Mat4| {
                let (_, turn, at) = place.to_scale_rotation_translation();
                [&at.to_array()[..], &turn.to_array()[..]].concat()
            };
            let told = serde_json::json!({
                "at": intro.seconds,
                "pieces": hers.pieces.map(lies),
                "funnels": funnels.iter().map(|one| lies(one.standing)).collect::<Vec<_>>(),
            });
            log::info!("studio: lies {told}");
        }
    }

    /// What it sets down, puts in hands and lets fall, once its people are posed.
    pub fn film_props(
        &mut self,
        r: &mut Renderer,
        items: &mut Vec<DrawItem>,
        grains: &mut Vec<Sprite>,
    ) {
        let hers = self.film_pieces();
        let (Some(intro), Some(finishes)) = (&mut self.intro, self.her.worn.finishes()) else {
            return;
        };
        let mut props = std::mem::take(&mut intro.props);
        let mut breaths = std::mem::take(&mut intro.breaths);
        let mut torrents = std::mem::take(&mut intro.torrents);
        let mut halves = std::mem::take(&mut intro.halves);
        if intro.loads() {
            props.ready(r, finishes, &intro.film.reel);
            torrents.read(&intro.film.reel);
        } else if let Some(shot) = intro.shot() {
            let seen = (hers.her, self.camera.position);
            torrents.draw(r, &shot.torrents, seen, intro.seconds, items, grains);
            for torrent in &shot.torrents {
                for (part, lies) in torrents.bears(torrent, hers.her, intro.seconds) {
                    props.put(r, finishes, part, lies, items);
                }
            }
            let grips = (self.her.people.as_ref()).map_or(&[][..], |people| people.grips());
            let seconds = intro.seconds;
            let holders = shot.extras.iter().zip(grips).map(|(extra, grip)| Holder {
                holds: &extra.holds,
                grip: *grip,
                space: hers.matrix(shot.on, extra.piece, extra.rides),
            });
            let holders: Vec<_> = holders.collect();
            let fires = intro.looks.fires(seconds);
            props.burn(r, fires);
            let first = grains.len();
            props.draw(r, finishes, shot, &holders, &hers, seconds, items, grains);
            let place = |point: Vec3| placed(shot.on, point.to_array(), hers.her);
            for blaze in &shot.blazes {
                blaze.grains((seconds, fires), place, grains);
            }
            let structure = self.config.ship.structure.as_ref();
            // Over her deck's edge there is no shell: its breadth is what is next under it.
            let half = |x: f32, y: f32| {
                let out = |down: u8| {
                    let y = f64::from(y) - f64::from(down);
                    structure.map_or(0.0, |her| her.half_breadth(f64::from(x), y, 1))
                };
                (0..8).map(out).find(|&out| out > 0.0).unwrap_or(0.0) as f32
            };
            for shear in &shot.shears {
                shear.draw(seconds, grains, place, |x, y| {
                    let known = halves.entry([x, y].map(f32::to_bits));
                    *known.or_insert_with(|| half(x, y))
                });
            }
            for billow in &shot.billows {
                let space = hers.matrix(shot.on, billow.piece, None);
                billow.draw(seconds, space, drawing::sprites::wind(), grains);
            }
            clear_of_the_lens(&mut grains[first..], self.camera.position);
            for rocket in &shot.rockets {
                rocket.grains(seconds, place, grains);
            }
            for arcs in &shot.sparks {
                arcs.grains(&hers, shot.on, seconds, grains);
            }
            let bow = hers.her.transform_vector3(Vec3::X).normalize_or(Vec3::X);
            breaths.mark(seconds, grips);
            breaths.draw(
                shot,
                (self.camera.position, bow * shot.steams),
                seconds,
                grains,
            );
        }
        (intro.props, intro.breaths, intro.torrents) = (props, breaths, torrents);
        intro.halves = halves;
    }

    /// Where each seat still in it has its eyes, in the world.
    fn seats_eyes(&self) -> Vec<Option<Vec3>> {
        let Some(game) = &self.view.game else {
            return Vec::new();
        };
        let (then, now, alpha) = (&game.then, &game.now, self.view.alpha);
        let eyes = |seat: usize| {
            let seen = &now.seats[seat];
            (seen.body != PlayerBody::Out).then(|| {
                let (at, turn) = crate::view::place(then, now, seen.piece, alpha);
                let (feet, _) = crate::view::seat_between(then, now, seat, alpha);
                let up = crate::view::deck_up(then, now, seat, alpha);
                (at + turn * feet).as_vec3() + up * EYES
            })
        };
        (0..now.seats.len()).map(eyes).collect()
    }

    /// The match's berg, for a shot sets down its own, and what is there to be picked up.
    pub fn film_leaves_out(&self) -> LeftOut {
        let shot = self.intro.as_ref().and_then(Intro::shot);
        LeftOut {
            berg: shot.is_some(),
            bonuses: shot.is_some(),
            steam: shot.is_some(),
            thrown: shot.is_some(),
            torn: shot.is_some(),
            coals: shot.is_some(),
            bell: shot.is_some_and(|shot| shot.props.iter().any(|prop| prop.part == NEST_BELL)),
        }
    }

    pub fn film_floods(&self) -> Option<Told> {
        let intro = self.intro.as_ref()?;
        // Under the card it stands as the shot opens.
        let seconds = if intro.loads() { 0.0 } else { intro.seconds };
        flood::told(intro.shot()?, seconds)
    }

    /// What the shot throws since the frame before, each cue with the space it is told in.
    pub fn film_gushes(&self) -> Vec<(FxCue, Mat4)> {
        let intro = self.intro.as_ref().filter(|intro| !intro.loads());
        let Some((intro, shot)) = intro.and_then(|intro| Some((intro, intro.shot()?))) else {
            return Vec::new();
        };
        let space = (shot.on, self.film_her());
        gush::thrown(&shot.gushes, space, intro.was, intro.seconds)
    }

    /// The wind her own way through a shot makes, m/s: none in a match, where she lies still.
    pub fn film_wind(&self) -> Vec3 {
        let shot = self.intro.as_ref().and_then(Intro::shot);
        let Some(shot) = shot.filter(|shot| shot.steams > 0.0) else {
            return Vec3::ZERO;
        };
        self.film_her().transform_vector3(Vec3::X) * -shot.steams
    }

    /// What a shot has thrown up and left on the sea: where it boils, and her way through it.
    pub fn film_wake(
        &mut self,
        r: &mut Renderer,
        frame: &mut HerFrame,
        foam: &mut Vec<FoamPatch>,
        grains: &mut Vec<Sprite>,
    ) {
        let her = self.film_her();
        let Some(intro) = &mut self.intro else {
            return;
        };
        let Some(shot) = intro.shot() else {
            return;
        };
        if !shot.cleared.is_empty() {
            let back = her.inverse();
            let stands = |item: &DrawItem| {
                let sphere = r.mesh_sphere(item.mesh);
                let middle = item.transform.transform_point3(sphere.truncate());
                !cleared(&shot.cleared, back.transform_point3(middle))
            };
            frame.items.retain(stands);
        }
        // The match's own patches lie flat under a sea that is told whole.
        let told = intro.torrents.tell_the_sea(&shot.torrents);
        if told {
            foam.clear();
        }
        foam.extend(boil::foam(&shot.boils, intro.seconds));
        boil::spray(&shot.boils, intro.seconds, grains);
        for plunge in &shot.plunges {
            foam.extend(plunge.foam(intro.seconds));
            plunge.spray(intro.seconds, grains);
        }
        if let Some(hull) = &frame.afloat {
            foam.extend(wake::foam(hull, her, shot.steams, told));
        }
    }

    /// The shot's eye in the seat's or the menu's place, and its sounds as they come due.
    pub fn film_eye(&mut self, r: &mut Renderer) {
        if let (Some(intro), Some(game)) = (&mut self.intro, &self.view.game) {
            let (then, now) = (f64::from(game.then.tick), f64::from(game.now.tick));
            intro.at(then + (now - then) * self.view.alpha);
        }
        let her = self.film_her();
        let felt = self.view_kick();
        let eyes = self.seats_eyes();
        if let (Some(intro), Some(sea)) = (&mut self.intro, &mut r.ocean) {
            let steams = intro.shot().map_or(0.0, |shot| shot.steams);
            let told = intro
                .shot()
                .is_some_and(|shot| intro.torrents.tell_the_sea(&shot.torrents));
            wake::stream(sea, her, (steams, intro.seconds), told);
            let ringed = intro.shot();
            sea.rings = ringed.map_or(Vec::new(), |shot| wake::rings(&shot.rings, intro.seconds));
            let mut boats = intro.shot().into_iter().flat_map(|shot| &shot.boats);
            let small = boats.any(|boat| boat.afloat.is_some());
            intro.sea = Some(SeaNow {
                swell: sinking::swell_of(sea),
                fine: if small {
                    sinking::fine_swell_of(sea)
                } else {
                    Vec::new()
                },
                second: r.time,
            });
        }
        if let Some(intro) = &mut self.intro {
            intro.boats = intro.boats_now(her);
        }
        let hers = self.film_pieces();
        let Some(intro) = &mut self.intro else {
            return;
        };
        if let Some(people) = &mut self.her.people {
            intro.call(r, people, &hers);
        }
        let Some(shot) = intro.shot() else {
            return;
        };
        let warming = intro.loads();
        let seconds = if warming { 0.0 } else { intro.seconds };
        let set = Set {
            her,
            boat: shot.rides.and_then(|boat| hers.boats.get(boat)).copied(),
            seat: &|whom| eyes_of(whom, &eyes, &intro.eyes),
            sea: &|at| intro.sea_at(at),
            felt,
        };
        self.camera = shot.camera(seconds, &set);
        if warming {
            return;
        }
        let begins = intro.nearest.is_empty();
        let nearest = begins.then(|| nearest(shot, &set, &hers));
        let due = shot
            .sounds
            .iter()
            .filter(|sound| (intro.sounded..seconds).contains(&sound.at));
        if let Some(audio) = &mut self.audio {
            for sound in due {
                audio.film(&sound.sound);
            }
        }
        intro.sounded = intro.sounded.max(seconds);
        if let Some(nearest) = nearest {
            intro.nearest = nearest;
        }
    }
}

/// Of each of its extras, `Acted::nearest`: looked for along the whole shot, its eye and theirs.
pub(super) fn nearest(shot: &Shot, set: &Set, hers: &Hers) -> Vec<f32> {
    const LOOKS: u8 = 12;
    let looks = (0..=LOOKS).map(|look| {
        let seconds = shot.seconds * f64::from(look) / f64::from(LOOKS);
        (seconds, shot.camera(seconds, set))
    });
    let looks: Vec<_> = looks.collect();
    let of = |one: &cast::Extra| {
        let (on, her) = hers.space(shot.on, one.piece, one.rides);
        let off = looks.iter().map(|(seconds, eye)| {
            one.eyes(*seconds, on, her).distance(eye.position) * (eye.fov_y * 0.5).tan()
        });
        off.fold(f32::MAX, f32::min)
    };
    shot.extras.iter().map(of).collect()
}

/// A shot's frames, each in seconds, as one line of a log.
pub(super) fn frames_told(frames: &mut [f64]) -> String {
    let along = by_parts(frames);
    frames.sort_by(f64::total_cmp);
    let at = |share: f64| {
        let index = (share * frames.len() as f64) as usize;
        1e3 * frames[index.min(frames.len() - 1)]
    };
    if frames.is_empty() {
        return "no frames".into();
    }
    let late = frames.iter().filter(|&&seconds| seconds > 1.0 / 30.0);
    format!(
        "{} frames: median {:.1} ms, p95 {:.1} ms, worst {:.1} ms, {} over 33 ms; along it {along}",
        frames.len(),
        at(0.5),
        at(0.95),
        at(1.0),
        late.count()
    )
}

/// The mean of its frames in milliseconds in each part of a shot, one after another.
pub(super) fn by_parts(frames: &[f64]) -> String {
    const PARTS: usize = 10;
    let part = frames.iter().sum::<f64>() / PARTS as f64;
    let (mut gone, mut counts) = (0.0, [0u32; PARTS]);
    for seconds in frames {
        counts[((gone / part) as usize).min(PARTS - 1)] += 1;
        gone += seconds;
    }
    let mean = |count: u32| format!("{:.0}", 1e3 * part / f64::from(count.max(1)));
    counts.map(mean).join(" ")
}

/// Whether what has its middle `at` in her space is struck from the set.
pub(super) fn cleared(boxes: &[[[f32; 3]; 2]], at: Vec3) -> bool {
    let within = |[low, high]: &[[f32; 3]; 2]| {
        at.cmpge(Vec3::from(*low)).all() && at.cmple(Vec3::from(*high)).all()
    };
    boxes.iter().any(within)
}

/// A splash or a puff thins out as the eye comes into it: on the lens it would be one smear.
pub(super) fn clear_of_the_lens(grains: &mut [Sprite], eye: Vec3) {
    for grain in grains {
        let off = grain.at.distance(eye) / (1.5 + 3.0 * grain.size);
        grain.fade *= ((off - 0.35) / 0.65).clamp(0.0, 1.0);
    }
}

/// How much of itself a lamp gives: all of it on the first frame of a shot it is lit in.
pub(super) fn glows(lit: Option<[f64; 2]>, seconds: f64) -> f32 {
    let Some([from, to]) = lit else {
        return 1.0;
    };
    let since = |at: f64| ((seconds - at) / FILAMENT).clamp(0.0, 1.0) as f32;
    let up = if from > 0.0 { since(from) } else { 1.0 };
    up * (1.0 - since(to))
}

pub(super) fn lit(
    index: usize,
    lamp: &Lamp,
    (on, her): (On, Mat4),
    seconds: f64,
) -> Option<LocalLight> {
    let glows = glows(lamp.lit, seconds);
    if glows <= 0.0 {
        return None;
    }
    let position = placed(on, lamp.at, her);
    let toward = lamp.toward.map(|at| placed(on, at, her) - position);
    let edge = (lamp.spread.clamp(1.0, 170.0) * 0.5).to_radians();
    let flicker = looks::flicker(seconds + index as f64 * 7.3) * lamp.flickers;
    Some(LocalLight {
        id: ids::film(index),
        kind: match toward {
            Some(_) => LightKind::Spot {
                inner_cos: (edge * 0.35).cos(),
                outer_cos: edge.cos(),
            },
            None => LightKind::Point,
        },
        position,
        direction: toward.map_or(Vec3::NEG_Y, |way| way.normalize_or(Vec3::NEG_Y)),
        color: kelvin(lamp.kelvin * (COOLED + (1.0 - COOLED) * glows)),
        intensity: lamp.candela * (1.0 - flicker) * glows,
        range: lamp.range,
        radius: lamp.globe,
        shadow: lamp.casts.then(|| LightShadow {
            frame: match on {
                On::Sea => glam::Quat::IDENTITY,
                On::Her => her.to_scale_rotation_translation().1,
            },
            // Drawn anew each tick: whoever it lights moves.
            version: (seconds.max(0.0) * f64::from(Ticks::RATE)) as u64,
            people: true,
        }),
        layers: LAYER_INSIDE | LAYER_OPEN_AIR,
        bounces: false,
    })
}
