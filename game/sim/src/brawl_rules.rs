//! Seconds, metres and degrees (Data/rules/brawl.json); Ticks turns durations to ticks per match.

use crate::data::data_exception::DataError;
use crate::data::data_files::DataFiles;
use crate::data::rules_loaders::RulesLoaders;
use crate::sim_math::SimMath;
use crate::surfaces::Surfaces;
use crate::ticks::Ticks;
use crate::vec3::Vec3;
use std::sync::Arc;

#[derive(Clone, Debug)]
pub struct BrawlRules {
    pub walk_speed: f64,
    pub ground_accel: f64,
    pub ground_friction: f64,
    pub body_radius: f64,
    /// Room given up between walls, m all told: 0.8 m wide takes the Titanic's 0.75 m flights.
    pub body_give: f64,
    /// A tick moving a body more radii than this goes fine, in steps of fine_step (ADR 0110).
    pub fast_radii: f64,
    pub fine_step: f64,
    /// ADR 0264: a walker meets every railing at its height, whichever platform's; off, its own's.
    pub rail_near: bool,
    /// ADR 0264: metres a tick; cornered, a body that made less and no headway stays. 0: never.
    pub corner_rest: f64,
    /// ADR 0271: metres; off its feet a body's foot is round by this at a top's edge. 0: flat.
    pub foot_round: f64,
    /// ADR 0275: metres of a railing's free end, of a stair's side, that hold a body by less. 0: none.
    pub end_bevel: f64,
    /// ADR 0280: metres; furniture she backs within this holds a body as she does. 0: it gives.
    pub backed_reach: f64,
    /// ADR 0288: a piece gone while another floats leaves those in it to their meters; off, out.
    pub outlast_a_piece: bool,
    pub body_height: f64,
    pub gravity: f64,
    /// Share of the closing speed two bodies part with, as of one mass: 0 together, 1 bounce.
    pub body_restitution: f64,
    /// A staggered body this fast bowls over one on its feet, credited to its sender (est.).
    pub body_impact_speed: f64,
    pub shove_windup: f64,
    pub shove_active: f64,
    pub shove_recovery: f64,
    /// Metres beyond the two bodies' edges.
    pub shove_reach: f64,
    /// Half-angle.
    pub shove_cone_deg: f64,
    /// Half-angle facing snaps to a target in, at windup start.
    pub autoaim_cone_deg: f64,
    pub knockback: f64,
    pub restagger_mult: f64,
    /// Once per landed shove, however many bodies it lands on.
    pub recoil: f64,
    pub stagger: f64,
    /// After a stagger ends, a shove within this pushes but never restaggers: time to shove back.
    pub stagger_guard: f64,
    pub hitstop: f64,
    pub hitstop_charged: f64,
    pub hitstop_braced: f64,
    /// m/s².
    pub stagger_friction: f64,
    /// Metres beyond a body's and a prop's edges.
    pub grab_reach: f64,
    pub grab_cone_deg: f64,
    /// Seconds a press that reaches nothing still stands (ADR 0291; 0 in the reference's rules).
    pub grab_buffer: f64,
    /// m/s into her that a body sent by a hit must lose to be told as slammed (ADR 0294; 0 never).
    pub slam_speed: f64,
    /// A jumper's share of a walk's quickening over an edge it can land on (ADR 0300; 0: none).
    pub mount_control: f64,
    /// m/s a strike changes a slender prop's speed by to send it over; 0 never (ADR 0302).
    pub fall_over_speed: f64,
    /// What touches a body is in reach whichever way it faces (ADR 0291; off in the reference's).
    pub grab_touching: bool,
    pub grip_angle_deg: f64,
    /// m/s².
    pub slide_friction: f64,
    pub vault_speed: f64,
    pub vault_lift: f64,
    pub railing_height: f64,
    /// Past it a face is no floor: up to where the face beside it becomes one, nobody walks.
    pub stand_limit_deg: f64,
    /// In that band a brace holds up to this tilt; anyone else slides into the corner (est.).
    pub brace_holds_to: f64,
    /// ADR 0106: off is the reference's rules, as the Unity goldens play them; on in ours.
    pub scramble_and_hang: bool,
    /// ADR 0106: m/s, from the stand limit to the brace's hold; drain a second.
    pub scramble_pace_low: f64,
    pub scramble_pace_high: f64,
    pub scramble_drain: f64,
    /// ADR 0106: slide and speed in m/s, reach in m past the edge, drain a second.
    pub hang_slide: f64,
    pub hang_reach: f64,
    pub hang_speed: f64,
    pub hang_drain: f64,
    /// 0…1; pull_up_onto is a cosine.
    pub pull_up_press: f64,
    pub pull_up_onto: f64,
    /// Dry friction kept wet, 0…1 (est. 0.6; slip-resistance testing, wet over dry 0.5–0.7).
    pub wet_grip: f64,
    pub step_height: f64,
    pub fall_stagger_per_m: f64,
    /// Onto a hatch, never over a railing, but for High jump (BonusKind.jump_height).
    pub jump_height: f64,
    /// Share of ground_accel, 0…1.
    pub air_control: f64,
    pub jump_cost: f64,
    /// Low enough for the steamer's double bottom, about a metre deep, to take a crawler.
    pub crawl_height: f64,
    /// m/s: on hands and knees, slower than a swimmer.
    pub crawl_speed: f64,
    /// 0…1, in the front arc, not off a full charge.
    pub brace_reduction: f64,
    pub brace_arc_deg: f64,
    /// Per second.
    pub brace_drain: f64,
    pub charge_threshold: f64,
    pub charge_full: f64,
    pub charged_knockback: f64,
    pub charge_walk: f64,
    pub charge_cost: f64,
    pub stamina_max: f64,
    pub stamina_regen: f64,
    pub stamina_regen_delay: f64,
    pub swim_speed: f64,
    pub swim_depth: f64,
    /// m/s²: a fall in dunks it under before it floats back up.
    pub dunk_drag: f64,
    /// Deepest a fall dunks, m under where it meets the water: speed past that is lost at once.
    pub dunk_depth: f64,
    pub float_speed: f64,
    pub wade_depth: f64,
    /// Below wade_depth, so a body at the waterline does not flicker between the two.
    pub stand_depth: f64,
    pub wade_speed: f64,
    /// At wade_depth: the cap eases to it from wade_speed as the water deepens.
    pub wade_speed_deep: f64,
    /// m³/s (est. 0.05).
    pub current_least_flow: f64,
    /// Metres (est. 8).
    pub current_reach: f64,
    /// m/s (est. 0.1).
    pub current_least: f64,
    /// At wade_depth, less in shallower; 0…1 (est. a half).
    pub current_wade_share: f64,
    /// m²/s, adult flood-safety limit (est. 0.6; Jonkman & Penning-Rowsell 2008, RESCDAM 2000).
    pub topple_hv: f64,
    /// Newtons, about what makes a standing adult step (est. 350: crowd-force, hose reaction).
    pub pour_topple: f64,
    /// Seconds, m, m/s and m³ at atmospheric pressure (est. 0.6, 3, 4, 50).
    pub blast_time: f64,
    pub blast_reach: f64,
    pub blast_speed: f64,
    pub blast_full_air: f64,
    /// Metres, m/s, metres of sea and seconds: what a room bursting does (ADR 0311); 0 for nothing.
    pub burst_reach: f64,
    pub burst_speed: f64,
    pub burst_full_head: f64,
    pub burst_stagger: f64,
    /// Under a deck with no air over the water, or dunked by a dive or a pour.
    pub breath_meter: f64,
    pub breath_regen: f64,
    pub cold_meter: f64,
    pub cold_regen: f64,
    /// Seconds a body soaked through takes to dry; 0 wets none (ADR 0160).
    pub soak_dries: f64,
    /// 0…1, lost by one soaked through: of its pace, of cold_regen, of what stops its slide.
    pub soak_slow: f64,
    pub soak_chill: f64,
    pub soak_slide: f64,
    /// Out of wind and swell (est. a half); never refills while swimming, so every match ends.
    pub pocket_cold_rate: f64,
    pub climb_reach: f64,
    pub climb_time: f64,
    /// m/s; never quicker than climb_time.
    pub ladder_speed: f64,
    pub climb_penalty: f64,
    /// A shove this long or longer before its target goes into the sea is not credited.
    pub credit_window: f64,
    /// Kilograms, what ShipProp.mass is weighed against.
    pub body_mass: f64,
    /// Slower, a crate pushes.
    pub crate_impact_speed: f64,
    /// 0…1. A push shares the speed, as with none.
    pub crate_restitution: f64,
    /// m/s at least: a laden crate bowls a body over as a shove does, however slow it came.
    pub crate_knockback: f64,
    /// 0…1. Cargo is not a person: a braced body is still staggered.
    pub crate_brace_reduction: f64,
    pub railing_hp: f64,
    pub railing_break_speed: f64,
    pub vault_damage: f64,
    pub crate_damage: f64,
    /// Below every crate's height (MatchConfig).
    pub crate_draft: f64,
    /// Not wade_depth, so how deep a body wades moves no crate.
    pub crate_lift_depth: f64,
    /// Planar speed kept a tick, 0…1, above 0.
    pub crate_float_drag: f64,
    /// Share of the heel's and trim's pull to her low side, 0…1, above 0: no grip angle holds it.
    pub crate_float_pull: f64,
    /// More than crate_lift_depth.
    pub crate_adrift_depth: f64,
    /// Less than crate_lift_depth: one afloat stays so as the water wavers.
    pub crate_aground_slack: f64,
    /// A funnel landing on a body (Hazards): m/s, seconds; no brace takes anything off.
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
            rail_near: false,
            corner_rest: 0.0,
            foot_round: 0.0,
            end_bevel: 0.0,
            backed_reach: 0.0,
            outlast_a_piece: false,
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
            grab_buffer: 0.0,
            slam_speed: 0.0,
            mount_control: 0.0,
            fall_over_speed: 0.0,
            grab_touching: false,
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
            burst_reach: 0.0,
            burst_speed: 0.0,
            burst_full_head: 0.0,
            burst_stagger: 0.0,
            breath_meter: 0.0,
            breath_regen: 0.0,
            cold_meter: 0.0,
            cold_regen: 0.0,
            soak_dries: 0.0,
            soak_slow: 0.0,
            soak_chill: 0.0,
            soak_slide: 0.0,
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

