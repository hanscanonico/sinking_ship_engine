//! The brawl's tuning, authored in seconds, metres and degrees (Data/rules/brawl.json).
//! Durations are converted to ticks once per match by Ticks; nothing here is read as a clock.

use crate::data::data_exception::DataError;
use crate::data::data_files::DataFiles;
use crate::data::rules_loaders::RulesLoaders;
use crate::sim_math::SimMath;
use crate::surfaces::Surfaces;
use crate::ticks::Ticks;
use crate::vec3::Vec3;
use std::sync::Arc;

/// The brawl's tuning, authored in seconds, metres and degrees; the numbers live in Data/rules/brawl.json. Durations are converted to ticks once per match by Ticks; nothing here is read as a clock.
#[derive(Clone, Debug)]
pub struct BrawlRules {
    pub walk_speed: f64,
    pub ground_accel: f64,
    pub ground_friction: f64,
    pub body_radius: f64,
    /// How much less room than its width a body takes where walls and railings press it from both
    /// sides, in metres all told; through a gap narrower still it does not get. Set so a body 0.8 m
    /// wide takes the Titanic's narrowest flights (0.75 m), as her crew did.
    pub body_give: f64,
    /// A tick that moves a body further than fast_radii of its radius, any way, falls too, goes
    /// fine (ADR 0110): cut into steps of at most fine_step of its radius, each meeting what holds it.
    pub fast_radii: f64,
    pub fine_step: f64,
    pub body_height: f64,
    pub gravity: f64,
    /// How much of the speed two bodies meet at they part with, along the line between them, as bodies of one mass do (a fast body hitting another hands over part of its speed); 0 sends them on together, 1 bounces them apart as fast. 0…1.
    pub body_restitution: f64,
    /// A staggered body running into one on its feet this fast or faster bowls it over, staggered
    /// as by a shove and credited to whatever sent the first (est.). A walk never does.
    pub body_impact_speed: f64,
    pub shove_windup: f64,
    pub shove_active: f64,
    pub shove_recovery: f64,
    /// How far beyond the two bodies' edges a shove reaches, in metres.
    pub shove_reach: f64,
    /// Half-angle of the cone a shove lands in.
    pub shove_cone_deg: f64,
    /// Half-angle of the cone facing snaps to a target in, at windup start.
    pub autoaim_cone_deg: f64,
    pub knockback: f64,
    /// Knockback on a body that is already staggered is multiplied by this.
    pub restagger_mult: f64,
    /// The speed a shover rocks back at when its shove lands, once however many bodies it lands on.
    pub recoil: f64,
    pub stagger: f64,
    /// Seconds from a shove staggering a body within which another, once that stagger has run out, pushes it but does not stagger it again, nor take the shove it readies: backed into a corner, it gets a moment to shove back. More than stagger.
    pub stagger_guard: f64,
    /// How long a landed quick shove freezes its shover and its target.
    pub hitstop: f64,
    /// A full charge's hit-stop; a charge let go sooner stops between hitstop and this.
    pub hitstop_charged: f64,
    /// The hit-stop of a shove a front brace takes the edge off: short, a clang.
    pub hitstop_braced: f64,
    /// Friction while staggered, in m/s².
    pub stagger_friction: f64,
    /// How far beyond a body's and a prop's edges a Grab press reaches, in metres.
    pub grab_reach: f64,
    /// Half-angle of the cone around its facing a Grab press takes a prop in.
    pub grab_cone_deg: f64,
    /// The combined deck slope a body standing idle holds at; past it, the deck pulls.
    pub grip_angle_deg: f64,
    /// Friction on an idle body sliding past the grip angle, in m/s².
    pub slide_friction: f64,
    /// Crossing a railing at this speed or faster tips a body over it.
    pub vault_speed: f64,
    /// The upward speed a body tips over a railing with.
    pub vault_lift: f64,
    /// How high a railing stands above its platform.
    pub railing_height: f64,
    /// A face tilted further than this from level is no floor: between it and the angle where the face beside it becomes one, nobody walks.
    pub stand_limit_deg: f64,
    /// In that band a brace holds its body where it is up to this tilt; anyone else slides into the corner (est.).
    pub brace_holds_to: f64,
    /// Whether bodies scramble and catch holds at all (ADR 0106): off, the reference's rules, as
    /// the Unity port's goldens play them; on in every match of ours.
    pub scramble_and_hang: bool,
    /// Scrambling (ADR 0106): past the stand limit and up to the brace's hold, a body holding Grab
    /// goes the way it walks on hands and feet, at scramble_pace_low (m/s) by the stand limit
    /// easing to scramble_pace_high by the hold, spending scramble_drain a second.
    pub scramble_pace_low: f64,
    pub scramble_pace_high: f64,
    pub scramble_drain: f64,
    /// Hanging (ADR 0106): a body falling, or sliding hang_slide (m/s) or faster, catches a railing
    /// or open deck edge this far past its edge and over its head at a Grab press, goes hand over
    /// hand at hang_speed (m/s) and spends hang_drain a second: run dry, it lets go.
    pub hang_slide: f64,
    pub hang_reach: f64,
    pub hang_speed: f64,
    pub hang_drain: f64,
    /// A body hanging by a hold pulls itself up onto the deck once its stick is pressed at least
    /// pull_up_press of the way, within pull_up_onto (a cosine) of the way onto it; both 0…1.
    pub pull_up_press: f64,
    pub pull_up_onto: f64,
    /// The share of its dry friction a sole keeps on a wet deck, 0…1: the grip angle and the stand limit hold in water as wet_angle has them (est. 0.6, wet over dry floors in slip-resistance testing, 0.5–0.7).
    pub wet_grip: f64,
    /// The most a body steps up or down without a ramp; a drop deeper than this is a fall.
    pub step_height: f64,
    /// Seconds of stagger on landing, per metre fallen.
    pub fall_stagger_per_m: f64,
    /// How high a jump lifts the feet above where it left the ground, in metres: onto a hatch, never over a railing — but for a seat whose bonus jumps higher (High jump, BonusKind.jump_height).
    pub jump_height: f64,
    /// The share of ground_accel a jumper steers with in the air; 0…1.
    pub air_control: f64,
    /// Stamina a jump spends as it leaves the ground; a jump needs this much to start.
    pub jump_cost: f64,
    /// How tall a body is in a crawl space — where the headroom over its floor is less than body_height — in metres; a floor with less headroom than this takes no body. Low enough for the steamer's double bottom, about a metre deep, to take a crawler.
    pub crawl_height: f64,
    /// A crawler's pace, in m/s: on hands and knees, slower than a swimmer.
    pub crawl_speed: f64,
    /// The share of a shove's knockback a brace takes off, when the shove comes into its front arc and is not a full charge; 0…1.
    pub brace_reduction: f64,
    /// Half-angle of a brace's front arc, around its facing.
    pub brace_arc_deg: f64,
    /// Stamina a brace spends per second.
    pub brace_drain: f64,
    /// Holding shove this long, from the press, turns it into a charge.
    pub charge_threshold: f64,
    /// Held this long, from the press, a charge is full.
    pub charge_full: f64,
    /// A full charge's knockback; a charge released sooner sends between knockback and this.
    pub charged_knockback: f64,
    /// The most a charging body walks at, in m/s.
    pub charge_walk: f64,
    /// Stamina a charged shove spends on release; a charge needs this much to start.
    pub charge_cost: f64,
    pub stamina_max: f64,
    /// Stamina regained per second, once the regen delay has passed.
    pub stamina_regen: f64,
    /// Seconds after spending before stamina starts to come back.
    pub stamina_regen_delay: f64,
    /// How fast a swimmer moves, in m/s.
    pub swim_speed: f64,
    /// How far under the sea a floating swimmer's feet hang: its eye rides just above.
    pub swim_depth: f64,
    /// How hard the water slows a body that drops into it, in m/s²: a fall in dunks it under before it floats back up.
    pub dunk_drag: f64,
    /// The deepest a fall dunks a body, in metres under where it meets the water, however high it fell from: the water takes at once any speed past what dunk_drag stops within this, as it does from a height. A fall from a low deck stops short of it.
    pub dunk_depth: f64,
    /// The speed the water floats a dunked body back up at, in m/s.
    pub float_speed: f64,
    /// Water shallower than this over the feet is wading, not swimming.
    pub wade_depth: f64,
    /// A swimmer finds its feet where the water over the bottom is shallower than this: below wade_depth, so that a body at the waterline does not flicker between the two.
    pub stand_depth: f64,
    /// The fastest a body wades, in m/s: in a film of water over its floor.
    pub wade_speed: f64,
    /// The fastest a body wades in water wade_depth deep, in m/s: the cap eases from wade_speed to this as the water over the floor deepens. At most wade_speed.
    pub wade_speed_deep: f64,
    /// Moving water (Currents): an opening passing less than this, in m³ a second, moves nothing a body feels (est. 0.05).
    pub current_least_flow: f64,
    /// How far from an opening its current is felt, in metres (est. 8).
    pub current_reach: f64,
    /// A current slower than this, in m/s, is none (est. 0.1).
    pub current_least: f64,
    /// The share of the current a wader's walk is pushed by in water wade_depth deep, less in shallower; 0…1 (est. a half).
    pub current_wade_share: f64,
    /// The depth times the current's speed, in m²/s, that sweeps a wader off its feet into the water: the flood-safety limit for an adult (est. 0.6; Jonkman &amp; Penning-Rowsell 2008, RESCDAM 2000 0.64–1.26, Abt et al. 1989).
    pub topple_hv: f64,
    /// Falling water (Falls): the push, in newtons, of a pour landing on a body that knocks it off its feet — about what makes a standing adult step (est. 350, from crowd-force and hose-reaction figures).
    pub pour_topple: f64,
    /// Air going free (Falls): how long it blows, in seconds (est. 0.6); how far a swimmer is blown
    /// clear, in metres (est. 3); how fast at the mouth, in m/s (est. 4); and the air, in m³ at the
    /// atmosphere's pressure, that blows that hard, less blowing less (est. 50).
    pub blast_time: f64,
    pub blast_reach: f64,
    pub blast_speed: f64,
    pub blast_full_air: f64,
    /// Seconds a full breath holds with a swimmer's head under the water: the cold is the water's on its body, the breath the air it has not got — under a deck with no air over the water, or dunked by a dive or a pour.
    pub breath_meter: f64,
    /// Seconds of breath regained per second with its head in the air.
    pub breath_regen: f64,
    /// Seconds of swimming a full cold meter holds.
    pub cold_meter: f64,
    /// Seconds of the cold meter regained per second out of the sea.
    pub cold_regen: f64,
    /// The share of the open water's rate the cold meter drains at while a swimmer's head is in trapped air — a pocket under a ceiling, out of the open sea's wind and swell (est. a half: the 8 s meter lasts 16 s there). It never refills while swimming, so every match still ends.
    pub pocket_cold_rate: f64,
    /// The highest a ledge may stand above the sea for a swimmer to climb onto it.
    pub climb_reach: f64,
    /// How long a climb out takes.
    pub climb_time: f64,
    /// How fast a swimmer goes up a ladder, in m/s; a ladder's climb never takes less than climb_time.
    pub ladder_speed: f64,
    /// Seconds off the cold meter for a climber shoved back in.
    pub climb_penalty: f64,
    /// A shove that lands this long or longer before its target goes into the sea is not credited with its going out.
    pub credit_window: f64,
    /// A brawler's mass in kilograms, what a crate's (ShipProp.mass) is weighed against.
    pub body_mass: f64,
    /// A crate closing on a brawler this fast or faster staggers it and knocks it back; slower, it pushes it.
    pub crate_impact_speed: f64,
    /// How much of the closing speed a crate and a brawler it staggers part with; 0…1. A push shares the speed, as with none.
    pub crate_restitution: f64,
    /// The least a crate at crate_impact_speed or more sends a brawler at, in m/s: a laden crate bowls a body over as a shove does, however slow it came.
    pub crate_knockback: f64,
    /// The share of a crate's knockback a brace takes off when the crate comes into its front arc; 0…1. Cargo is not a person: a braced body is still staggered.
    pub crate_brace_reduction: f64,
    /// The hits a railing span takes before it breaks and holds nothing.
    pub railing_hp: f64,
    /// A crate crossing a railing span this fast or faster damages it by crate_damage.
    pub railing_break_speed: f64,
    /// What a vault over a span takes off it.
    pub vault_damage: f64,
    /// What a crate at railing_break_speed or more takes off a span.
    pub crate_damage: f64,
    /// How deep a crate the water has lifted off its floor rides in it, in metres: it floats with its underside this far under its cell's water. Below every crate's height (MatchConfig).
    pub crate_draft: f64,
    /// How deep the water over a cargo crate's underside stands as it lifts it off its floor, in metres (PropKind.lift): its own, not wade_depth, so how deep a body wades moves no crate.
    pub crate_lift_depth: f64,
    /// The share of its planar speed a floating crate keeps from tick to tick; 0…1, above 0. Near 1 the water drags little: a shove or a body's push sends one afloat farther than one standing.
    pub crate_float_drag: f64,
    /// The share of the deck-plane pull of gravity — the slope a heel and a trim make — that carries a floating crate toward her low side, as her water runs there: no grip angle holds it, and on an even keel there is none. 0…1, above 0.
    pub crate_float_pull: f64,
    /// How deep the water over a floating crate's floor may stand where nothing roofs it before the sea sweeps it away, in metres: more than crate_lift_depth, which lifts it.
    pub crate_adrift_depth: f64,
    /// How far short of the depth that lifted it the water over a floating crate's floor must fall before it is set down again, in metres: one afloat where the water stands at that very depth stays afloat as the water wavers, rather than standing and lifting by turns. Less than crate_lift_depth.
    pub crate_aground_slack: f64,
    /// A falling funnel landing on a body (Hazards): the speed it sends it out of the strip it lands across, in m/s, and the seconds it is staggered — knocked down; no brace takes anything off a funnel.
    pub struck_knockback: f64,
    pub struck_stagger: f64,
}

