//! TerrainLogic's script water tables: `setWaterHeight` and the per-frame
//! `changeWaterHeightOverTime` updates over the pathfinder's water polygons.

use super::*;

const LOGIC_FRAMES_PER_SECOND: u32 = 30;
/// TerrainLogic::MAX_DYNAMIC_WATER.
const MAX_DYNAMIC_WATER: usize = 64;

/// One `m_waterToUpdate` entry, by water polygon index.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Update {
    polygon: usize,
    change_per_frame: f32,
    target: f32,
    damage: f32,
    current: f32,
}

impl World {
    /// `getWaterHandleByName`: the water polygon trigger of that name. The water
    /// grid's handle is not ported (the grid is disabled here).
    fn water_handle(&self, name: &str) -> Option<usize> {
        let water = self.pathfinder.as_ref()?.water();
        water.polygons().iter().position(|p| p.name == name)
    }
    /// `Locomotor::getSurfaceHtAtPt`: the water height where the ground is under water
    /// (`TerrainLogic::isUnderwater`), else the ground height.
    pub(super) fn surface_height(
        terrain: Option<&crate::terrain::Terrain>,
        pathfinder: Option<&crate::route::Pathfinder>,
        x: f32,
        y: f32,
    ) -> f32 {
        let ground = terrain
            .and_then(|t| t.sample(x, y).ok())
            .map_or(0.0, |s| s.height);
        pathfinder
            .and_then(|p| p.water_height(x, y))
            .filter(|&w| ground < w)
            .unwrap_or(ground)
    }
    pub(super) fn water_height(&self, polygon: usize) -> f32 {
        self.pathfinder.as_ref().unwrap().water().polygons()[polygon].points[0][2] as f32
    }
    /// WATER_CHANGE_HEIGHT and WATER_CHANGE_HEIGHT_OVER_TIME.
    pub(super) fn script_water_height(
        &mut self,
        name: &str,
        height: f32,
        seconds: Option<f32>,
        damage: f32,
    ) {
        let Some(polygon) = self.water_handle(name) else {
            return;
        };
        let Some(seconds) = seconds else {
            self.set_water_height(polygon, height, damage, true);
            return;
        };
        // changeWaterHeightOverTime: a full table ignores the request; an entry for
        // the same water is replaced by the last one first.
        if self.water_updates.len() >= MAX_DYNAMIC_WATER {
            return;
        }
        if let Some(i) = self.water_updates.iter().position(|u| u.polygon == polygon) {
            self.water_updates.swap_remove(i);
        }
        let current = self.water_height(polygon);
        self.water_updates.push(Update {
            polygon,
            change_per_frame: (height - current) / (LOGIC_FRAMES_PER_SECOND as f32 * seconds),
            target: height,
            damage,
            current,
        });
    }
    /// `TerrainLogic::update`'s water tables, last entry first: water damage only on
    /// whole seconds, and always on the final step.
    pub(super) fn update_water(&mut self) {
        // The bridge damage states have not changed this frame now.
        self.bridges_changed = false;
        let damage_frame = self.tick.is_multiple_of(LOGIC_FRAMES_PER_SECOND);
        for i in (0..self.water_updates.len()).rev() {
            let u = self.water_updates[i].clone();
            let last = if u.change_per_frame > 0.0 {
                u.current + u.change_per_frame >= u.target
            } else {
                u.current + u.change_per_frame <= u.target
            };
            if last {
                self.set_water_height(u.polygon, u.target, u.damage, true);
                // The original's removal loop leaves the last entry in this slot.
                self.water_updates.swap_remove(i);
            } else {
                let current = u.current + u.change_per_frame;
                self.water_updates[i].current = current;
                let damage = if damage_frame { u.damage } else { 0.0 };
                self.set_water_height(u.polygon, current, damage, false);
            }
        }
    }
    /// `TerrainLogic::setWaterHeight` for a polygon: the points take the (integer)
    /// height, the pathfinder reclassifies the map on a change (or when forced), and
    /// rising water deals WATER damage to whatever is now underwater within the
    /// polygon's bounding diagonal of its center.
    pub(super) fn set_water_height(
        &mut self,
        polygon: usize,
        height: f32,
        damage: f32,
        force: bool,
    ) {
        let Some(finder) = self.pathfinder.as_mut() else {
            return;
        };
        let mut water = finder.water().clone();
        let previous = water.polygons()[polygon].points[0][2] as f32;
        let height = water.set_height(polygon, height);
        let points = water.polygons()[polygon].points.clone();
        if (force || previous != height)
            && let Err(note) = finder.set_water(water.clone())
        {
            self.boundary(0, format!("water height: {note}"));
            return;
        }
        if !(damage > 0.0 && height > previous) {
            return;
        }
        let (lo, hi) = crate::pathfinding::trigger_bounds(&points);
        let (w, h) = ((hi[0] - lo[0]) as f32, (hi[1] - lo[1]) as f32);
        let center = [lo[0] as f32 + w / 2.0, lo[1] as f32 + h / 2.0];
        let reach = (w * w + h * h).sqrt();
        let Some(terrain) = self.terrain.clone() else {
            return;
        };
        let victims: Vec<u32> = self
            .objects()
            .filter(|o| {
                self.partition
                    .as_ref()
                    .is_none_or(|p| p.entry(o.actor.id).is_some())
            })
            .filter(|o| {
                let (dx, dy) = (o.position[0] - center[0], o.position[1] - center[1]);
                dx * dx + dy * dy <= reach * reach
                    && water
                        .sample(&terrain, o.position[0], o.position[1])
                        .is_ok_and(|s| s.underwater)
            })
            .map(|o| o.actor.id)
            .collect();
        for id in victims {
            self.attempt_damage(id, damage, crate::damage_types::DamageType::Water, "NORMAL");
        }
    }
}
