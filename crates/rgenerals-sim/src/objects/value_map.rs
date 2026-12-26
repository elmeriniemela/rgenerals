//! The partition cells' cash value map (`PartitionCell::m_cashValue`): each object's
//! `Object::addValue` contribution at its last cell maintenance, summed on demand, and
//! `PartitionManager::getNearestGroupWithValue` for SKIRMISH_ATTACK_NEAREST_GROUP_WITH_VALUE.
use super::*;
use crate::scripts::Engine;

/// `m_partitionLastValue`: where the object last added its BuildCost, how far (its
/// vision range) and for whom.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub(super) struct ValueMark {
    center: [f32; 2],
    radius: f32,
    /// The template, whose BuildCost is the value.
    template: usize,
    player: u32,
}

impl World {
    /// `Object::handleValueMap` (removeValue, then addValue): nothing for an object
    /// under construction, effectively dead or without a shroud clearing range.
    pub(super) fn handle_value_map(&mut self, id: u32) {
        let Some(index) = self.index(id) else { return };
        let o = self.objects[index].as_ref().unwrap();
        let range = self
            .retained
            .shroud_ranges
            .get(o.template)
            .map_or(0.0, |r| r.0);
        let range = o.shroud_clearing_range.unwrap_or(range) * o.sight_scalar;
        let constructing = self.under_construction_site(id);
        let mark =
            (!constructing && !Self::effectively_dead(o) && range > 0.0).then(|| ValueMark {
                center: [o.position[0], o.position[1]],
                radius: self.vision_range(id).unwrap_or(0.0),
                template: o.template,
                player: o.actor.player,
            });
        self.objects[index].as_mut().unwrap().last_value = mark;
    }
    /// `getNearestGroupWithValue(ALLOW_ENEMIES, VOT_CashValue, greaterThan)`: from
    /// the cell under `from`, iterateCellsBreadthFirst (left, top, right, bottom; a
    /// cell's neighbors are queued as the next cell is taken) finds the first cell
    /// whose enemy cash value is above `required` (compared unsigned; `greaterThan`
    /// is the required value itself, so 0 never matches). The answer is the cell's
    /// corner, cell index times cell size, without the extent's origin.
    pub(super) fn nearest_group_with_value(
        &self,
        player: u32,
        from: [f32; 3],
        required: i32,
    ) -> Option<[f32; 3]> {
        let p = self.partition.as_ref()?;
        let (counts, _, inv) = p.grid();
        let [w, h] = counts;
        let enemies: Vec<u32> = self
            .players
            .as_ref()
            .map_or(vec![], |r| r.players.iter().map(|q| q.id).collect())
            .into_iter()
            .filter(|&q| self.player_enemies(player, q))
            .collect();
        // doValueAffect for every enemy's mark: 1 - distance / (cell radius + 1).
        let mut cells = vec![0u32; (w * h) as usize];
        let specs = &self.construction.as_ref()?.specs;
        for o in self.objects() {
            let Some(m) = &o.last_value else { continue };
            if !enemies.contains(&m.player) {
                continue;
            }
            let [cx, cy] = p.world_to_cell(m.center);
            let r = p.world_to_cell_dist(m.radius).max(1);
            let fr = (r + 1) as f32;
            let value = specs[m.template].cost.max(0) as u32;
            for (x1, x2, y) in crate::shroud::circle(cx, cy, r) {
                if y < 0 || y >= h || x1 >= w || x2 < 0 {
                    continue;
                }
                for x in x1.max(0)..=x2.min(w - 1) {
                    let d = (((x - cx) as f64).powi(2) + ((y - cy) as f64).powi(2)).sqrt() as f32;
                    let mul = (1.0 - d / fr).clamp(0.0, 1.0);
                    let i = (y * w + x) as usize;
                    cells[i] = cells[i].wrapping_add((value as f32 * mul) as u32);
                }
            }
        }
        let greater = required != 0;
        let required = required as u32;
        let matches =
            |i: usize| (cells[i] > required && greater) || (cells[i] < required && !greater);
        let [sx, sy] = p.world_to_cell([from[0], from[1]]);
        if !(0..w).contains(&sx) || !(0..h).contains(&sy) {
            return None;
        }
        let mut done = vec![false; (w * h) as usize];
        let mut queue = std::collections::VecDeque::new();
        done[(sy * w + sx) as usize] = true;
        queue.push_back([sx, sy]);
        let [mut x, mut y] = [sx, sy];
        while !queue.is_empty() {
            // The bottom neighbor's test is `curY + 1 > 0` in the original; a cell
            // past the last row (undefined there) is skipped.
            for [nx, ny] in [[x - 1, y], [x, y - 1], [x + 1, y], [x, y + 1]] {
                if (0..w).contains(&nx) && (0..h).contains(&ny) {
                    let i = (ny * w + nx) as usize;
                    if !done[i] {
                        done[i] = true;
                        queue.push_back([nx, ny]);
                    }
                }
            }
            [x, y] = queue.pop_front().unwrap();
            if matches((y * w + x) as usize) {
                let size = 1.0 / inv;
                return Some([x as f32 * size, y as f32 * size, 0.0]);
            }
        }
        None
    }
    /// doSkirmishAttackNearestGroupWithValue: with a GREATER or GREATER_EQUAL
    /// comparison the team's AI group attack-moves to the nearest cell richer in enemy
    /// value; other comparisons (and no such cell) leave the original's location
    /// unset, which is not ported: nothing is ordered.
    pub(super) fn skirmish_attack_nearest_value(
        &mut self,
        engine: &Engine,
        team: &str,
        value: i32,
    ) {
        let Some(instance) = self.script_team(engine, team) else {
            return;
        };
        let group = self.team_group(instance);
        let Some(center) = self.group_center(&group) else {
            return;
        };
        let owner = self.players.as_ref().and_then(|r| {
            let t = self.teams.as_ref()?.instances.get(instance as usize)?;
            r.teams.get(t.prototype).map(|p| p.owner)
        });
        let Some(player) = owner else { return };
        if let Some(goal) = self.nearest_group_with_value(player, center, value) {
            self.group_attack_move(&group, goal, CommandSource::Script);
        }
    }
}
