//! Map trigger areas (PolygonTrigger.cpp), waypoints and an object's entered/exited bookkeeping
//! (Object::setTriggerAreaFlagsForChangeInPosition, updateTriggerAreaFlags). Original
//! source copyright Electronic Arts; see docs/LICENSE.md and docs/NOTICE.md.
//!
//! Only `isInside` is kept per area: the entered/exited flags and Team::setEnteredExited
//! feed script conditions this subset does not port.
use crate::pathfinding::{point_in_trigger, trigger_bounds};
use serde::{Deserialize, Serialize};

/// Object.h MAX_TRIGGER_AREA_INFOS.
const MAX_TRIGGER_AREA_INFOS: usize = 5;

/// One PolygonTrigger, in ThePolygonTriggerListPtr order (the reader prepends).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TriggerArea {
    pub name: String,
    pub points: Vec<[i32; 3]>,
}
impl TriggerArea {
    /// pointInTrigger.
    pub fn contains(&self, point: [i32; 2]) -> bool {
        point_in_trigger(&self.points, point)
    }
    /// getCenterPoint's x/y; the caller adds the ground height.
    pub fn center(&self) -> [f32; 2] {
        let (lo, hi) = trigger_bounds(&self.points);
        [(lo[0] + hi[0]) as f32 / 2.0, (lo[1] + hi[1]) as f32 / 2.0]
    }
    /// getRadius, as updateBounds computes it: the half "height" adds the y bounds.
    pub fn radius(&self) -> f32 {
        let (lo, hi) = trigger_bounds(&self.points);
        let half_width = (hi[0] - lo[0]) as f32 / 2.0;
        let half_height = (hi[1] + lo[1]) as f32 / 2.0;
        (half_height * half_height + half_width * half_width).sqrt()
    }
}

/// One map Waypoint, in TerrainLogic's list order; newMap snaps it to the ground.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Waypoint {
    pub position: [f32; 2],
    pub labels: [String; 3],
    /// Linked waypoints (indices) in getLink order.
    #[serde(default)]
    pub links: Vec<usize>,
}

/// Object's m_iPos, m_enteredOrExitedFrame and m_triggerInfo (area index, isInside).
#[derive(Debug, Clone, Default)]
pub struct Flags {
    position: [i32; 2],
    entered_or_exited_frame: u32,
    infos: Vec<(usize, bool)>,
}
impl Flags {
    /// setTriggerAreaFlagsForChangeInPosition after the projectile/inert check.
    /// Returns whether it called updateObjectsChangedTriggerAreas.
    pub fn moved(&mut self, areas: &[TriggerArea], position: [f32; 3], now: u32) -> bool {
        // REAL_TO_INT truncates; trigger areas compare on x/y only.
        let ipos = [position[0] as i32, position[1] as i32];
        if self.position == ipos {
            return false; // didn't move enough to change integer position
        }
        if self.entered_or_exited_frame != 0 && self.entered_or_exited_frame != now {
            self.update_flags();
        }
        let mut changed = false;
        // Check for exited: the source tests the previous integer position here.
        for info in &mut self.infos {
            if !areas[info.0].contains(self.position) {
                info.1 = false;
                self.entered_or_exited_frame = now;
                changed = true;
            }
        }
        self.position = ipos;
        for (index, area) in areas.iter().enumerate() {
            if self.infos.iter().any(|i| i.0 == index) || !area.contains(ipos) {
                continue;
            }
            // More nested areas than the object tracks only warns.
            if self.infos.len() < MAX_TRIGGER_AREA_INFOS {
                self.infos.push((index, true));
                self.entered_or_exited_frame = now;
                changed = true;
            }
        }
        changed
    }
    /// Object::isInside.
    pub fn inside(&self, area: usize) -> bool {
        self.infos.iter().any(|&(a, inside)| inside && a == area)
    }
    /// updateTriggerAreaFlags exactly as written: compaction stops at the first
    /// area the object has left, dropping it and every later one.
    fn update_flags(&mut self) {
        let mut j = 0;
        for i in 0..self.infos.len() {
            if !self.infos[j].1 {
                continue;
            }
            self.infos[j] = self.infos[i];
            j += 1;
        }
        self.infos.truncate(j);
    }
    pub fn hash_state(&self, crc: &mut rsage_compat::checksum::Crc) {
        for v in self.position {
            crc.update(&v.to_le_bytes());
        }
        crc.update(&self.entered_or_exited_frame.to_le_bytes());
        for &(index, inside) in &self.infos {
            crc.update(&(index as u32).to_le_bytes());
            crc.update(&[u8::from(inside)]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn square(name: &str, lo: i32, hi: i32) -> TriggerArea {
        TriggerArea {
            name: name.into(),
            points: vec![[lo, lo, 0], [hi, lo, 0], [hi, hi, 0], [lo, hi, 0]],
        }
    }

    #[test]
    fn center_and_radius_follow_update_bounds() {
        let a = TriggerArea {
            name: "a".into(),
            points: vec![
                [51, 1632, 0],
                [1967, 1632, 0],
                [1967, 2731, 0],
                [51, 2731, 0],
            ],
        };
        assert_eq!(a.center(), [1009.0, 2181.5]);
        // halfWidth 958, halfHeight (2731 + 1632) / 2.
        assert_eq!(a.radius(), (2181.5f32 * 2181.5 + 958.0 * 958.0).sqrt());
        assert!(a.contains([1009, 2181]) && !a.contains([1009, 1000]));
    }

    #[test]
    fn exits_use_the_previous_position_and_compaction_stops_at_the_first_exit() {
        let areas = [square("a", 0, 100), square("b", 50, 150)];
        let mut f = Flags::default();
        assert!(f.moved(&areas, [75.5, 60.9, 0.0], 1));
        assert_eq!(f.infos, [(0, true), (1, true)]);
        // Same integer position: nothing happens.
        assert!(!f.moved(&areas, [75.0, 60.0, 7.0], 1));
        // Leaving "a" is seen only on the next integer move.
        assert!(!f.moved(&areas, [120.0, 60.0, 0.0], 2));
        assert!(f.moved(&areas, [121.0, 60.0, 0.0], 3));
        assert_eq!(f.infos, [(0, false), (1, true)]);
        // The next frame's compaction stops at the exited first entry and drops "b"
        // too, so the object enters "b" again.
        assert!(f.moved(&areas, [122.0, 60.0, 0.0], 4));
        assert_eq!(f.infos, [(1, true)]);
        assert!(!f.moved(&areas, [123.0, 60.0, 0.0], 5));
    }
}