impl Default for BrawlRules {
    /// The C# field initializers; C#'s own default where there is none.
    fn default() -> Self {
        BrawlRules {
            walk_speed: 0.0,
            ground_accel: 0.0,
            ground_friction: 0.0,
            body_radius: 0.0,
            body_give: 0.0,
            // No fine steps: the reference had none (ADR 0110).
            fast_radii: f64::INFINITY,
            fine_step: 0.25,
            body_height: 0.0,
            gravity: 0.0,
            body_restitution: 0.0,
            body_impact_speed: 0.0,
            shove_windup: 0.0,
            shove_active: 0.0,
            shove_recovery: 0.0,
            shove_reach: 0.0,
            shove_cone_deg: 0.0,
            autoaim_cone_deg: 0.0,
            knockback: 0.0,
            restagger_mult: 0.0,
            recoil: 0.0,
            stagger: 0.0,
            stagger_guard: 0.0,
            hitstop: 0.0,
            hitstop_charged: 0.0,
            hitstop_braced: 0.0,
            stagger_friction: 0.0,
            grab_reach: 0.0,
            grab_cone_deg: 0.0,
            grip_angle_deg: 0.0,
            slide_friction: 0.0,
            vault_speed: 0.0,
            vault_lift: 0.0,
            railing_height: 0.0,
            stand_limit_deg: 0.0,
            brace_holds_to: 0.0,
            scramble_and_hang: false,
            scramble_pace_low: 0.0,
            scramble_pace_high: 0.0,
            scramble_drain: 0.0,
            hang_slide: 0.0,
            hang_reach: 0.0,
            hang_speed: 0.0,
            hang_drain: 0.0,
            pull_up_press: 0.5,
            pull_up_onto: 0.5,
            wet_grip: 0.0,
            step_height: 0.0,
            fall_stagger_per_m: 0.0,
            jump_height: 0.0,
            air_control: 0.0,
            jump_cost: 0.0,
            crawl_height: 0.0,
            crawl_speed: 0.0,
            brace_reduction: 0.0,
            brace_arc_deg: 0.0,
            brace_drain: 0.0,
            charge_threshold: 0.0,
            charge_full: 0.0,
            charged_knockback: 0.0,
            charge_walk: 0.0,
            charge_cost: 0.0,
            stamina_max: 0.0,
            stamina_regen: 0.0,
            stamina_regen_delay: 0.0,
            swim_speed: 0.0,
            swim_depth: 0.0,
            dunk_drag: 0.0,
            dunk_depth: 0.0,
            float_speed: 0.0,
            wade_depth: 0.0,
            stand_depth: 0.0,
            wade_speed: 0.0,
            wade_speed_deep: 0.0,
            current_least_flow: 0.0,
            current_reach: 0.0,
            current_least: 0.0,
            current_wade_share: 0.0,
            topple_hv: 0.0,
            pour_topple: 0.0,
            blast_time: 0.0,
            blast_reach: 0.0,
            blast_speed: 0.0,
            blast_full_air: 0.0,
            breath_meter: 0.0,
            breath_regen: 0.0,
            cold_meter: 0.0,
            cold_regen: 0.0,
            pocket_cold_rate: 0.0,
            climb_reach: 0.0,
            climb_time: 0.0,
            ladder_speed: 0.0,
            climb_penalty: 0.0,
            credit_window: 0.0,
            body_mass: 0.0,
            crate_impact_speed: 0.0,
            crate_restitution: 0.0,
            crate_knockback: 0.0,
            crate_brace_reduction: 0.0,
            railing_hp: 0.0,
            railing_break_speed: 0.0,
            vault_damage: 0.0,
            crate_damage: 0.0,
            crate_draft: 0.0,
            crate_lift_depth: 0.0,
            crate_float_drag: 0.0,
            crate_float_pull: 0.0,
            crate_adrift_depth: 0.0,
            crate_aground_slack: 0.0,
            struck_knockback: 0.0,
            struck_stagger: 0.0,
        }
    }
}

