//! Literal PartitionManager boundary-distance and non-contact/non-bridge Weapon range subset.
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RangeDefinition {
    pub attack_range: f32,
    pub minimum_range: f32,
    pub bounding_circle_radius: f32,
}
impl RangeDefinition {
    pub fn validate(&self) -> bool {
        [
            self.attack_range,
            self.minimum_range,
            self.bounding_circle_radius,
        ]
        .iter()
        // "Unlimited" weapons use AttackRange sentinels (1,000,000 in stock data, up to
        // 1e18 in mods); range checks compare squares, which must stay finite.
        .all(|v| *v >= 0.0 && (v * v).is_finite())
            && self.attack_range >= self.minimum_range
    }
}
#[derive(Debug, Clone, Serialize)]
pub struct Query {
    pub source: u32,
    pub target: u32,
    pub distance_squared: f32,
    pub vector: [f32; 3],
    pub within_range: bool,
}
/// Original distCalcProc_BoundaryAndBoundary_2D arithmetic, including vector shrink.
/// Caller supplies validated, bounded inputs. Z is intentionally ignored.
pub fn boundary_distance(a: [f32; 3], b: [f32; 3], ra: f32, rb: f32) -> (f32, [f32; 3]) {
    let mut diff = [b[0] - a[0], b[1] - a[1], 0.0];
    let actual_squared = diff[0] * diff[0] + diff[1] * diff[1];
    let mut shrink = 1.0;
    let mut squared = actual_squared;
    let total_radius = ra + rb;
    if total_radius > 0.0 {
        let actual = actual_squared.sqrt();
        let distance = actual - total_radius;
        if distance <= 0.0 {
            shrink = 0.0;
            squared = 0.0;
        } else {
            shrink = distance / actual;
            squared = distance * distance;
        }
    }
    diff[0] *= shrink;
    diff[1] *= shrink;
    (squared, diff)
}
/// RATIONALIZE_ATTACK_RANGE is defined in original Weapon.cpp: no 0.5 tolerance.
pub fn within_range(distance_squared: f32, maximum: f32, minimum: f32) -> bool {
    let maximum = effective_range(maximum);
    let minimum = effective_range(minimum);
    let maximum_squared = maximum * maximum;
    let minimum_squared = minimum * minimum;
    if distance_squared < minimum_squared {
        return false;
    }
    distance_squared <= maximum_squared
}

/// WeaponTemplate range undersize: quarter of original 10-unit pathfind cell;
/// neutral RANGE bonus only in this probe.
pub fn effective_range(value: f32) -> f32 {
    let result = value * 1.0 - 10.0 * 0.25;
    if result < 0.0 { 0.0 } else { result }
}
