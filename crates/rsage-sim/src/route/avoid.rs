//! AIPathfind.cpp moveAllies and getMoveAwayFromPath: a mover's allies step off its
//! path. Ground layer.
use super::*;

impl Pathfinder {
    /// moveAllies: the allies standing on the cells of `path` (last node back to, but
    /// not including, the first) that should aiMoveAwayFromUnit, in visit order.
    /// Dozers and harvesters always clear their path; others only when it is blocked by
    /// an ally. Infantry passes through infantry and only pushes vehicles off a blocked
    /// path.
    pub fn move_allies(&self, mover: &Mover, units: &dyn Units, path: &Path) -> Vec<u32> {
        let mut allies = vec![];
        if !mover.dozer && !mover.harvester && !path.blocked_by_ally {
            return allies;
        }
        let (radius, center) = Self::radius_and_center(mover);
        let above = radius + center as i32;
        for node in path.nodes[1..].iter().rev() {
            let (cell, _) = self.world_to_cell(node.pos);
            for i in cell[0] - radius..cell[0] + above {
                for j in cell[1] - radius..cell[1] + above {
                    let Some(c) = self.get_cell(i, j) else {
                        continue;
                    };
                    let other = self.pos_unit(c);
                    if other == 0
                        || other == mover.id
                        || other == mover.ignored_obstacle
                        || !units.exists(other)
                        || !units.allies(mover.id, other)
                    {
                        continue;
                    }
                    if mover.infantry && units.infantry(other) {
                        continue;
                    }
                    if mover.infantry && !units.infantry(other) && !path.blocked_by_ally {
                        continue;
                    }
                    if units.can_move_aside(other) {
                        allies.push(other);
                    }
                }
            }
        }
        allies
    }
    /// moveAlliesAwayFromDestination: the allies whose cells lie on the line from the
    /// mover to `destination` (on the destination's layer when the mover is on the
    /// ground) and that are not moving, busy or using an ability, in line order.
    pub fn allies_on_line(
        &mut self,
        mover: &Mover,
        units: &dyn Units,
        from: [f32; 3],
        destination: [f32; 3],
    ) -> Vec<u32> {
        let layer = if mover.layer == LAYER_GROUND {
            self.layer_for_destination(destination)
        } else {
            mover.layer
        };
        let (s, _) = self.world_to_cell(from);
        let (e, _) = self.world_to_cell(destination);
        let mut allies = vec![];
        self.iterate_cells_along_line(s, e, layer, |pf, _, to, _, _| {
            let other = pf.pos_unit(to);
            if other != 0
                && other != mover.id
                && other != mover.ignored_obstacle
                && units.exists(other)
                && units.allies(mover.id, other)
                && units.idle_for_destination(other)
            {
                allies.push(other);
            }
            0
        });
        allies
    }
    /// getMoveAwayFromPath: A* from the mover to the nearest cell whose box (the
    /// mover's and the other unit's `other` radius and centering) touches no segment
    /// of `avoid` or `avoid2` and where the mover fits; at least one cell away.
    pub fn get_move_away_from_path(
        &mut self,
        mover: &Mover,
        units: &dyn Units,
        position: [f32; 3],
        other: (i32, bool),
        avoid: &Path,
        avoid2: Option<&Path>,
    ) -> Option<Path> {
        let ctx = Ctx {
            mover,
            units,
            position,
        };
        let (other_radius, other_center) = other;
        self.zones.set_all_passable(true);
        let (radius, center) = Self::radius_and_center(mover);
        let mut start_pos = position;
        if !center {
            // The original adds the half cell to x twice.
            start_pos[0] += CELL_SIZE * 0.5;
            start_pos[0] += CELL_SIZE * 0.5;
        }
        let (start_ndx, _) = self.world_to_cell(start_pos);
        let mut parent = self.get_clipped_cell_on(mover.layer, position);
        self.tunneling = !self.valid_movement_cell(mover.crusher, mover.surfaces, Some(parent));
        let (ok, info) =
            self.check_for_movement(&ctx, start_ndx, radius, center, false, mover.layer);
        if !ok || info.enemy_fixed {
            self.tunneling = true;
        }
        if !self.allocate_info(parent, start_ndx) {
            return None;
        }
        self.start_pathfind_to(parent, None);
        self.open = parent as u32;
        self.closed = NONE;
        let mut half = radius as f32 * CELL_SIZE - CELL_SIZE / 4.0;
        if center {
            half += CELL_SIZE / 2.0;
        }
        half += other_radius as f32 * CELL_SIZE;
        if other_center {
            half += CELL_SIZE / 2.0;
        }
        let touches = |path: &Path, lo: [f32; 2], hi: [f32; 2]| {
            let mut node = Some(0);
            while let Some(n) = node {
                let Some(next) = path.nodes[n].next_optimized else {
                    break;
                };
                let (a, b) = (path.nodes[n].pos, path.nodes[next].pos);
                if line_in_region([a[0], a[1]], [b[0], b[1]], lo, hi) {
                    return true;
                }
                node = Some(next);
            }
            false
        };
        while self.open != NONE {
            parent = self.open as usize;
            self.open = self.remove_from_open_list(parent, self.open);
            let (px, py) = (self.x_index(parent), self.y_index(parent));
            let layer = self.cells[parent].layer;
            let c = self.adjust_coord_to_cell(px, py, center, layer);
            let (lo, hi) = ([c[0] - half, c[1] - half], [c[0] + half, c[1] + half]);
            let overlap = touches(avoid, lo, hi)
                || avoid2.is_some_and(|p| touches(p, lo, hi))
                || [px, py] == start_ndx; // always move at least one cell
            if !overlap && self.check_destination(&ctx, [px, py], layer, radius, center) {
                self.tunneling = false;
                let path = self.build_actual_path(&ctx, position, parent, center, false);
                self.release_info(parent);
                self.clean_open_and_closed_lists();
                return Some(path);
            }
            self.closed = self.put_on_closed_list(parent, self.closed);
            self.check_change_layers(parent);
            self.examine_neighboring_cells(&ctx, parent, None, center, radius, start_ndx, 0);
        }
        self.tunneling = false;
        self.clean_open_and_closed_lists();
        None
    }
}