impl BrawlRules {
    pub const RULES_PATH: &str = "rules/brawl.json";

    /// The rules in the Data folder at a path.
    pub fn load_default(data_root: &str) -> Result<BrawlRules, DataError> {
        let value = DataFiles::new(data_root).file(Self::RULES_PATH)?;
        RulesLoaders::read_brawl_rules(&value, Self::RULES_PATH)
    }

    /// A copy of the rules, for a match or a test to change without changing the loaded ones.
    pub fn copy(&self) -> Arc<BrawlRules> {
        Arc::new(self.clone())
    }

    /// The fastest these rules move anything across her deck — a walk, a vault, a shove's knockback, quick or charged, a crate's: what the online prediction takes another body or a crate to come at, at most (ContactWatch, R7). No bonus gives a speed as fast (BonusKind.Problems).
    pub fn fastest_speed(&self) -> f64 {
        SimMath::max(
            SimMath::max(self.walk_speed, self.vault_speed),
            SimMath::max(
                self.charged_knockback,
                SimMath::max(self.knockback, self.crate_knockback),
            ),
        )
    }

    /// Whether a deck tilted so pulls a body standing idle on it harder than slide_friction holds it back. A grip angle must be one where it does, or a body past it would hold all the same — theirs (Problems), and any a bonus gives (BonusKind.Problems).
    pub fn pulls_at(&self, slope_deg: f64) -> bool {
        self.idle_slide(slope_deg) > 0.0
    }

