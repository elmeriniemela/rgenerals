//! AIPathfind.cpp ground-column and closest-destination searches.
use super::*;

impl Pathfinder {
    /// clearCellForDiameter, non-crusher, on a layer's cells (falling back to the
    /// ground as getCell does). Fixed infantry has CrushableLevel 0.
    pub fn clear_cell_for_diameter(&self, x: i32, y: i32, layer: u8, diameter: i32) -> i32 {
        let radius = diameter / 2;
        let above = if radius == 0 { 1 } else { radius };
        let mut clear = true;
        for i in x - radius..x + above {
            let edge_x = i == x - radius || i == x + above - 1;
            for j in y - radius..y + above {
                let edge_y = j == y - radius || j == y + above - 1;
                if edge_x && edge_y && radius > 1 {
                    continue;
                }
                let Some(c) = self.get_cell_on(layer, i, j) else {
                    return 0;
                };
                if self.cells[c].kind != CELL_CLEAR {
                    clear = false;
                }
                // Supported infantry is not crushable; vehicles/fences are excluded.
                if !clear {
                    break;
                }
            }
        }
        if clear {
            return if radius == 0 { 1 } else { radius * 2 };
        }
        if diameter < 2 {
            return 0;
        }
        self.clear_cell_for_diameter(x, y, layer, diameter - 2)
    }
    /// isGroundPathPassable: every cell along the line is clear for the diameter,
    /// except that a bridge layer's cells reached from the same layer always pass
    /// (groundPathPassableCallback).
    fn ground_line_passable(
        &mut self,
        from: [f32; 3],
        layer: u8,
        to: [f32; 3],
        diameter: i32,
    ) -> bool {
        let (s, _) = self.world_to_cell(from);
        let (e, _) = self.world_to_cell(to);
        self.iterate_cells_along_line(s, e, layer, |pf, from, to, x, y| {
            let to_layer = pf.cells[to].layer;
            if pf.clear_cell_for_diameter(x, y, to_layer, diameter) == diameter {
                return 0;
            }
            if from.is_some_and(|f| to_layer != LAYER_GROUND && pf.cells[f].layer == to_layer) {
                return 0;
            }
            1
        }) == 0
    }
    /// Path::optimizeGroundPath. Keep its mutable dx/dy straight-step fallback.
    fn optimize_ground(&mut self, path: &mut Path, diameter: i32) {
        // At most 3 steps are optimized onto or off a bridge before a point is kept.
        const ALLOWED_STEPS: usize = 3;
        let last = path.nodes.len() - 1;
        let mut anchor = 0;
        while anchor != last {
            let mut found = false;
            let mut layer = path.nodes[anchor].layer;
            let mut cur_layer = layer;
            let mut farthest = anchor + 1;
            let mut count = 0;
            while farthest < last {
                count += 1;
                let node_layer = path.nodes[farthest].layer;
                if cur_layer == LAYER_GROUND {
                    if node_layer != cur_layer {
                        layer = node_layer;
                        if count > ALLOWED_STEPS {
                            break;
                        }
                    }
                } else if path.nodes[farthest + 1].layer != cur_layer && count > ALLOWED_STEPS {
                    break;
                }
                cur_layer = node_layer;
                farthest += 1;
            }
            for node in (anchor + 1..=farthest).rev() {
                let a = path.nodes[anchor].pos;
                let b = path.nodes[node].pos;
                let mut passable = self.ground_line_passable(a, layer, b, diameter);
                if !passable {
                    let mut dx = (b[0] - a[0]) as i32;
                    let mut dy = (b[1] - a[1]) as i32;
                    let mut might = false;
                    if dx == 0 {
                        might = true;
                        for n in (anchor + 1..node).rev() {
                            dx = (path.nodes[n + 1].pos[0] - path.nodes[n].pos[0]) as i32;
                            if dx != 0 {
                                might = false;
                            }
                        }
                    }
                    if dy == 0 {
                        might = true;
                        for n in (anchor + 1..node).rev() {
                            dy = (path.nodes[n + 1].pos[1] - path.nodes[n].pos[1]) as i32;
                            if dy != 0 {
                                might = false;
                            }
                        }
                    }
                    if dx == dy {
                        might = true;
                        for n in (anchor + 1..node).rev() {
                            dx = (path.nodes[n + 1].pos[0] - path.nodes[n].pos[0]) as i32;
                            dy = (path.nodes[n + 1].pos[1] - path.nodes[n].pos[1]) as i32;
                            if dy != dx {
                                might = false;
                            }
                        }
                    }
                    if dx == -dy {
                        might = true;
                        for n in (anchor + 1..node).rev() {
                            dx = (path.nodes[n + 1].pos[0] - path.nodes[n].pos[0]) as i32;
                            dy = (path.nodes[n + 1].pos[1] - path.nodes[n].pos[1]) as i32;
                            if dy != -dx {
                                might = false;
                            }
                        }
                    }
                    passable = might;
                }
                if passable {
                    path.set_next_optimized(anchor, Some(node));
                    anchor = node;
                    found = true;
                    break;
                }
            }
            if !found {
                path.set_next_optimized(anchor, Some(anchor + 1));
                anchor += 1;
            }
        }
        anchor = 0;
        while let Some(node) = path.nodes[anchor].next_optimized {
            if let Some(next) = path.nodes[node].next_optimized {
                let a = path.nodes[anchor].pos;
                let b = path.nodes[node].pos;
                let dx = b[0] - a[0];
                let dy = b[1] - a[1];
                if dx * dx + dy * dy < CELL_SIZE * CELL_SIZE * 3.9 {
                    path.set_next_optimized(anchor, Some(next));
                }
            }
            let Some(next) = path.nodes[anchor].next_optimized else {
                break;
            };
            anchor = next;
        }
        path.optimized = true;
    }
    /// findGroundPath: ignores unit occupancy for supported infantry; the search
    /// starts on the source's layer, ends on the destination's and changes layers at
    /// bridge entry cells.
    pub fn find_ground_path(
        &mut self,
        from: [f32; 3],
        raw_to: [f32; 3],
        diameter: i32,
    ) -> Option<Path> {
        self.zones.set_all_passable(false);
        if self
            .find_hierarchical_path(true, LOCOMOTORSURFACE_GROUND, from, raw_to, false, false)
            .is_none()
        {
            self.zones.set_all_passable(true);
        }
        if raw_to[0] == 0.0 && raw_to[1] == 0.0 {
            return None;
        }
        let mut to = raw_to;
        let mut clip_from = from;
        self.clip(&mut clip_from, &mut to);
        self.tunneling = false;
        let destination_layer = self.layer_for_destination(to);
        let (mut cell, _) = self.world_to_cell(to);
        if self.clear_cell_for_diameter(cell[0], cell[1], destination_layer, diameter) != diameter {
            let mut found = false;
            for offset in 1..8 {
                let old = cell;
                for d in [
                    [offset, 0],
                    [0, offset],
                    [-offset, 0],
                    [-offset, 0],
                    [0, -offset],
                    [0, -offset],
                    [offset, 0],
                    [offset, 0],
                ] {
                    cell[0] += d[0];
                    cell[1] += d[1];
                    if self.clear_cell_for_diameter(cell[0], cell[1], destination_layer, diameter)
                        == diameter
                    {
                        found = true;
                        break;
                    }
                }
                if found {
                    break;
                }
                cell = old;
            }
            if !found {
                return None;
            }
        }
        let goal = self.get_cell_on(destination_layer, cell[0], cell[1])?;
        if !self.allocate_info(goal, cell) {
            return None;
        }
        let (start, _) = self.world_to_cell(clip_from);
        let layer = self.layer_for_destination(from);
        let mut parent = self.get_clipped_cell_on(layer, clip_from);
        if parent != goal && !self.allocate_info(parent, start) {
            self.release_info(goal);
            return None;
        }
        let z1 = self
            .zones
            .effective_zone(LOCOMOTORSURFACE_GROUND, false, self.cells[parent].zone);
        let z2 = self
            .zones
            .effective_zone(LOCOMOTORSURFACE_GROUND, false, self.cells[goal].zone);
        if z1 != z2 {
            self.release_info(goal);
            self.release_info(parent);
            return None;
        }
        self.start_pathfind(parent, goal);
        self.open = parent as u32;
        self.closed = NONE;
        // newCostSoFar is declared per parent but never initialized, so a goal met as
        // the first neighbor reads its stack slot: the last cost computed for the
        // previous parent, as compiled; 0 before any.
        let mut previous_cost = 0;
        while self.open != NONE {
            parent = self.open as usize;
            self.open = self.remove_from_open_list(parent, self.open);
            if parent == goal {
                let mut path = Path::default();
                self.prepend_cells(&mut path, from, goal, false);
                self.optimize_ground(&mut path, diameter);
                self.release_info(parent);
                self.clean_open_and_closed_lists();
                return Some(path);
            }
            self.closed = self.put_on_closed_list(parent, self.closed);
            self.check_change_layers(parent);
            let s = [self.x_index(parent), self.y_index(parent)];
            let e = [self.x_index(goal), self.y_index(goal)];
            let parent_layer = self.cells[parent].layer;
            self.iterate_cells_along_line(s, e, parent_layer, |pf, prev, to, x, y| {
                let Some(prev) = prev else {
                    return 0;
                };
                let to_layer = pf.cells[to].layer;
                if pf.on_list(to)
                    || pf.clear_cell_for_diameter(x, y, to_layer, diameter) != diameter
                {
                    return 1;
                }
                if !pf.allocate_info(to, [x, y]) {
                    return 1;
                }
                let cost =
                    (pf.cost_so_far_value(prev) as f32 + 0.5 * COST_ORTHOGONAL as f32) as u32;
                pf.info_mut(to).blocked_by_ally = false;
                let remaining = pf.cost_to_goal(to, goal);
                pf.set_cost_so_far(to, cost);
                pf.set_parent(to, prev);
                pf.set_total_cost(to, pf.cost_so_far_value(to) + remaining);
                pf.open = pf.put_on_sorted_open_list(to, pf.open);
                0
            });
            let mut flags = [false; 8];
            for i in 0..8 {
                let coord = [s[0] + DELTA[i][0], s[1] + DELTA[i][1]];
                let Some(new) = self.get_cell_on(parent_layer, coord[0], coord[1]) else {
                    continue;
                };
                if self.cells[new].layer == LAYER_GROUND
                    && !self.zones.is_passable(coord[0], coord[1])
                    && ![[3, 3], [-3, 3], [3, -3], [-3, -3]]
                        .iter()
                        .any(|d| self.zones.is_passable(coord[0] + d[0], coord[1] + d[1]))
                {
                    continue;
                }
                let on_list = self.on_list(new);
                if new == goal {
                    let cost = previous_cost;
                    let remaining = self.cost_to_goal(new, goal);
                    if on_list && self.cost_so_far_value(new) <= cost {
                        continue;
                    }
                    self.set_cost_so_far(new, cost);
                    self.set_parent(new, parent);
                    self.set_total_cost(new, self.cost_so_far_value(new) + remaining);
                    if self.closed(new) {
                        self.closed = self.remove_from_closed_list(new, self.closed);
                    }
                    if self.open(new) {
                        self.open = self.remove_from_open_list(new, self.open);
                    }
                    self.open = self.put_on_sorted_open_list(new, self.open);
                    continue;
                }
                if i >= 4 && !flags[ADJACENT[i - 4]] && !flags[ADJACENT[i - 3]] {
                    continue;
                }
                let new_layer = self.cells[new].layer;
                let clear = self.clear_cell_for_diameter(coord[0], coord[1], new_layer, diameter);
                if self.cells[new].kind != CELL_CLEAR || self.cells[new].pinched {
                    continue;
                }
                flags[i] = true;
                if !self.allocate_info(new, coord) {
                    continue;
                }
                let mut cost = self.cost_so_far(new, parent);
                if clear < diameter {
                    cost =
                        (cost as f32 + 0.6 * ((diameter - clear) * COST_ORTHOGONAL) as f32) as u32;
                }
                previous_cost = cost;
                self.info_mut(new).blocked_by_ally = false;
                let remaining = self.cost_to_goal(new, goal);
                if on_list && self.cost_so_far_value(new) <= cost {
                    continue;
                }
                self.set_cost_so_far(new, cost);
                self.set_parent(new, parent);
                self.set_total_cost(new, self.cost_so_far_value(new) + remaining);
                if self.closed(new) {
                    self.closed = self.remove_from_closed_list(new, self.closed);
                }
                if self.open(new) {
                    self.open = self.remove_from_open_list(new, self.open);
                }
                self.open = self.put_on_sorted_open_list(new, self.open);
            }
        }
        self.release_info(goal);
        self.clean_open_and_closed_lists();
        None
    }
}