/// TerrainLogic.cpp LineInRegion: whether the segment, clipped Cohen-Sutherland style,
/// lies in the region (y grows from `lo`, the original's top).
fn line_in_region(p1: [f32; 2], p2: [f32; 2], lo: [f32; 2], hi: [f32; 2]) -> bool {
    const LEFT: u8 = 1;
    const RIGHT: u8 = 2;
    const BOTTOM: u8 = 4;
    const TOP: u8 = 8;
    let code = |x: f32, y: f32| {
        let mut c = if x < lo[0] {
            LEFT
        } else if x > hi[0] {
            RIGHT
        } else {
            0
        };
        if y < lo[1] {
            c |= TOP;
        } else if y > hi[1] {
            c |= BOTTOM;
        }
        c
    };
    let ([mut x1, mut y1], [mut x2, mut y2]) = (p1, p2);
    let (c1, c2) = (code(x1, y1), code(x2, y2));
    if c1 | c2 == 0 {
        return true;
    }
    if c1 & c2 != 0 {
        return false;
    }
    if c1 != 0 {
        let edge = if c1 & TOP != 0 {
            Some(lo[1])
        } else if c1 & BOTTOM != 0 {
            Some(hi[1])
        } else {
            None
        };
        if let Some(edge) = edge {
            let diff = y2 - y1;
            if diff == 0.0 {
                return false;
            }
            x1 += (x2 - x1) * (edge - y1) / diff;
            y1 = edge;
        }
        let edge = if x1 > hi[0] {
            Some(hi[0])
        } else if x1 < lo[0] {
            Some(lo[0])
        } else {
            None
        };
        if let Some(edge) = edge {
            let diff = x2 - x1;
            if diff == 0.0 {
                return false;
            }
            y1 += (y2 - y1) * (edge - x1) / diff;
            x1 = edge;
        }
    }
    if c2 != 0 {
        let edge = if c2 & TOP != 0 {
            Some(lo[1])
        } else if c2 & BOTTOM != 0 {
            Some(hi[1])
        } else {
            None
        };
        if let Some(edge) = edge {
            let diff = y2 - y1;
            if diff == 0.0 {
                return false;
            }
            x2 += (x2 - x1) * (edge - y2) / diff;
            y2 = edge;
        }
        let edge = if x2 > hi[0] {
            Some(hi[0])
        } else if x2 < lo[0] {
            Some(lo[0])
        } else {
            None
        };
        if let Some(edge) = edge {
            let diff = x2 - x1;
            if diff == 0.0 {
                return false;
            }
            y2 += (y2 - y1) * (edge - x2) / diff;
            x2 = edge;
        }
    }
    (lo[0]..=hi[0]).contains(&x1)
        && (lo[1]..=hi[1]).contains(&y1)
        && (lo[0]..=hi[0]).contains(&x2)
        && (lo[1]..=hi[1]).contains(&y2)
}