    /// How fast a deck tilted so speeds up a body sliding idle on it, in m/s²: its pull less slide_friction (Movement), none where slide_friction holds it.
    pub fn idle_slide(&self, slope_deg: f64) -> f64 {
        SimMath::max(
            (self.gravity * SimMath::sin(SimMath::deg_to_rad(slope_deg))) - self.slide_friction,
            0.0,
        )
    }

    /// The slope a body holding to an angle on a dry deck holds to with water so deep over its
    /// floor: the angle's tangent times wet_grip, less the share of its weight the water carries.
    pub fn wet_angle(&self, angle_deg: f64, depth: f64) -> f64 {
        if depth <= 0.0 {
            return angle_deg;
        }

        let buoyed = SimMath::clamp(depth / self.body_height, 0.0, 1.0);
        SimMath::rad_to_deg(SimMath::atan(
            SimMath::tan(SimMath::deg_to_rad(angle_deg)) * self.wet_grip * (1.0 - buoyed),
        ))
    }

    /// How far over its feet a swimmer's head is reckoned, for whether it is in trapped air: halfway from the waterline it floats at, swim_depth, to the top of its head — of a body so tall, so a crawler's as much lower as it is (SwimDepthOf).
    pub fn head_height(&self) -> f64 {
        self.head_height_height(self.body_height)
    }