impl Pathfinder {
    /// findClosestPath for ground movers (moveAllies=false); `blocked` (a stuck
    /// mover) also treats moving units around the start and along the path as obstacles.
    pub fn find_closest_path(
        &mut self,
        mover: &Mover,
        units: &dyn Units,
        from: [f32; 3],
        raw_to: &mut [f32; 3],
        blocked: bool,
        multiplier: f32,
    ) -> Option<Path> {
        if mover.surfaces == 0 {
            return None;
        }
        self.tunneling = false;
        let (radius, center) = Self::radius_and_center(mover);
        let mut to = *raw_to;
        if !center {
            to[0] += CELL_SIZE / 2.0;
            to[1] += CELL_SIZE / 2.0;
        }
        let mut clip_from = from;
        self.clip(&mut clip_from, &mut to);
        // The goal on the destination's layer, the start on the mover's.
        let destination_layer = self.terrain.layer_for_destination(to);
        let goal = self.get_clipped_cell_on(destination_layer, to);
        if destination_layer == LAYER_WALL && self.cells[goal].zone == 0 {
            return None;
        }
        // A goal on the ignored obstacle (the structure being entered) is accepted
        // even when occupied.
        let ignore = self.ignore_obstacle;
        let goal_on_obstacle = ignore != 0
            && units.exists(ignore)
            && self.has_info(goal)
            && self.info(goal).obstacle == ignore;
        let (start, _) = self.world_to_cell(from);
        let mut parent = self.get_clipped_cell_on(mover.layer, clip_from);
        let ctx = Ctx {
            mover,
            units,
            position: from,
        };
        if !self.valid_movement_cell(mover.crusher, mover.surfaces, Some(parent)) {
            self.tunneling = true;
        }
        let (ok, info) = self.check_for_movement(&ctx, start, radius, center, blocked, mover.layer);
        if !ok || info.enemy_fixed {
            self.tunneling = true;
        }
        let mut got_hier = false;
        if self.tunneling {
            self.zones.set_all_passable(true);
        } else {
            self.zones.set_all_passable(false);
            if self
                .find_hierarchical_path(mover.human, mover.surfaces, from, *raw_to, false, true)
                .is_some()
            {
                got_hier = true;
            } else {
                self.zones.set_all_passable(true);
            }
        }
        let started_stuck = self.tunneling;
        let (pos, _) = self.world_to_cell(to);
        if !self.allocate_info(goal, pos) {
            return None;
        }
        let (pos, _) = self.world_to_cell(clip_from);
        if parent != goal && !self.allocate_info(parent, pos) {
            return None;
        }
        self.start_pathfind(parent, goal);
        let mut closest = None;
        let mut closest_sqr = f32::MAX;
        let mut screen_sqr = f32::MAX;
        self.open = parent as u32;
        self.closed = NONE;
        let mut count = 0;
        let mut found_goal = false;
        while self.open != NONE {
            parent = self.open as usize;
            self.open = self.remove_from_open_list(parent, self.open);
            let coord = [self.x_index(parent), self.y_index(parent)];
            let layer = self.cells[parent].layer;
            if parent == goal {
                if !goal_on_obstacle
                    && closest.is_some()
                    && !mover.can_path_through_units
                    && !self.check_destination(&ctx, coord, layer, radius, center)
                {
                    found_goal = true;
                    continue;
                }
                self.tunneling = false;
                let path = self.build_actual_path(&ctx, from, goal, center, blocked);
                self.release_info(parent);
                self.release_info(goal);
                self.clean_open_and_closed_lists();
                return Some(path);
            }
            self.closed = self.put_on_closed_list(parent, self.closed);
            let dx = (self.x_index(goal) - coord[0]).abs() as f32;
            let dy = (self.y_index(goal) - coord[1]).abs() as f32;
            if !self.tunneling
                && self.check_destination(&ctx, coord, layer, radius, center)
                && (!started_stuck
                    || self.valid_movement_cell(mover.crusher, mover.surfaces, Some(parent)))
            {
                let mut d = dx * dx + dy * dy;
                if d < screen_sqr {
                    screen_sqr = d;
                }
                let cost = self.cost_so_far_value(parent) as f32;
                d += (cost * (cost * (0.1_f32 * 0.1_f32))) * multiplier;
                if d < closest_sqr {
                    closest = Some(parent);
                    closest_sqr = d;
                }
            }
            let d = dx * dx + dy * dy;
            if d > screen_sqr * 4.0
                && (!got_hier || count > 2000 || screen_sqr < 10.0 * 10.0 * CELL_SIZE)
            {
                continue;
            }
            if !found_goal {
                self.check_change_layers(parent);
                count += self.examine_neighboring_cells(
                    &ctx,
                    parent,
                    Some(goal),
                    center,
                    radius,
                    start,
                    0,
                );
            }
        }
        self.tunneling = false;
        let path = closest.map(|c| {
            raw_to[0] = self.x_index(c) as f32 * CELL_SIZE + CELL_SIZE / 2.0;
            raw_to[1] = self.y_index(c) as f32 * CELL_SIZE + CELL_SIZE / 2.0;
            self.build_actual_path(&ctx, from, c, center, blocked)
        });
        self.release_info(goal);
        self.clean_open_and_closed_lists();
        path
    }
}
