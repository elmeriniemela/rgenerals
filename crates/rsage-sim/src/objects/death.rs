//! SlowDeathBehavior's non-flung lifecycle at normal LOD speed. Original source
//! copyright Electronic Arts; see docs/LICENSE.md and docs/NOTICE.md.
use rsage_compat::random::Random;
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
    pub killer_science: bool,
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
    /// FX choice counts by INITIAL, MIDPOINT, FINAL; presentation itself is deferred.
    pub fx: [u32; 3],
    /// ObjectCreationList names by INITIAL, MIDPOINT, FINAL.
    #[serde(default)]
    pub ocl: [Vec<String>; 3],
    /// Fling/OCL/weapon effects require subsystems outside the current fire path.
    pub unsupported: bool,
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
    pub fn begin(&self, now: u32, rng: &mut Random) -> State {
        // Even zero variance consumes an integer draw, as does a one-entry FX list.
        let sink = self.sink_delay + rng.int(0, self.sink_variance as i32) as u32;
        let destruction =
            self.destruction_delay + rng.int(0, self.destruction_variance as i32) as u32;
        let midpoint = rng.int(
            (0.35 * destruction as f32) as i32,
            (0.65 * destruction as f32) as i32,
        ) as u32;
        State {
            sink: now + sink,
            midpoint: now + midpoint,
            destruction: now + destruction,
            midpoint_done: false,
            held: false,
            wake_delay: sink.min(destruction).min(midpoint),
        }
    }
}
#[derive(Debug, Clone)]
pub struct State {
    pub sink: u32,
    pub midpoint: u32,
    pub destruction: u32,
    pub midpoint_done: bool,
    pub held: bool,
    pub wake_delay: u32,
}