    pub fn head_height_height(&self, height: f64) -> f64 {
        self.shrunk((self.swim_depth + self.body_height) * 0.5, height)
    }

    /// How far under the water a swimmer so tall floats: swim_depth standing, and a crawler as low for its height — its head rides above the water in a space too low to stand in.
    pub fn swim_depth_of(&self) -> f64 {
        self.swim_depth_of_height(self.body_height)
    }

    pub fn swim_depth_of_height(&self, height: f64) -> f64 {
        self.shrunk(self.swim_depth, height)
    }

    /// A length of a standing body's, for a body so tall: as much shorter as it is.
    fn shrunk(&self, length: f64, height: f64) -> f64 {
        if height >= self.body_height {
            return length;
        }

        length * height / self.body_height
    }

    /// How tall a body with its feet at a point is: crawl_height in a crawl space, where the headroom over its floor is less than body_height — crawling follows from where a body is, never from a button — and body_height anywhere else.
    pub fn height_at(&self, surfaces: &Surfaces, feet: Vec3) -> f64 {
        self.height_on(surfaces, feet, surfaces.landing(feet, Surfaces::NONE))
    }

    /// HeightAt for a body whose landing — surfaces.Landing(feet) — is ground, found already: the same answer without asking for it twice.
    pub fn height_on(&self, surfaces: &Surfaces, feet: Vec3, ground: i32) -> f64 {
        if self.headroom_on(surfaces, feet, ground) < self.body_height {
            return self.crawl_height;
        }

        self.body_height
    }

