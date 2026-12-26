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
        finder.adjust_destination(&m.mover, &UnitsView(self), m.pos, dest, group);
        finder.update_goal(&m.mover, *dest, crate::route::LAYER_GROUND);
        self.pathfinder = Some(finder);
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
            finder.find_ground_path(start, pos, 6)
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
        self.group_move(ids, position, false, source);
    }
    /// groupMoveToPosition with addWaypoint (MSG_ADD_WAYPOINT): no formation, column
    /// paths or gather; each member's individual destination is appended to its path.
    pub(super) fn group_add_waypoint(&mut self, ids: &[u32], position: [f32; 3]) {
        self.group_move(ids, position, true, CommandSource::Player);
    }
    fn group_move(&mut self, ids: &[u32], position: [f32; 3], append: bool, source: CommandSource) {
        if !self.movement_enabled {
            self.group_move_unpathed(ids, position, source);
            return;
        }
        // A parked jet stores the order and takes off first (JetAIUpdate::aiDoCommand).
        let cmd = if append {
            JetCommand::AppendWaypoint(position)
        } else {
            JetCommand::MoveTo(position)
        };
        let ids: Vec<u32> = ids
            .iter()
            .copied()
            .filter(|&id| {
                // AIGroup excludes held riders. ChinookAIUpdate must still see
                // commands while held for a combat drop so it can defer them.
                self.object(id)
                    .is_some_and(|o| !o.held || o.ai().is_some_and(Ai::defers_chinook_command))
                    && !self.jet_gate(id, source, cmd)
                    && !self.hack_gate(id, source, cmd)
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
        // A selected structure without an AI stays in the group (AIGroup::add) but
        // is never told to move; getMinMaxAndCenter counts every (unheld, as filtered
        // above) member with an AI, a motionless one too.
        let counted: Vec<(u32, [f32; 3])> = ids
            .iter()
            .filter_map(|&id| self.object(id))
            .filter(|o| o.ai.is_some())
            .map(|o| (o.actor.id, o.position))
            .collect();
        if members.is_empty() || counted.is_empty() {
            return;
        }
        let mut center = [0.0; 3];
        let mut min = [f32::MAX; 2];
        let mut max = [-f32::MAX; 2];
        for (_, pos) in &counted {
            for (i, v) in center.iter_mut().enumerate() {
                *v += pos[i];
            }
            for i in 0..2 {
                min[i] = min[i].min(pos[i]);
                max[i] = max[i].max(pos[i]);
            }
        }
        for v in &mut center {
            *v /= counted.len() as f32;
        }
        // getMinMaxAndCenter: a formation when the first counted member has one (the
        // others' IDs are not compared) and at least two members count. Helicopters
        // and airborne jets keep their spread instead.
        let first_formation = self.object(counted[0].0).map_or(0, |o| o.formation_id);
        let flying = members.iter().any(|m| {
            let t = &self.templates[self.object(m.mover.id).unwrap().template];
            t.is_kind_of("PRODUCED_AT_HELIPAD") || (t.is_kind_of("AIRCRAFT") && m.mover.airborne)
        });
        let formation = !append && counted.len() >= 2 && first_formation != 0 && !flying;
        let (unscaled_min, unscaled_max) = (min, max);
        let path = if append || formation {
            None
        } else {
            self.group_ground_path(&members, position, center, min, max)
        };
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
        // Helicopters widen the clamp margin by their major radius; fixed-wing aircraft
        // by ten cells, and an airborne one is never gathered.
        let mut extra: f32 = 0.0;
        let mut airborne_jet = false;
        for m in &members {
            let id = m.mover.id;
            let t = &self.templates[self.object(id).unwrap().template];
            if t.is_kind_of("PRODUCED_AT_HELIPAD") {
                let major = self.partition.as_ref().and_then(|p| p.entry(id));
                extra = extra.max(major.map_or(0.0, |e| e.geometry.major));
            } else if t.is_kind_of("AIRCRAFT") {
                airborne_jet |= m.mover.airborne;
                extra = extra.max(10.0 * CELL);
            }
        }
        let margin = (4.0 * CELL + extra) as i32 as f32;
        let terrain = self.terrain.clone().unwrap();
        let e = terrain.info().extent;
        let factor = self.group_config.click_to_gather;
        let mut gather =
            source == CommandSource::Player && factor > 0.0 && !airborne_jet && !formation;
        for i in 0..2 {
            let delta = (max[i] - min[i]) * (factor - 1.0) * 0.5;
            min[i] -= delta;
            max[i] += delta;
            gather &= position[i] >= min[i] && position[i] <= max[i];
        }
        let mut goal = position;
        if !(e.lo[0] + margin < goal[0]
            && goal[0] < e.hi[0] - margin
            && e.lo[1] + margin < goal[1]
            && goal[1] < e.hi[1] - margin)
        {
            clamp(&mut goal, e.lo, e.hi, margin);
            goal[2] = terrain.sample(goal[0], goal[1]).map_or(0.0, |s| s.height);
        }
        // Both dimensions intentionally use width, after ScaleRect2D.
        let dx = ((max[0] - min[0]) / CELL) as i32;
        if gather && !append && dx.wrapping_mul(dx) < 2000 {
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
        if formation {
            self.group_move_formation(&members, goal, center, unscaled_min, unscaled_max, source);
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
            // A unit moved on its own leaves its formation.
            if let Some(i) = self.index(m.mover.id) {
                self.objects[i].as_mut().unwrap().formation_id = 0;
            }
            let v = [m.pos[0] - center[0], m.pos[1] - center[1]];
            let length = (v[0] * v[0] + v[1] * v[1])
                .sqrt()
                .min(6.0 * m.mover.bounding_radius);
            let v = normalize(v);
            let mut dest = [goal[0] + v[0] * length, goal[1] + v[1] * length, 0.0];
            // getLayerHeight on the group destination's layer: a deck goal stays on it.
            let layer = terrain.layer_for_destination(goal);
            dest[2] = terrain.layer_height(dest[0], dest[1], layer);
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
                if append {
                    ai.follow_path_append(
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
                } else {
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
                }
            });
        }
    }
    /// `friend_moveFormationToPos`: each member follows the group's ground path shifted
    /// by its formation offset, from the first optimized node six cells past the start
    /// to the last one six cells short of the end, then its offset spot at the path's
    /// end. Without such a span it moves straight to that spot (the path's end, or
    /// the clicked goal without a path).
    fn group_move_formation(
        &mut self,
        members: &[Member],
        pos: [f32; 3],
        center: [f32; 3],
        min: [f32; 2],
        max: [f32; 2],
        source: CommandSource,
    ) {
        let path = self.group_ground_path(members, pos, center, min, max);
        let far = (6.0 * CELL) * (6.0 * CELL);
        let mut end_point = pos;
        let mut span: Option<Vec<[f32; 3]>> = None;
        if let Some(p) = &path
            && !p.nodes.is_empty()
        {
            let mut nodes = vec![0];
            while let Some(n) = p.nodes[*nodes.last().unwrap()].next_optimized {
                nodes.push(n);
            }
            let start_point = p.nodes[0].pos;
            end_point = p.nodes.last().unwrap().pos;
            let start = nodes
                .iter()
                .position(|&n| distance(p.nodes[n].pos, start_point) > far);
            let end = nodes
                .iter()
                .rposition(|&n| distance(p.nodes[n].pos, end_point) > far);
            if let (Some(s), Some(e)) = (start, end)
                && s < e
            {
                span = Some(nodes[s..=e].iter().map(|&n| p.nodes[n].pos).collect());
            }
        }
        for m in members {
            let id = m.mover.id;
            let offset = self.object(id).map_or([0.0; 2], |o| o.formation_offset);
            let shift = |p: [f32; 3]| [p[0] + offset[0], p[1] + offset[1], p[2]];
            let mut dest = shift(end_point);
            match &span {
                Some(points) => {
                    let mut waypoints: Vec<[f32; 3]> = points.iter().map(|&p| shift(p)).collect();
                    self.adjust_group_destination(m, &mut dest, None);
                    waypoints.push(dest);
                    self.group_ai_command(id, waypoints, false, source);
                }
                None => self.ai_move_to(id, dest, source),
            }
        }
    }
    /// `aiMoveToPosition` for one unit.
    fn ai_move_to(&mut self, id: u32, dest: [f32; 3], source: CommandSource) {
        let Some(o) = self.object(id) else { return };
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
                dest,
                mobile,
                forbid_player_commands,
                source,
            )
        });
    }
    /// getMinMaxAndCenter's counted members (not held, with an AI) and their mean
    /// position.
    fn formation_center(&self, ids: &[u32]) -> Option<(Vec<u32>, [f32; 3])> {
        let counted: Vec<u32> = ids
            .iter()
            .copied()
            .filter(|&id| self.object(id).is_some_and(|o| !o.held && o.ai.is_some()))
            .collect();
        if counted.is_empty() {
            return None;
        }
        let mut center = [0.0; 3];
        for &id in &counted {
            let p = self.object(id).unwrap().position;
            for i in 0..3 {
                center[i] += p[i];
            }
        }
        let n = counted.len() as f32;
        Some((counted, center.map(|v| v / n)))
    }
    /// `AIGroup::groupScatter` (X): every mobile member with an AI, farthest from the
    /// group center first, moves four bounding circle radii straight away from the
    /// center, which shifts 0.01 left before each member (so one standing on it still
    /// has a direction).
    pub(super) fn group_scatter(&mut self, ids: &[u32], source: CommandSource) {
        let Some((_, mut center)) = self.formation_center(ids) else {
            return;
        };
        let mut order: Vec<(u32, f32)> = vec![];
        for &id in ids {
            let Some(index) = self.index(id) else {
                continue;
            };
            let o = self.objects[index].as_ref().unwrap();
            if o.held || o.ai.is_none() || self.templates[o.template].is_kind_of("IMMOBILE") {
                continue;
            }
            let p = o.position;
            if let (Some(mover), Some(finder)) = (self.mover(index), self.pathfinder.as_mut()) {
                finder.remove_goal(&mover);
            }
            order.push((id, distance(p, center)));
        }
        order.sort_by(|a, b| b.1.total_cmp(&a.1));
        for (id, _) in order {
            center[0] -= 0.01;
            let o = self.object(id).unwrap();
            let p = o.position;
            let radius = self.bounding_circle_radius(o.template).unwrap_or(0.0);
            let delta = normalize([p[0] - center[0], p[1] - center[1]]);
            let dest = [
                p[0] + delta[0] * 4.0 * radius,
                p[1] + delta[1] * 4.0 * radius,
                p[2],
            ];
            self.ai_move_to(id, dest, source);
        }
    }
    /// `AIGroup::groupCreateFormation` (Ctrl+F): a group already in formation (by its
    /// first member, or a lone member with one) leaves it; otherwise every member with
    /// an AI takes a new formation ID and its offset from the group center.
    pub(super) fn group_create_formation(&mut self, ids: &[u32]) {
        let Some((counted, center)) = self.formation_center(ids) else {
            return;
        };
        let first = self.object(counted[0]).map_or(0, |o| o.formation_id);
        let mut formation = counted.len() >= 2 && first != 0;
        let last = ids
            .last()
            .and_then(|&id| self.object(id))
            .map_or(0, |o| o.formation_id);
        if ids.len() == 1 && last != 0 {
            formation = true;
        }
        let next = self.next_formation_id;
        self.next_formation_id = next.wrapping_add(1).max(1);
        let id = if formation { 0 } else { next };
        for &member in ids {
            let Some(index) = self.index(member) else {
                continue;
            };
            let o = self.objects[index].as_mut().unwrap();
            if o.ai.is_none() {
                continue;
            }
            o.formation_id = id;
            o.formation_offset = [o.position[0] - center[0], o.position[1] - center[1]];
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
        dest[2] = terrain.layer_height(dest[0], dest[1], terrain.layer_for_destination(pos));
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
