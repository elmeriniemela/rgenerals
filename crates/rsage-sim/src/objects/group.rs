//! AIGroup.cpp groupMoveToPosition: infantry and ground-vehicle columns along a
//! shared ground path, then the individual fallback for everything else.
use super::*;
const CELL: f32 = crate::pathfinding::CELL_SIZE;
#[derive(Debug, Clone, Copy, Serialize)]
pub struct GroupConfig {
    pub min_infantry: i32,
    pub min_vehicles: i32,
    pub min_distance: f32,
    pub distance_requires_group: f32,
    pub click_to_gather: f32,
    /// AIData SkirmishGroupFudgeDistance.
    pub skirmish_fudge: f32,
}
impl Default for GroupConfig {
    fn default() -> Self {
        Self {
            min_infantry: 3,
            min_vehicles: 4,
            min_distance: 100.0,
            distance_requires_group: 0.0,
            click_to_gather: 1.0,
            skirmish_fudge: 0.0,
        }
    }
}
fn distance(a: [f32; 3], b: [f32; 3]) -> f32 {
    let dx = a[0] - b[0];
    let dy = a[1] - b[1];
    dx * dx + dy * dy
}
fn normalize(v: [f32; 2]) -> [f32; 2] {
    let len = (v[0] * v[0] + v[1] * v[1]).sqrt();
    if len > 0.0 {
        [v[0] / len, v[1] / len]
    } else {
        v
    }
}
fn dot(v: [f32; 2], p: [f32; 3], center: [f32; 3]) -> f32 {
    (p[0] - center[0]) * v[0] + (p[1] - center[1]) * v[1]
}
/// computeGroundPath's counted members: infantry and non-aircraft vehicles.
fn ground(m: &Member) -> bool {
    m.mover.infantry || (m.mover.vehicle && !m.mover.aircraft)
}
fn clamp(p: &mut [f32; 3], lo: [f32; 3], hi: [f32; 3], margin: f32) {
    for i in 0..2 {
        p[i] = p[i].max(lo[i] + margin).min(hi[i] - margin);
    }
}
#[derive(Clone)]
struct Member {
    mover: Mover,
    pos: [f32; 3],
    priority: i32,
    column: i32,
    five: i32,
}
impl World {
    pub fn set_group_config(&mut self, config: GroupConfig) -> Result<(), String> {
        if self.tick != 0
            || config.min_infantry < 1
            || config.min_vehicles < 1
            || [
                config.min_distance,
                config.distance_requires_group,
                config.click_to_gather,
                config.skirmish_fudge,
            ]
            .iter()
            .any(|v| !v.is_finite() || *v < 0.0)
        {
            return Err("invalid initial group movement configuration".into());
        }
        self.group_config = config;
        let mut crc = Crc::default();
        crc.update(&self.config_crc.to_le_bytes());
        crc.update(&serde_json::to_vec(&config).unwrap());
        self.config_crc = crc.value();
        Ok(())
    }
    fn group_ai_command(
        &mut self,
        id: u32,
        path: Vec<[f32; 3]>,
        tighten: bool,
        source: CommandSource,
    ) {
        // ChinookAIUpdate defers before privateFollowPath/privateTightenToPosition
        // test isMobile; ordinary held or disabled members ignore the order.
        if !self
            .object(id)
            .is_some_and(|o| self.is_mobile(o) || o.ai().is_some_and(Ai::defers_chinook_command))
        {
            return;
        }
        self.command(id, source, |ai, view, rng, effects, data, ctx| {
            let ModuleData::AiUpdate {
                forbid_player_commands,
                ..
            } = *data
            else {
                unreachable!()
            };
            ai.group_move(
                view,
                id,
                rng,
                effects,
                ctx,
                path,
                tighten,
                forbid_player_commands,
            )
        });
    }
    fn adjust_group_destination(
        &mut self,
        m: &Member,
        dest: &mut [f32; 3],
        group: Option<[f32; 3]>,
    ) {
        let mut finder = self.pathfinder.take().unwrap();
        let before = finder.uninitialized_reads();
        finder.adjust_destination(&m.mover, &UnitsView(self), m.pos, dest, group);
        finder.update_goal(&m.mover, *dest, crate::route::LAYER_GROUND);
        let reads = finder.uninitialized_reads() - before;
        self.pathfinder = Some(finder);
        if reads > 0 {
            self.boundary(m.mover.id, "move: tightenPath uninitialized position read");
        }
    }
    /// friend_computeGroundPath, including goal removal even below the group threshold;
    /// the path starts at the counted member closest to the group center.
    fn group_ground_path(
        &mut self,
        members: &[Member],
        pos: [f32; 3],
        center: [f32; 3],
        min: [f32; 2],
        max: [f32; 2],
    ) -> Option<crate::route::Path> {
        let c = self.group_config;
        let mut finder = self.pathfinder.take().unwrap();
        let result = (|| {
            let mut dist = 4.0 * c.distance_requires_group * c.distance_requires_group;
            let mut chosen = None;
            let mut center_dist = dist * 10.0;
            for (i, m) in members.iter().enumerate() {
                finder.remove_goal(&m.mover);
                if !ground(m) {
                    continue;
                }
                dist = dist.min(distance(m.pos, pos));
                let d = distance(m.pos, center);
                if chosen.is_none() || d < center_dist {
                    chosen = Some(i);
                    center_dist = d;
                }
            }
            let start = members[chosen?].pos;
            let infantry = members.iter().filter(|m| m.mover.infantry).count();
            let vehicles = members.iter().filter(|m| ground(m)).count() - infantry;
            let dx = max[0] - min[0];
            let dy = max[1] - min[1];
            if dx * dx + dy * dy > c.distance_requires_group * c.distance_requires_group {
                dist = dx * dx + dy * dy;
            }
            if dist < c.min_distance * c.min_distance {
                return None;
            }
            let close = dist > c.distance_requires_group * c.distance_requires_group
                || infantry > 6
                || vehicles > 4
                || members.iter().filter(|m| m.mover.infantry).all(|m| {
                    finder.is_line_passable(&m.mover, &UnitsView(self), m.pos, start, false, true)
                });
            if !close {
                return None;
            }
            let before = finder.uninitialized_reads();
            let path = finder.find_ground_path(start, pos, 6);
            let reads = finder.uninitialized_reads() - before;
            if reads > 0 {
                self.boundary(
                    members[0].mover.id,
                    "move: findGroundPath uninitialized neighbor cost read",
                );
            }
            path
        })();
        self.pathfinder = Some(finder);
        result
    }
    pub(super) fn group_move_to_position(
        &mut self,
        ids: &[u32],
        position: [f32; 3],
        source: CommandSource,
    ) {
        if !self.movement_enabled {
            self.group_move_unpathed(ids, position, source);
            return;
        }
        // A parked jet stores the order and takes off first (JetAIUpdate::aiDoCommand).
        let ids: Vec<u32> = ids
            .iter()
            .copied()
            .filter(|&id| {
                !self.jet_gate(id, source, JetCommand::MoveTo(position))
                    && !self.hack_gate(id, source, JetCommand::MoveTo(position))
            })
            .collect();
        let ids = ids.as_slice();
        if ids.is_empty() {
            return;
        }
        let mut members: Vec<Member> = ids
            .iter()
            .filter_map(|&id| {
                let index = self.index(id)?;
                let o = self.objects[index].as_ref()?;
                Some(Member {
                    mover: self.mover(index)?,
                    pos: o.position,
                    priority: self.move_priorities[o.template],
                    column: 0,
                    five: 0,
                })
            })
            .collect();
        if members.len() != ids.len() {
            self.boundary(
                ids[0],
                "move: group member without ground movement not ported",
            );
            return;
        }
        let mut center = [0.0; 3];
        let mut min = [f32::MAX; 2];
        let mut max = [-f32::MAX; 2];
        for m in &members {
            for (i, v) in center.iter_mut().enumerate() {
                *v += m.pos[i];
            }
            for i in 0..2 {
                min[i] = min[i].min(m.pos[i]);
                max[i] = max[i].max(m.pos[i]);
            }
        }
        for v in &mut center {
            *v /= members.len() as f32;
        }
        let path = self.group_ground_path(&members, position, center, min, max);
        let mut did = [false; 2];
        if let Some(p) = &path {
            for (vehicles, done) in did.iter_mut().enumerate() {
                let vehicles = vehicles == 1;
                let lane: Vec<Member> = members
                    .iter()
                    .filter(|m| ground(m) && m.mover.vehicle == vehicles)
                    .cloned()
                    .collect();
                *done = self.group_columns(&lane, p, position, center, source, vehicles);
            }
        }
        let terrain = self.terrain.clone().unwrap();
        let e = terrain.info().extent;
        let factor = self.group_config.click_to_gather;
        let mut gather = source == CommandSource::Player && factor > 0.0;
        for i in 0..2 {
            let delta = (max[i] - min[i]) * (factor - 1.0) * 0.5;
            min[i] -= delta;
            max[i] += delta;
            gather &= position[i] >= min[i] && position[i] <= max[i];
        }
        let mut goal = position;
        if !(e.lo[0] + 40.0 < goal[0]
            && goal[0] < e.hi[0] - 40.0
            && e.lo[1] + 40.0 < goal[1]
            && goal[1] < e.hi[1] - 40.0)
        {
            clamp(&mut goal, e.lo, e.hi, 40.0);
            goal[2] = terrain.sample(goal[0], goal[1]).map_or(0.0, |s| s.height);
        }
        // Both dimensions intentionally use width, after ScaleRect2D.
        let dx = ((max[0] - min[0]) / CELL) as i32;
        if gather && dx.wrapping_mul(dx) < 2000 {
            members.reverse();
            members.sort_by(|a, b| distance(a.pos, goal).total_cmp(&distance(b.pos, goal)));
            for m in &members {
                let mut clipped = goal;
                clamp(&mut clipped, e.lo, e.hi, self.partition_cell_size * 0.5);
                self.group_ai_command(m.mover.id, vec![clipped], true, source);
            }
            for m in &members {
                self.pathfinder
                    .as_mut()
                    .unwrap()
                    .update_pos(&m.mover, m.pos);
            }
            return;
        }
        // Column members already have their paths; the rest move individually.
        members.retain(|m| !(ground(m) && did[usize::from(m.mover.vehicle)]));
        if members.is_empty() {
            return;
        }
        for m in &members {
            self.pathfinder.as_mut().unwrap().remove_goal(&m.mover);
        }
        members.reverse();
        members.sort_by(|a, b| distance(a.pos, goal).total_cmp(&distance(b.pos, goal)));
        let center = members[0].pos;
        for m in members {
            let v = [m.pos[0] - center[0], m.pos[1] - center[1]];
            let length = (v[0] * v[0] + v[1] * v[1])
                .sqrt()
                .min(6.0 * m.mover.bounding_radius);
            let v = normalize(v);
            let mut dest = [goal[0] + v[0] * length, goal[1] + v[1] * length, 0.0];
            dest[2] = terrain.sample(dest[0], dest[1]).map_or(0.0, |s| s.height);
            self.adjust_group_destination(&m, &mut dest, Some(goal));
            clamp(&mut dest, e.lo, e.hi, self.partition_cell_size * 0.5);
            let id = m.mover.id;
            let mobile = self.object(id).is_some_and(|o| self.is_mobile(o));
            self.command(id, source, |ai, view, rng, effects, data, ctx| {
                let ModuleData::AiUpdate {
                    forbid_player_commands,
                    ..
                } = *data
                else {
                    unreachable!()
                };
                ai.move_to_position(
                    view,
                    id,
                    rng,
                    effects,
                    ctx,
                    dest,
                    mobile,
                    forbid_player_commands,
                    source,
                )
            });
        }
    }
    /// Without movement services groupMoveToPosition's formation, gather and
    /// pathfinder placement are not ported: every mobile member gets the destination.
    fn group_move_unpathed(&mut self, ids: &[u32], position: [f32; 3], source: CommandSource) {
        for &id in ids {
            let o = self.object(id).unwrap();
            let mobile = self.is_mobile(o);
            self.command(id, source, |ai, view, rng, effects, data, ctx| {
                let ModuleData::AiUpdate {
                    forbid_player_commands,
                    ..
                } = *data
                else {
                    unreachable!()
                };
                ai.move_to_position(
                    view,
                    id,
                    rng,
                    effects,
                    ctx,
                    position,
                    mobile,
                    forbid_player_commands,
                    source,
                )
            });
        }
        if let Some(&first) = ids.first() {
            self.boundary(first, "move: group formation/pathfinding not ported");
        }
    }
    /// friend_moveInfantryToPos / friend_moveVehicleToPos, with occupancy/commands
    /// applied in sorted order.
    fn group_columns(
        &mut self,
        members: &[Member],
        path: &crate::route::Path,
        pos: [f32; 3],
        center: [f32; 3],
        source: CommandSource,
        vehicles: bool,
    ) -> bool {
        let terrain = self.terrain.clone().unwrap();
        // clampToMap: an AI player's units stay inside the maximum pathfind extent.
        let computer = members
            .last()
            .is_some_and(|m| self.ai_controlled(m.mover.id));
        let min = if vehicles {
            self.group_config.min_vehicles
        } else {
            self.group_config.min_infantry
        };
        let Some(plans) = columns(
            members, path, pos, center, min, &terrain, computer, vehicles,
        ) else {
            return false;
        };
        for m in members {
            self.pathfinder.as_mut().unwrap().remove_goal(&m.mover);
        }
        for (m, mut waypoints) in plans {
            self.adjust_group_destination(&m, waypoints.last_mut().unwrap(), None);
            self.group_ai_command(m.mover.id, waypoints, false, source);
        }
        true
    }
}
/// Geometry/column arithmetic of friend_moveInfantryToPos (three columns, five at the
/// goal, move-priority ranks) and friend_moveVehicleToPos (two columns, three at the
/// goal, three unfiltered balancing passes), before goal adjustment.
#[allow(clippy::too_many_arguments)]
fn columns(
    members: &[Member],
    path: &crate::route::Path,
    pos: [f32; 3],
    center: [f32; 3],
    min_units: i32,
    terrain: &crate::terrain::Terrain,
    computer: bool,
    vehicles: bool,
) -> Option<Vec<(Member, Vec<[f32; 3]>)>> {
    let mut nodes = vec![0];
    while let Some(n) = path.nodes[*nodes.last().unwrap()].next_optimized {
        nodes.push(n);
    }
    let first = path.nodes[0].pos;
    let end = path.last().pos;
    let start_index = nodes
        .iter()
        .position(|&n| distance(path.nodes[n].pos, first) > 3600.0)?;
    let end_index = nodes
        .iter()
        .rposition(|&n| distance(path.nodes[n].pos, end) > 3600.0)?;
    let start = path.nodes[nodes[start_index]].pos;
    let last = path.nodes[nodes[end_index]].pos;
    let mut forward = normalize([start[0] - first[0], start[1] - first[1]]);
    let end_vector = normalize([end[0] - last[0], end[1] - last[1]]);
    let end_normal = normalize([-end_vector[1], end_vector[0]]);
    let mut normal = normalize([-forward[1], forward[0]]);
    if (members.len() as i32) < min_units {
        return None;
    }
    if members
        .iter()
        .any(|m| distance(m.pos, first) > distance(m.pos, end))
    {
        forward = end_vector;
        normal = end_normal;
    }
    let mut sorted = members.to_vec();
    sorted.reverse();
    sorted.sort_by(|a, b| dot(normal, b.pos, center).total_cmp(&dot(normal, a.pos, center)));
    let count = sorted.len() as i32;
    for (i, m) in sorted.iter_mut().enumerate() {
        if vehicles {
            m.column = 1 - i as i32 / ((count + 1) / 2).max(1);
            if m.column == 0 {
                m.column = -1;
            }
            m.five = (1 - i as i32 / ((count + 1) / 3).max(1)).max(-1);
            if count < 5 {
                m.five = m.column;
            }
        } else {
            m.column = (1 - i as i32 / ((count + 1) / 3).max(1)).max(-1);
            m.five = (2 - i as i32 / ((count + 3) / 5).max(1)).max(-2);
            if count < 16 {
                m.five = m.column;
            }
        }
    }
    sorted.reverse();
    sorted.sort_by(|a, b| {
        let key = |m: &Member| {
            let adjust = match m.priority {
                _ if vehicles => 0.0,
                1 => -100.0 * CELL,
                0 => -200.0 * CELL,
                _ => 0.0,
            };
            adjust + (m.pos[0] - center[0]) * forward[0] + (m.pos[1] - center[1]) * forward[1]
        };
        key(b).total_cmp(&key(a))
    });
    // Pick the least-filled lane closest to the unit's own (offset by `half`).
    let balance = |counts: &mut [i32], lanes: &[usize], col: i32, half: i32| {
        let min = lanes.iter().map(|&i| counts[i]).min().unwrap();
        let mut best = 0;
        let mut delta = i32::MAX;
        for &i in lanes {
            let d = (half + col - i as i32).abs();
            if counts[i] == min && d < delta {
                best = i;
                delta = d;
            }
        }
        counts[best] += 1;
        best as i32 - half
    };
    if vehicles {
        // The move-priority filter is compiled out: every pass rebalances every unit.
        let mut col2 = [0; 3];
        let mut col3 = [0; 3];
        for _ in 0..3 {
            for m in &mut sorted {
                m.column = balance(&mut col2, &[0, 2], m.column, 1);
                m.five = balance(&mut col3, &[0, 1, 2], m.five, 1);
                if count < 5 {
                    m.five = m.column;
                }
            }
        }
    } else {
        let mut col3 = [0; 3];
        let mut col5 = [0; 5];
        for priority in (0..=2).rev() {
            for m in &mut sorted {
                if m.priority == priority {
                    m.column = balance(&mut col3, &[0, 1, 2], m.column, 1);
                    m.five = balance(&mut col5, &[0, 1, 2, 3, 4], m.five, 2);
                    if count < 16 {
                        m.five = m.column;
                    }
                }
            }
        }
    }
    let (lane_offset, goal_offset) = match vehicles {
        true if count < 5 => (CELL * 1.5, CELL * 1.5),
        true => (CELL * 1.5, CELL * 3.2),
        false => (CELL * 2.1, CELL * 2.2),
    };
    let mut factors = [0; 5];
    let e = if computer {
        terrain.info().maximum_pathfind_extent
    } else {
        terrain.info().extent
    };
    let mut plans = vec![];
    for m in sorted {
        let factor = factors[(m.five + 2) as usize];
        factors[(m.five + 2) as usize] += 1;
        let mut waypoints = vec![];
        let mut prev = m.pos;
        let mut previous = 0;
        let mut ni = start_index;
        while ni < nodes.len() {
            let mut dest = path.nodes[nodes[ni]].pos;
            let Some(next) = nodes[ni + 1..]
                .iter()
                .copied()
                .find(|&n| distance(path.nodes[n].pos, dest) > 3600.0)
            else {
                break;
            };
            let before = path.nodes[nodes[previous]].pos;
            let after = path.nodes[next].pos;
            let corner = [after[0] - before[0], after[1] - before[1]];
            let cn = normalize([-corner[1], corner[0]]);
            for i in 0..2 {
                dest[i] += lane_offset * m.column as f32 * cn[i];
                if factor & 1 != 0 {
                    dest[i] += 0.5 * CELL * cn[i];
                } else {
                    dest[i] -= 0.5 * CELL * cn[i];
                }
            }
            let cur = [dest[0] - prev[0], dest[1] - prev[1]];
            clamp(&mut dest, e.lo, e.hi, 10.0);
            if corner[0] * cur[0] + corner[1] * cur[1] > 0.0 {
                waypoints.push(dest);
                prev = dest;
            }
            ni += 1;
            if ni >= nodes.len() {
                break;
            }
            for i in previous + 1..ni {
                if distance(path.nodes[nodes[i]].pos, path.nodes[nodes[ni]].pos) > 3600.0 {
                    previous = i;
                }
            }
        }
        let mut dest = pos;
        for i in 0..2 {
            dest[i] += goal_offset * m.five as f32 * end_normal[i];
            if factor & 1 != 0 {
                dest[i] += CELL * end_normal[i];
            }
            if !vehicles {
                dest[i] += (m.priority - 2) as f32 * CELL * end_vector[i];
            }
            dest[i] -= factor as f32 * goal_offset * end_vector[i];
        }
        dest[2] = terrain.sample(dest[0], dest[1]).map_or(0.0, |s| s.height);
        while let Some(&prev) = waypoints.last() {
            if dot(end_vector, dest, prev) > 0.0 {
                break;
            }
            waypoints.pop();
        }
        clamp(&mut dest, e.lo, e.hi, 10.0);
        waypoints.push(dest);
        plans.push((m, waypoints));
    }
    Some(plans)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn original_infantry_column_order_and_waypoint_bits() {
        let data: serde_json::Value =
            serde_json::from_str(include_str!("../../../../tools/group_vectors.json")).unwrap();
        let terrain = crate::terrain::Terrain::new(
            122,
            122,
            1,
            vec![0; 122 * 122],
            vec![0; 16 * 122],
            vec![[120, 120]],
            0,
        )
        .unwrap();
        let point = |v: &serde_json::Value| std::array::from_fn(|i| v[i].as_f64().unwrap() as f32);
        for (case, c) in data["cases"].as_array().unwrap().iter().enumerate() {
            let members: Vec<_> = c["units"]
                .as_array()
                .unwrap()
                .iter()
                .enumerate()
                .map(|(i, u)| Member {
                    pos: point(&u["position"]),
                    priority: u["priority"].as_i64().unwrap() as i32,
                    column: 0,
                    five: 0,
                    mover: Mover {
                        id: i as u32 + 1,
                        bounding_radius: 7.0,
                        crusher: false,
                        human: true,
                        infantry: true,
                        vehicle: false,
                        dozer: false,
                        harvester: false,
                        no_collide: false,
                        surfaces: crate::pathfinding::LOCOMOTORSURFACE_GROUND,
                        downhill_only: false,
                        ignored_obstacle: 0,
                        can_path_through_units: false,
                        airborne: false,
                        aircraft: false,
                        adjusts_aircraft_destination: false,
                    },
                })
                .collect();
            let mut path = crate::route::Path::default();
            let nodes = c["path"].as_array().unwrap();
            path.nodes = nodes
                .iter()
                .enumerate()
                .map(|(i, p)| crate::route::PathNode {
                    pos: point(p),
                    layer: 0,
                    can_optimize: true,
                    next_optimized: (i + 1 < nodes.len()).then_some(i + 1),
                    next_optimized_dist: 0.0,
                    next_optimized_dir: [0.0; 2],
                })
                .collect();
            let mut center = [0.0; 3];
            for m in &members {
                for (i, v) in center.iter_mut().enumerate() {
                    *v += m.pos[i];
                }
            }
            for v in &mut center {
                *v /= members.len() as f32;
            }
            let result = columns(
                &members,
                &path,
                point(&c["destination"]),
                center,
                3,
                &terrain,
                false,
                false,
            );
            assert_eq!(
                result.is_some(),
                c["expected"]["columns"].as_bool().unwrap(),
                "case {case}"
            );
            let plans = result.unwrap_or_default();
            assert_eq!(
                plans.len(),
                c["expected"]["orders"].as_array().unwrap().len(),
                "case {case}"
            );
            for ((member, waypoints), expected) in plans
                .iter()
                .zip(c["expected"]["orders"].as_array().unwrap())
            {
                assert_eq!(
                    member.mover.id as u64,
                    expected["id"].as_u64().unwrap(),
                    "order {case}"
                );
                let tmp = ((member.five as u32) << 16) | (member.column as u32 & 0xffff);
                assert_eq!(
                    tmp,
                    expected["tmp"].as_i64().unwrap() as u32,
                    "columns {case}"
                );
                let bits: Vec<_> = waypoints.iter().map(|p| p.map(f32::to_bits)).collect();
                let expected: Vec<[u32; 3]> =
                    serde_json::from_value(expected["path_bits"].clone()).unwrap();
                assert_eq!(
                    bits, expected,
                    "waypoints case {case} unit {}",
                    member.mover.id
                );
            }
        }
    }
}
