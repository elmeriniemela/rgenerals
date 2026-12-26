//! SlowDeathBehavior's lifecycle at normal LOD speed. Original source
//! copyright Electronic Arts; see docs/LICENSE.md and docs/NOTICE.md.
use rgenerals_compat::random::Random;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DieMux {
    pub death_types: Vec<String>,
    pub veterancy_levels: Vec<String>,
    pub exempt_status: Vec<String>,
    pub required_status: Vec<String>,
}
impl DieMux {
    pub fn applicable(&self, death: &str, veterancy: &str, status: &[&str]) -> bool {
        self.death_types.iter().any(|s| s == death)
            && self.veterancy_levels.iter().any(|s| s == veterancy)
            && !self
                .exempt_status
                .iter()
                .any(|s| status.contains(&s.as_str()))
            && self
                .required_status
                .iter()
                .all(|s| status.contains(&s.as_str()))
    }
}
/// One `CrateData` template named by a `CreateCrateDie`.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Crate {
    pub chance: f32,
    /// `VeterancyLevel` index the dying object must have.
    pub veterancy: Option<u8>,
    /// `KilledByType`: kinds the killer must have all of (empty: no test).
    pub killed_by: Vec<String>,
    /// KillerScience the killer's player must have.
    #[serde(default)]
    pub killer_science: Option<String>,
    /// CrateObject: crate templates and their chances (a contiguous distribution).
    #[serde(default)]
    pub objects: Vec<(String, f32)>,
    /// OwnedByMaker: the crate joins the dying object's player.
    #[serde(default)]
    pub owned_by_maker: bool,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SlowDeath {
    pub mux: DieMux,
    pub sink_rate: f32,
    pub sink_delay: u32,
    pub sink_variance: u32,
    pub destruction_delay: u32,
    pub destruction_variance: u32,
    pub probability: i32,
    pub overkill_bonus: f32,
    /// FXList names by INITIAL, MIDPOINT, FINAL (one is picked per phase).
    pub fx: [Vec<String>; 3],
    /// ObjectCreationList names by INITIAL, MIDPOINT, FINAL.
    #[serde(default)]
    pub ocl: [Vec<String>; 3],
    /// Weapon names by INITIAL, MIDPOINT, FINAL (`createAndFireTempWeapon`).
    #[serde(default)]
    pub weapons: [Vec<String>; 3],
    /// `FlingForce`, `FlingForceVariance`, `FlingPitch` and `FlingPitchVariance`
    /// (radians) when the force is above zero.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fling: Option<[f32; 4]>,
    /// HelicopterSlowDeathBehaviorModuleData extras.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub heli: Option<HeliDeath>,
    /// JetSlowDeathBehaviorModuleData extras.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub jet: Option<Box<JetDeath>>,
    /// BattleBusSlowDeathBehaviorModuleData extras.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bus: Option<Box<super::battle_bus::BusDeath>>,
    /// NeutronMissileSlowDeathBehavior's enabled blast waves.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub neutron: Vec<super::neutron::NeutronWave>,
    /// NeutronMissileSlowDeathBehavior's ScorchMarkSize.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub neutron_scorch: f32,
}
fn is_zero(v: &f32) -> bool {
    *v == 0.0
}
/// `JetSlowDeathBehaviorModuleData` (delays in frames, `RollRateDelta` and
/// `FallHowFast` as fractions). Each FX list plays with its OCL.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct JetDeath {
    pub ocl_on_ground: Option<String>,
    pub ocl_initial: Option<String>,
    pub delay_secondary: u32,
    pub ocl_secondary: Option<String>,
    pub ocl_hit_ground: Option<String>,
    pub delay_final: u32,
    pub ocl_final: Option<String>,
    /// FXOnGroundDeath, FXInitialDeath, FXSecondary, FXHitGround and FXFinalBlowUp.
    #[serde(default)]
    pub fx: [Option<String>; 5],
    pub roll_rate: f32,
    pub roll_rate_delta: f32,
    pub pitch_rate: f32,
    pub fall_how_fast: f32,
}
/// JetSlowDeathBehavior's runtime fields (frames 0 = not yet / done).
#[derive(Debug, Clone, Copy, serde::Serialize, serde::Deserialize)]
pub struct JetState {
    pub death_frame: u32,
    pub on_ground_frame: u32,
    pub roll_rate: f32,
}
/// `HelicopterSlowDeathBehaviorModuleData` (angles in radians, rates per frame,
/// delays in frames). Each FX list plays with its OCL; the attached particle system
/// is the game client's.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct HeliDeath {
    pub spiral_turn_rate: f32,
    pub spiral_forward_speed: f32,
    pub spiral_damping: f32,
    pub min_self_spin: f32,
    pub max_self_spin: f32,
    pub self_spin_update_delay: f32,
    pub self_spin_update_amount: f32,
    pub fall_how_fast: f32,
    pub blade_delay: [f32; 2],
    pub max_braking: f32,
    pub ground_to_final: f32,
    pub ocl_blade: Option<String>,
    pub ocl_eject_pilot: Option<String>,
    pub ocl_hit_ground: Option<String>,
    pub ocl_final: Option<String>,
    /// FXBlade, FXHitGround and FXFinalBlowUp.
    #[serde(default)]
    pub fx: [Option<String>; 3],
    /// BladeBoneName and its pristine position in the default model (host-prepared;
    /// None when the model has no such bone).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub blade_bone: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub blade_offset: Option<[f32; 3]>,
    pub final_rubble: Option<String>,
}
/// HelicopterSlowDeathBehavior's runtime fields.
#[derive(Debug, Clone, Copy, serde::Serialize, serde::Deserialize)]
pub struct HeliState {
    /// `m_orbitDirection` (always ORBIT_DIRECTION_LEFT).
    pub orbit: i32,
    pub forward_angle: f32,
    pub forward_speed: f32,
    pub self_spin: f32,
    pub towards_max: bool,
    pub last_spin_frame: u32,
    pub blade_fly_off: u32,
    pub hit_ground_frame: u32,
}
impl SlowDeath {
    pub fn weight(&self, actual: f32, clipped: f32, maximum: f32) -> i32 {
        let overkill = (actual - clipped) as i32;
        // x87 truncation of NaN (an inactive body's 0/0) is the integer indefinite.
        let ratio = overkill as f32 / maximum * self.overkill_bonus;
        let bonus = if ratio.is_finite() && ratio.abs() < 2147483648.0 {
            ratio as i32
        } else {
            i32::MIN
        };
        self.probability.wrapping_add(bonus).max(1)
    }
    /// `SlowDeathBehavior::beginSlowDeath`'s timers. A HULK under the script's
    /// hulk lifetime override (`hulk_override`) sinks at once and is gone in a second.
    pub fn begin(&self, now: u32, rng: &mut Random, hulk_override: bool) -> State {
        let (sink, midpoint, destruction) = if hulk_override {
            (1, 30 / 2 + 1, 30 + 1)
        } else {
            // Even zero variance consumes an integer draw, as does a one-entry FX list.
            let sink = self.sink_delay + rng.int(0, self.sink_variance as i32) as u32;
            let destruction =
                self.destruction_delay + rng.int(0, self.destruction_variance as i32) as u32;
            let midpoint = rng.int(
                (0.35 * destruction as f32) as i32,
                (0.65 * destruction as f32) as i32,
            ) as u32;
            (sink, midpoint, destruction)
        };
        State {
            sink: now + sink,
            midpoint: now + midpoint,
            destruction: now + destruction,
            midpoint_done: false,
            held: false,
            flung: false,
            bounced: false,
            wake_delay: sink.min(destruction).min(midpoint),
            heli: None,
            jet: None,
        }
    }
}
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct State {
    pub sink: u32,
    pub midpoint: u32,
    pub destruction: u32,
    pub midpoint_done: bool,
    pub held: bool,
    /// FLUNG_INTO_AIR and BOUNCED: the timers wait while a flung corpse flies.
    pub flung: bool,
    pub bounced: bool,
    pub wake_delay: u32,
    pub heli: Option<HeliState>,
    pub jet: Option<JetState>,
}