    /// The headroom over a body with its feet at a point: from its floor (a blocker's top or a
    /// crate's lid is none of its own) up to the lowest underside more than step_height over its
    /// feet. Infinite with nothing over it, or nothing under.
    pub fn headroom(&self, surfaces: &Surfaces, feet: Vec3) -> f64 {
        self.headroom_on(surfaces, feet, surfaces.landing(feet, Surfaces::NONE))
    }

    /// Headroom for a body whose landing — surfaces.Landing(feet) — is ground, found already.
    pub fn headroom_on(&self, surfaces: &Surfaces, feet: Vec3, ground: i32) -> f64 {
        let mut ground = ground;
        if ground != Surfaces::NONE {
            ground = surfaces.footing(ground);
        }

        if ground == Surfaces::NONE {
            return f64::INFINITY;
        }

        surfaces.ceiling(feet, self.step_height) - surfaces.height_at(ground, feet)
    }

    /// Every reason these numbers cannot run a match; empty when they can. The Godot game reads each field by its name; here each is written beside it.
    pub fn problems(&self) -> Vec<String> {
        let mut found = Vec::new();
        let positive = [
            ("walk_speed", self.walk_speed),
            ("ground_accel", self.ground_accel),
            ("ground_friction", self.ground_friction),
            ("body_radius", self.body_radius),
            ("body_give", self.body_give),
            ("body_height", self.body_height),
            ("gravity", self.gravity),
            ("body_impact_speed", self.body_impact_speed),
            ("shove_windup", self.shove_windup),
            ("shove_active", self.shove_active),
            ("shove_reach", self.shove_reach),
            ("grab_reach", self.grab_reach),
            ("knockback", self.knockback),
            ("stagger", self.stagger),
            ("stagger_guard", self.stagger_guard),
            ("stagger_friction", self.stagger_friction),
            ("slide_friction", self.slide_friction),
            ("vault_speed", self.vault_speed),
            ("railing_height", self.railing_height),
            ("step_height", self.step_height),
            ("brace_drain", self.brace_drain),
            ("charge_threshold", self.charge_threshold),
            ("charge_walk", self.charge_walk),
            ("stamina_max", self.stamina_max),
            ("stamina_regen", self.stamina_regen),
            ("jump_height", self.jump_height),
            ("crawl_height", self.crawl_height),
            ("crawl_speed", self.crawl_speed),
            ("swim_speed", self.swim_speed),
            ("swim_depth", self.swim_depth),
            ("dunk_drag", self.dunk_drag),
            ("dunk_depth", self.dunk_depth),
            ("float_speed", self.float_speed),
            ("wade_depth", self.wade_depth),
            ("stand_depth", self.stand_depth),
            ("wade_speed", self.wade_speed),
            ("wade_speed_deep", self.wade_speed_deep),
            ("current_reach", self.current_reach),
            ("topple_hv", self.topple_hv),
            ("pour_topple", self.pour_topple),
            ("blast_time", self.blast_time),
            ("blast_reach", self.blast_reach),
            ("blast_speed", self.blast_speed),
            ("blast_full_air", self.blast_full_air),
            ("breath_meter", self.breath_meter),
            ("breath_regen", self.breath_regen),
            ("cold_meter", self.cold_meter),
            ("cold_regen", self.cold_regen),
            ("pocket_cold_rate", self.pocket_cold_rate),
            ("climb_reach", self.climb_reach),
            ("climb_time", self.climb_time),
            ("ladder_speed", self.ladder_speed),
            ("body_mass", self.body_mass),
            ("crate_impact_speed", self.crate_impact_speed),
            ("crate_knockback", self.crate_knockback),
            ("railing_hp", self.railing_hp),
            ("railing_break_speed", self.railing_break_speed),
            ("crate_draft", self.crate_draft),
            ("crate_lift_depth", self.crate_lift_depth),
            ("crate_float_drag", self.crate_float_drag),
            ("crate_float_pull", self.crate_float_pull),
            ("crate_adrift_depth", self.crate_adrift_depth),
            ("crate_aground_slack", self.crate_aground_slack),
            ("struck_knockback", self.struck_knockback),
            ("struck_stagger", self.struck_stagger),
            ("scramble_pace_low", self.scramble_pace_low),
            ("scramble_pace_high", self.scramble_pace_high),
            ("hang_slide", self.hang_slide),
            ("hang_reach", self.hang_reach),
            ("hang_speed", self.hang_speed),
            ("fast_radii", self.fast_radii),
            ("fine_step", self.fine_step),
        ];
        for (field, value) in positive {
            if value <= 0.0 {
                found.push(format!("brawl rules: {field} must be positive"));
            }
        }

        let not_negative = [
            ("shove_recovery", self.shove_recovery),
            ("recoil", self.recoil),
            ("vault_lift", self.vault_lift),
            ("fall_stagger_per_m", self.fall_stagger_per_m),
            ("charge_cost", self.charge_cost),
            ("stamina_regen_delay", self.stamina_regen_delay),
            ("hitstop", self.hitstop),
            ("hitstop_braced", self.hitstop_braced),
            ("jump_cost", self.jump_cost),
            ("climb_penalty", self.climb_penalty),
            ("credit_window", self.credit_window),
            ("vault_damage", self.vault_damage),
            ("crate_damage", self.crate_damage),
            ("current_least_flow", self.current_least_flow),
            ("current_least", self.current_least),
            ("scramble_drain", self.scramble_drain),
            ("hang_drain", self.hang_drain),
        ];
        for (field, value) in not_negative {
            if value < 0.0 {
                found.push(format!("brawl rules: {field} must not be negative"));
            }
        }

        let cones = [
            ("shove_cone_deg", self.shove_cone_deg),
            ("autoaim_cone_deg", self.autoaim_cone_deg),
            ("grab_cone_deg", self.grab_cone_deg),
            ("brace_arc_deg", self.brace_arc_deg),
        ];
        for (field, value) in cones {
            if value < 0.0 || value > 180.0 {
                found.push(format!("brawl rules: {field} must be within 0…180"));
            }
        }

        if self.restagger_mult < 1.0 {
            found.push("brawl rules: restagger_mult must be at least 1".to_string());
        }

        if self.grip_angle_deg <= 0.0 || self.grip_angle_deg >= 90.0 {
            found.push("brawl rules: grip_angle_deg must be within 0…90".to_string());
        } else if !self.pulls_at(self.grip_angle_deg) {
            found.push(
                "brawl rules: slide_friction must be below the pull at the grip angle".to_string(),
            );
        }

        if self.stand_limit_deg <= self.grip_angle_deg || self.brace_holds_to < self.stand_limit_deg
        {
            found.push(
                "brawl rules: the grip angle, stand limit and brace's hold must rise".to_string(),
            );
        } else if self.brace_holds_to >= 90.0 {
            found.push("brawl rules: brace_holds_to must be under 90".to_string());
        }

        let mut must = |broken: bool, problem: &str| {
            if broken {
                found.push(format!("brawl rules: {problem}"));
            }
        };
        must(
            self.step_height >= self.body_height,
            "step_height must be below body_height",
        );
        must(
            self.crawl_height >= self.body_height,
            "crawl_height must be below body_height",
        );
        must(
            self.brace_reduction < 0.0 || self.brace_reduction > 1.0,
            "brace_reduction must be within 0…1",
        );
        for (field, value) in [
            ("air_control", self.air_control),
            ("body_restitution", self.body_restitution),
            ("crate_restitution", self.crate_restitution),
            ("crate_brace_reduction", self.crate_brace_reduction),
            ("current_wade_share", self.current_wade_share),
            ("wet_grip", self.wet_grip),
        ] {
            must(
                value < 0.0 || value > 1.0,
                &format!("{field} must be within 0…1"),
            );
        }

        // A railing must hold a jumper, so a perch keeps its defence: only the seat that took
        // High jump, by its kind's jump (BonusKind), gives that up.
        must(
            self.jump_height >= self.railing_height,
            "jump_height must be below railing_height",
        );

        // Compared in ticks, as the sim counts them: a threshold that rounds onto the windup
        // would make every held tap a charge.
        let threshold_ticks = Ticks::from_seconds(self.charge_threshold);
        must(
            threshold_ticks <= Ticks::from_seconds(self.shove_windup),
            "charge_threshold must be more ticks than shove_windup",
        );
        must(
            Ticks::from_seconds(self.charge_full) <= threshold_ticks,
            "charge_full must be more ticks than charge_threshold",
        );
        must(
            self.charged_knockback < self.knockback,
            "charged_knockback must be at least knockback",
        );
        must(
            self.hitstop_charged < self.hitstop,
            "hitstop_charged must be at least hitstop",
        );
        must(
            self.charge_walk > self.walk_speed,
            "charge_walk must not exceed walk_speed",
        );
        must(
            self.charge_cost > self.stamina_max,
            "charge_cost must not exceed stamina_max",
        );
        must(
            self.jump_cost > self.stamina_max,
            "jump_cost must not exceed stamina_max",
        );

        // A swimmer's head rides above the sea, and wading is shallower than swimming.
        must(
            self.swim_depth >= self.body_height,
            "swim_depth must be below body_height",
        );
        must(
            self.wade_depth >= self.swim_depth,
            "wade_depth must be below swim_depth",
        );
        must(
            self.stand_depth > self.wade_depth,
            "stand_depth must not exceed wade_depth",
        );
        must(
            self.pocket_cold_rate > 1.0,
            "pocket_cold_rate must not exceed the open water's 1",
        );
        must(
            self.stagger_guard <= self.stagger,
            "stagger_guard must be more than stagger",
        );
        must(
            self.wade_speed > self.walk_speed,
            "wade_speed must not exceed walk_speed",
        );
        must(
            self.wade_speed_deep > self.wade_speed,
            "wade_speed_deep must not exceed wade_speed",
        );
        must(
            self.crawl_speed > self.walk_speed,
            "crawl_speed must not exceed walk_speed",
        );
        must(
            self.scramble_pace_high > self.scramble_pace_low
                || self.scramble_pace_low > self.walk_speed,
            "scramble_pace_high must not exceed scramble_pace_low, nor that walk_speed",
        );
        must(
            self.hang_speed > self.walk_speed,
            "hang_speed must not exceed walk_speed",
        );
        must(
            !(0.0..=1.0).contains(&self.pull_up_press) || !(0.0..=1.0).contains(&self.pull_up_onto),
            "pull_up_press and pull_up_onto must be within 0…1",
        );
        must(
            self.fine_step * self.body_radius >= self.body_radius - self.body_give,
            "fine_step must be under a radius less body_give",
        );
        must(
            self.crate_float_drag > 1.0,
            "crate_float_drag must not exceed 1",
        );
        must(
            self.crate_float_pull > 1.0,
            "crate_float_pull must not exceed 1",
        );
        must(
            self.crate_adrift_depth <= self.crate_lift_depth,
            "crate_adrift_depth must be more than crate_lift_depth",
        );
        must(
            self.crate_aground_slack >= self.crate_lift_depth,
            "crate_aground_slack must be less than crate_lift_depth",
        );
        found
    }
}