    pub fn load_default(data_root: &str) -> Result<BrawlRules, DataError> {
        let value = DataFiles::new(data_root).file(Self::RULES_PATH)?;
        RulesLoaders::read_brawl_rules(&value, Self::RULES_PATH)
    }

    /// For a match or a test to change without changing the loaded ones.
    pub fn copy(&self) -> Arc<BrawlRules> {
        Arc::new(self.clone())
    }

    /// The most the online prediction takes a body or crate to come at (ContactWatch, R7).
    pub fn fastest_speed(&self) -> f64 {
        SimMath::max(
            SimMath::max(self.walk_speed, self.vault_speed),
            SimMath::max(
                self.charged_knockback,
                SimMath::max(self.knockback, self.crate_knockback),
            ),
        )
    }

    /// A grip angle must be one that pulls, or a body past it would hold all the same.
    pub fn pulls_at(&self, slope_deg: f64) -> bool {
        self.idle_slide(slope_deg) > 0.0
    }

    /// m/s²: the slope's pull less slide_friction, never below 0.
    pub fn idle_slide(&self, slope_deg: f64) -> f64 {
        SimMath::max(
            (self.gravity * SimMath::sin(SimMath::deg_to_rad(slope_deg))) - self.slide_friction,
            0.0,
        )
    }

