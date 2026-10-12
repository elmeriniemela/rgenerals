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
    /// Fling/OCL/weapon effects require subsystems outside the current fire path.
    pub unsupported: bool,
}
impl SlowDeath {
    pub fn weight(&self, actual: f32, clipped: f32, maximum: f32) -> i32 {
        let overkill = (actual - clipped) as i32;
        let bonus = (overkill as f32 / maximum * self.overkill_bonus) as i32;
        (self.probability + bonus).max(1)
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
    pub fn phase(&self, phase: usize, rng: &mut Random) {
        if self.fx[phase] > 0 {
            rng.int(0, self.fx[phase] as i32 - 1);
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