    /// The angle's tangent times wet_grip, less the share of its weight the water carries.
    pub fn wet_angle(&self, angle_deg: f64, depth: f64) -> f64 {
        if depth <= 0.0 {
            return angle_deg;
        }

        let buoyed = SimMath::clamp(depth / self.body_height, 0.0, 1.0);
        SimMath::rad_to_deg(SimMath::atan(
            SimMath::tan(SimMath::deg_to_rad(angle_deg)) * self.wet_grip * (1.0 - buoyed),
        ))
    }

    /// Over its feet, for trapped air: halfway from swim_depth to the top of its head.
    pub fn head_height(&self) -> f64 {
        self.head_height_height(self.body_height)
    }

    pub fn head_height_height(&self, height: f64) -> f64 {
        self.shrunk((self.swim_depth + self.body_height) * 0.5, height)
    }

    pub fn swim_depth_of_height(&self, height: f64) -> f64 {
        self.shrunk(self.swim_depth, height)
    }

    fn shrunk(&self, length: f64, height: f64) -> f64 {
        if height >= self.body_height {
            return length;
        }

        length * height / self.body_height
    }

    /// Crawling follows from where a body is, never from a button.
    pub fn height_at(&self, surfaces: &Surfaces, feet: Vec3) -> f64 {
        self.height_on(surfaces, feet, surfaces.landing(feet, Surfaces::NONE))
    }

    pub fn height_on(&self, surfaces: &Surfaces, feet: Vec3, ground: i32) -> f64 {
        if self.headroom_on(surfaces, feet, ground) < self.body_height {
            return self.crawl_height;
        }

        self.body_height
    }

    /// From its floor (not a blocker's top) to the lowest underside over step_height; else infinite.
    pub fn headroom(&self, surfaces: &Surfaces, feet: Vec3) -> f64 {
        self.headroom_on(surfaces, feet, surfaces.landing(feet, Surfaces::NONE))
    }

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
            ("corner_rest", self.corner_rest),
            ("foot_round", self.foot_round),
            ("end_bevel", self.end_bevel),
            ("backed_reach", self.backed_reach),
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
            ("soak_dries", self.soak_dries),
            ("grab_buffer", self.grab_buffer),
            ("slam_speed", self.slam_speed),
            ("mount_control", self.mount_control),
            ("fall_over_speed", self.fall_over_speed),
            ("burst_reach", self.burst_reach),
            ("burst_speed", self.burst_speed),
            ("burst_stagger", self.burst_stagger),
        ];
        for (field, value) in not_negative {
            if value < 0.0 {
                found.push(format!("brawl rules: {field} must not be negative"));
            }
        }

        if self.burst_reach > 0.0 && self.burst_full_head <= 0.0 {
            found.push("brawl rules: burst_full_head must be positive".to_string());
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
            ("soak_slow", self.soak_slow),
            ("soak_chill", self.soak_chill),
            ("soak_slide", self.soak_slide),
        ] {
            must(
                value < 0.0 || value > 1.0,
                &format!("{field} must be within 0…1"),
            );
        }

        // A railing holds a jumper so a perch keeps its defence; only High jump gives that up.
        must(
            self.jump_height >= self.railing_height,
            "jump_height must be below railing_height",
        );

        // In ticks: a threshold rounding onto the windup would make every held tap a charge.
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
