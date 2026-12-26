//! Original ground Pathfinder search: zone equivalencies, the hierarchical block
//! pass, A* `findPath`, `buildActualPath` and `Path::optimize`.
//!
//! Unit goal/position occupancy, destination adjustment, `checkPathCost` and
//! `computePointOnPath` support ordinary ground moves.
//!
//! PathfindLayer bridge layers sit over the ground grid: entry cells connect them to
//! the ground, ground moves change layers through `checkChangeLayers`, and paths,
//! goals and positions carry their layer; a destroyed bridge's layer turns impassable
//! (`change_bridge_state`) and walls have their own layer.
mod avoid;
mod group;
use crate::pathfinding::*;
use crate::terrain::Terrain;
use std::sync::Arc;

const NONE: u32 = u32::MAX;
const CELL_INFOS_TO_ALLOCATE: usize = 30000;
const COST_ORTHOGONAL: i32 = 10;
const COST_DIAGONAL: i32 = 14;
const ZONE_BLOCK_SIZE: i32 = 10;
const MAX_ZONES: usize = 24000;
const LAYER_COUNT: usize = 16; // LAYER_INVALID..=LAYER_LAST
pub const LAYER_INVALID: u8 = 0;
pub const LAYER_GROUND: u8 = 1;
pub const LAYER_WALL: u8 = 15;
const NO_UNITS: u8 = 0;
const UNIT_GOAL: u8 = 1;
const UNIT_PRESENT_MOVING: u8 = 2;
const UNIT_PRESENT_FIXED: u8 = 3;
const UNIT_GOAL_OTHER_MOVING: u8 = 5;

/// REAL_TO_INT_FLOOR, as approximated by the shared terrain oracle (floorf).
/// REAL_TO_INT_FLOOR.
fn floor_int(x: f32) -> i32 {
    rgenerals_compat::numeric::real_to_int_floor(x)
}

#[derive(Debug, Clone, Copy, serde::Serialize, serde::Deserialize)]
struct Info {
    next_open: u32,
    prev_open: u32,
    path_parent: u32, // also the free-list link, as in the original pool
    cell: u32,
    total_cost: u16,
    cost_so_far: u16,
    pos: [i32; 2],
    goal_unit: u32,
    pos_unit: u32,
    obstacle: u32,
    obstacle_fence: bool,
    obstacle_transparent: bool,
    blocked_by_ally: bool,
    open: bool,
    closed: bool,
}
const EMPTY_INFO: Info = Info {
    next_open: NONE,
    prev_open: NONE,
    path_parent: NONE,
    cell: NONE,
    total_cost: 0,
    cost_so_far: 0,
    pos: [0; 2],
    goal_unit: 0,
    pos_unit: 0,
    obstacle: 0,
    obstacle_fence: false,
    obstacle_transparent: false,
    blocked_by_ally: false,
    open: false,
    closed: false,
};

#[derive(Debug, Clone, Copy, serde::Serialize, serde::Deserialize)]
struct Cell {
    info: u32,
    zone: u16, // 14-bit field
    pinched: bool,
    kind: u8,
    flags: u8, // CellFlags: goal/position occupancy
    /// m_layer: LAYER_GROUND or the bridge layer owning the cell.
    layer: u8,
    /// m_connectsToLayer: LAYER_INVALID, or the layer an entry cell links to.
    connect: u8,
}
impl Cell {
    fn set_zone(&mut self, zone: i32) {
        self.zone = (zone as u16) & 0x3fff;
    }
}

#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
struct ZoneBlock {
    first_zone: u16,
    num_zones: u16,
    zones_allocated: u16,
    ground_cliff: Vec<u16>,
    ground_water: Vec<u16>,
    ground_rubble: Vec<u16>,
    crusher: Vec<u16>,
    interacts_with_bridge: bool,
    marked_passable: bool,
}

/// PathfindLayer for one bridge: its cells sit in `Pathfinder::cells` from `base`,
/// x-major over `size`, with the whole layer in one zone.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
struct Layer {
    layer: u8,
    origin: [i32; 2],
    size: [i32; 2],
    base: usize,
    zone: u16,
    /// m_startCell / m_endCell: 0.7 cells past each end.
    start: [i32; 2],
    end: [i32; 2],
    /// m_destroyed: the bridge is rubble.
    #[serde(default)]
    destroyed: bool,
}

fn water_ground(target: u8, source: u8) -> bool {
    (target == CELL_CLEAR && source & CELL_WATER != 0)
        || (source == CELL_CLEAR && target & CELL_WATER != 0)
}
fn ground_rubble(target: u8, source: u8) -> bool {
    (target == CELL_CLEAR && source == CELL_RUBBLE)
        || (source == CELL_CLEAR && target == CELL_RUBBLE)
}
fn same_terrain(target: u8, source: u8) -> bool {
    let t = if target == CELL_OBSTACLE {
        CELL_CLEAR
    } else {
        target
    };
    let s = if source == CELL_OBSTACLE {
        CELL_CLEAR
    } else {
        source
    };
    t == s
}
/// crusherGround: a fence obstacle next to clear ground joins the crusher zones.
fn crusher_ground(target: (u8, bool), source: (u8, bool)) -> bool {
    (target.0 == CELL_OBSTACLE && target.1 && source.0 == CELL_CLEAR)
        || (source.0 == CELL_OBSTACLE && source.1 && target.0 == CELL_CLEAR)
}
fn ground_cliff(target: u8, source: u8) -> bool {
    (target == CELL_CLIFF && source == CELL_CLEAR) || (target == CELL_CLEAR && source == CELL_CLIFF)
}
fn resolve_block_zones(src: i32, target: i32, equiv: &mut [u16], size: usize) {
    if target < src {
        for z in &mut equiv[..size] {
            if *z as i32 == src {
                *z = target as u16;
            }
        }
    } else {
        for z in &mut equiv[..size] {
            if *z as i32 == target {
                *z = src as u16;
            }
        }
    }
}
fn resolve_zones(src: i32, target: i32, equiv: &mut [u16], size: usize) {
    let src = equiv[src as usize] as i32;
    let target = equiv[target as usize] as i32;
    let fin = if target < src {
        equiv[target as usize]
    } else {
        equiv[src as usize]
    };
    for z in &mut equiv[..size] {
        if *z as i32 == target || *z as i32 == src {
            *z = fin;
        }
    }
}
fn flatten_zones(zones: &mut [u16], hier: &[u16], size: usize) {
    for i in 0..size {
        let z1 = zones[i] as usize;
        let z2 = hier[z1] as usize;
        let z1 = zones[z2] as usize;
        zones[i] = hier[z1];
    }
    for i in 0..size {
        let (z1, z2) = (zones[i] as i32, hier[i] as i32);
        if z1 != z2 {
            resolve_zones(z1, z2, zones, size);
        }
    }
}
fn apply_zone(cells: &mut [Cell], target: usize, source: usize, equiv: &mut [u16], size: usize) {
    let src = equiv[cells[source].zone as usize] as i32;
    let tgt = equiv[cells[target].zone as usize] as i32;
    if tgt == 0 {
        cells[target].set_zone(src);
        return;
    }
    if tgt != src {
        resolve_zones(src, tgt, equiv, size);
    }
}

impl ZoneBlock {
    fn allocate_zones(&mut self) {
        if self.zones_allocated > self.num_zones && !self.ground_cliff.is_empty() {
            return;
        }
        self.ground_cliff.clear();
        self.ground_water.clear();
        self.ground_rubble.clear();
        self.crusher.clear();
        if self.num_zones == 1 {
            return;
        }
        if self.zones_allocated == 0 {
            self.zones_allocated = 4;
        }
        while self.zones_allocated <= self.num_zones {
            self.zones_allocated = self.zones_allocated.wrapping_mul(2);
        }
        let n = self.zones_allocated as usize;
        self.ground_cliff = vec![0; n];
        self.ground_water = vec![0; n];
        self.ground_rubble = vec![0; n];
        self.crusher = vec![0; n];
    }
    fn calculate(
        &mut self,
        cells: &[Cell],
        fence: &[bool],
        height: usize,
        lo: [i32; 2],
        hi: [i32; 2],
    ) {
        let at = |x: i32, y: i32| &cells[x as usize * height + y as usize];
        let fenced = |x: i32, y: i32| fence.get(x as usize * height + y as usize) == Some(&true);
        let mut min_zone = at(lo[0], lo[1]).zone as u32;
        let mut max_zone = min_zone;
        for j in lo[1]..=hi[1] {
            for i in lo[0]..=hi[0] {
                let z = at(i, j).zone as u32;
                min_zone = min_zone.min(z);
                max_zone = max_zone.max(z);
            }
        }
        self.first_zone = min_zone as u16;
        self.num_zones = (1 + max_zone - min_zone) as u16;
        self.allocate_zones();
        if self.num_zones == 1 {
            return;
        }
        for i in 0..self.zones_allocated as usize {
            let z = (i as u16).wrapping_add(self.first_zone);
            self.ground_cliff[i] = z;
            self.ground_water[i] = z;
            self.ground_rubble[i] = z;
            self.crusher[i] = z;
        }
        let first = self.first_zone as i32;
        let n = self.num_zones as usize;
        for j in lo[1]..=hi[1] {
            for i in lo[0]..=hi[0] {
                for (ni, nj, ok) in [(i - 1, j, i > lo[0]), (i, j - 1, j > lo[1])] {
                    if !ok || at(i, j).zone == at(ni, nj).zone {
                        continue;
                    }
                    let (t, s) = (at(i, j), at(ni, nj));
                    let apply = |equiv: &mut Vec<u16>| {
                        let src = equiv[(s.zone as i32 - first) as usize] as i32;
                        let tgt = equiv[(t.zone as i32 - first) as usize] as i32;
                        if tgt != src {
                            resolve_block_zones(src, tgt, equiv, n);
                        }
                    };
                    if water_ground(t.kind, s.kind) {
                        apply(&mut self.ground_water);
                    }
                    if ground_rubble(t.kind, s.kind) {
                        apply(&mut self.ground_rubble);
                    }
                    if ground_cliff(t.kind, s.kind) {
                        apply(&mut self.ground_cliff);
                    }
                    if crusher_ground((t.kind, fenced(i, j)), (s.kind, fenced(ni, nj))) {
                        apply(&mut self.crusher);
                    }
                }
            }
        }
    }
    fn effective_zone(&self, surfaces: u32, crusher: bool, zone: u16) -> u16 {
        if zone == 0 {
            return zone;
        }
        if surfaces & LOCOMOTORSURFACE_AIR != 0 {
            return 1;
        }
        let has = |s| surfaces & s != 0;
        if has(LOCOMOTORSURFACE_GROUND)
            && has(LOCOMOTORSURFACE_WATER)
            && has(LOCOMOTORSURFACE_CLIFF)
        {
            return 1;
        }
        if self.num_zones < 2 {
            return self.first_zone;
        }
        if zone < self.first_zone || zone as u32 >= self.first_zone as u32 + self.num_zones as u32 {
            return self.first_zone;
        }
        let mut zone = zone.wrapping_sub(self.first_zone);
        if crusher {
            zone = self.crusher[zone as usize].wrapping_sub(self.first_zone);
        }
        if has(LOCOMOTORSURFACE_GROUND) && has(LOCOMOTORSURFACE_CLIFF) {
            return self.ground_cliff[zone as usize];
        }
        if has(LOCOMOTORSURFACE_GROUND) && has(LOCOMOTORSURFACE_WATER) {
            return self.ground_water[zone as usize];
        }
        if has(LOCOMOTORSURFACE_GROUND) && has(LOCOMOTORSURFACE_RUBBLE) {
            return self.ground_rubble[zone as usize];
        }
        zone.wrapping_add(self.first_zone)
    }
}

#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
struct ZoneManager {
    blocks: Vec<ZoneBlock>, // x-major, as m_zoneBlocks[x][y]
    extent: [i32; 2],
    max_zone: u16,
    zones_allocated: u16,
    ground_cliff: Vec<u16>,
    ground_water: Vec<u16>,
    ground_rubble: Vec<u16>,
    terrain: Vec<u16>,
    crusher: Vec<u16>,
    hierarchical: Vec<u16>,
    /// m_nextFrameToCalculateZones.
    next_calculate: u32,
}
impl ZoneManager {
    fn block(&self, cell_x: i32, cell_y: i32) -> Option<usize> {
        let (bx, by) = (cell_x / ZONE_BLOCK_SIZE, cell_y / ZONE_BLOCK_SIZE);
        if bx < 0 || bx >= self.extent[0] || by < 0 || by >= self.extent[1] {
            return None;
        }
        Some((bx * self.extent[1] + by) as usize)
    }
    fn allocate_zones(&mut self) {
        if self.zones_allocated > self.max_zone && !self.ground_cliff.is_empty() {
            return;
        }
        self.zones_allocated = 0; // freeZones
        if self.zones_allocated == 0 {
            self.zones_allocated = 256;
        }
        while self.zones_allocated <= self.max_zone {
            self.zones_allocated = self.zones_allocated.wrapping_mul(2);
        }
        let n = self.zones_allocated as usize;
        for v in [
            &mut self.ground_cliff,
            &mut self.ground_water,
            &mut self.ground_rubble,
            &mut self.terrain,
            &mut self.crusher,
            &mut self.hierarchical,
        ] {
            *v = vec![0; n];
        }
    }
    /// `fence` marks the fence obstacle cells (PathfindCell::isObstacleFence).
    fn calculate(
        &mut self,
        cells: &mut [Cell],
        fence: &[bool],
        height: usize,
        hi: [i32; 2],
        layers: &mut [Layer],
    ) -> Result<(), String> {
        let idx = |x: i32, y: i32| x as usize * height + y as usize;
        let ground = (hi[0] + 1) as usize * height;
        self.max_zone = 1;
        let mut equiv: Vec<u16> = (0..MAX_ZONES as u32).map(|i| i as u16).collect();
        let count = [
            (hi[0] + 1 + ZONE_BLOCK_SIZE - 1) / ZONE_BLOCK_SIZE,
            (hi[1] + 1 + ZONE_BLOCK_SIZE - 1) / ZONE_BLOCK_SIZE,
        ];
        let bounds = |bx: i32, by: i32| {
            let lo = [bx * ZONE_BLOCK_SIZE, by * ZONE_BLOCK_SIZE];
            (
                [lo[0], lo[1]],
                [
                    (lo[0] + ZONE_BLOCK_SIZE - 1).min(hi[0]),
                    (lo[1] + ZONE_BLOCK_SIZE - 1).min(hi[1]),
                ],
            )
        };
        for bx in 0..count[0] {
            for by in 0..count[1] {
                let (lo, bhi) = bounds(bx, by);
                self.blocks[(bx * self.extent[1] + by) as usize].interacts_with_bridge = false;
                for j in lo[1]..=bhi[1] {
                    for i in lo[0]..=bhi[0] {
                        cells[idx(i, j)].set_zone(0);
                        let size = self.max_zone as usize;
                        if i > lo[0] && cells[idx(i, j)].kind == cells[idx(i - 1, j)].kind {
                            apply_zone(cells, idx(i, j), idx(i - 1, j), &mut equiv, size);
                        }
                        if j > lo[1] && cells[idx(i, j)].kind == cells[idx(i, j - 1)].kind {
                            apply_zone(cells, idx(i, j), idx(i, j - 1), &mut equiv, size);
                        }
                        if cells[idx(i, j)].zone == 0 {
                            cells[idx(i, j)].set_zone(self.max_zone as i32);
                            self.max_zone = self.max_zone.wrapping_add(1);
                            if self.max_zone as usize >= MAX_ZONES {
                                return Err("pathfind zone table overflow".into());
                            }
                        }
                        if cells[idx(i, j)].connect > LAYER_GROUND {
                            self.blocks[(bx * self.extent[1] + by) as usize]
                                .interacts_with_bridge = true;
                        }
                    }
                }
            }
        }
        let total = self.max_zone as usize;
        self.max_zone = 1;
        let mut collapsed = vec![0i32; total];
        for i in 1..total {
            let zone = equiv[i] as usize;
            if zone == i {
                collapsed[i] = self.max_zone as i32;
                self.max_zone += 1;
            } else {
                collapsed[i] = collapsed[zone];
            }
        }
        for c in cells[..ground].iter_mut() {
            let z = collapsed[c.zone as usize];
            c.set_zone(z);
        }
        // Every layer takes a fresh zone and applies it to its cells; a live bridge
        // marks the blocks of its start and end cells. The original looks the old
        // layer zone up in this pass's collapse table, which only aliases it with an
        // unrelated ground zone after a recalculation.
        for l in 0..LAYER_COUNT {
            let zone = self.max_zone;
            self.max_zone += 1;
            let Some(layer) = layers.iter_mut().find(|x| x.layer as usize == l) else {
                continue;
            };
            layer.zone = zone;
            let n = (layer.size[0] * layer.size[1]) as usize;
            for c in &mut cells[layer.base..layer.base + n] {
                c.set_zone(zone as i32);
            }
            if layer.destroyed {
                continue;
            }
            for at in [layer.start, layer.end] {
                if let Some(b) = self.block(at[0], at[1]) {
                    self.blocks[b].interacts_with_bridge = true;
                }
            }
        }
        self.allocate_zones();
        for bx in 0..count[0] {
            for by in 0..count[1] {
                let (lo, bhi) = bounds(bx, by);
                self.blocks[(bx * self.extent[1] + by) as usize]
                    .calculate(&*cells, fence, height, lo, bhi);
            }
        }
        for i in 0..self.zones_allocated as usize {
            let z = i as u16;
            self.ground_cliff[i] = z;
            self.ground_water[i] = z;
            self.ground_rubble[i] = z;
            self.terrain[i] = z;
            self.crusher[i] = z;
            self.hierarchical[i] = z;
        }
        let max = self.max_zone as usize;
        for j in 0..=hi[1] {
            for i in 0..=hi[0] {
                let this = idx(i, j);
                let connect = cells[this].connect;
                if connect > LAYER_GROUND
                    && cells[this].kind == CELL_CLEAR
                    && let Some(layer) = layers.iter().find(|l| l.layer == connect)
                {
                    let zone = cells[this].zone as i32;
                    resolve_zones(zone, layer.zone as i32, &mut self.hierarchical, max);
                }
                // Left neighbor, then top. Only the left case guards the
                // water/rubble/cliff ladder behind the terrain/crusher tests.
                let neighbors = [
                    (i > 0, (i > 0).then(|| idx(i - 1, j)), true),
                    (j > 0, (j > 0).then(|| idx(i, j - 1)), false),
                ];
                for (ok, other, guarded) in neighbors {
                    let Some(other) = other.filter(|_| ok) else {
                        continue;
                    };
                    if cells[this].zone == cells[other].zone {
                        continue;
                    }
                    let (t, s) = (cells[this].kind, cells[other].kind);
                    if t == s {
                        apply_zone(cells, this, other, &mut self.hierarchical, max);
                        continue;
                    }
                    let mut not_terrain_or_crusher = true;
                    if same_terrain(t, s) {
                        apply_zone(cells, this, other, &mut self.terrain, max);
                        not_terrain_or_crusher = false;
                    }
                    let fenced = |c: usize| fence.get(c) == Some(&true);
                    if crusher_ground((t, fenced(this)), (s, fenced(other))) {
                        apply_zone(cells, this, other, &mut self.crusher, max);
                        not_terrain_or_crusher = false;
                    }
                    if not_terrain_or_crusher || !guarded {
                        if water_ground(t, s) {
                            apply_zone(cells, this, other, &mut self.ground_water, max);
                        } else if ground_rubble(t, s) {
                            apply_zone(cells, this, other, &mut self.ground_rubble, max);
                        } else if ground_cliff(t, s) {
                            apply_zone(cells, this, other, &mut self.ground_cliff, max);
                        }
                    }
                }
            }
        }
        for i in 1..max {
            let zone = self.hierarchical[i] as usize;
            self.hierarchical[i] = self.hierarchical[zone];
        }
        let hier = self.hierarchical.clone();
        flatten_zones(&mut self.ground_cliff, &hier, max);
        flatten_zones(&mut self.ground_water, &hier, max);
        flatten_zones(&mut self.ground_rubble, &hier, max);
        flatten_zones(&mut self.terrain, &hier, max);
        flatten_zones(&mut self.crusher, &hier, max);
        self.next_calculate = 0xffffffff;
        Ok(())
    }
    /// markZonesDirty (ZONE_UPDATE_FREQUENCY = 300).
    fn mark_dirty(&mut self, frame: u32) {
        if frame < 2 {
            self.next_calculate = 2;
            return;
        }
        self.next_calculate = self.next_calculate.min(frame.wrapping_add(300));
    }
    /// updateZonesForModify: refill uninitialized zones around a footprint change.
    fn update_for_modify(
        &mut self,
        cells: &mut [Cell],
        height: usize,
        footprint: [[i32; 2]; 2],
        hi: [i32; 2],
    ) {
        let idx = |x: i32, y: i32| x as usize * height + y as usize;
        let mut bounds = footprint;
        bounds[1][0] = (bounds[1][0] + 1).min(hi[0]);
        bounds[1][1] = (bounds[1][1] + 1).min(hi[1]);
        for bx in 0..self.extent[0] {
            for by in 0..self.extent[1] {
                let mut lo = [bx * ZONE_BLOCK_SIZE, by * ZONE_BLOCK_SIZE];
                let mut bhi = [lo[0] + ZONE_BLOCK_SIZE - 1, lo[1] + ZONE_BLOCK_SIZE - 1];
                for k in 0..2 {
                    bhi[k] = bhi[k].min(bounds[1][k]);
                    lo[k] = lo[k].max(bounds[0][k]);
                }
                if lo[0] > bhi[0] || lo[1] > bhi[1] {
                    continue;
                }
                self.blocks[(bx * self.extent[1] + by) as usize].interacts_with_bridge = false;
                let fill = |cells: &mut [Cell], i: i32, j: i32, from: usize| {
                    let z = cells[from].zone;
                    cells[idx(i, j)].zone = z;
                    cells[idx(i, j)].zone != 0
                };
                let same = |cells: &[Cell], a: usize, b: usize| cells[a].kind == cells[b].kind;
                for j in lo[1]..=bhi[1] {
                    for i in lo[0]..=bhi[0] {
                        let c = idx(i, j);
                        if cells[c].zone != 0 {
                            continue;
                        }
                        if i > lo[0]
                            && same(cells, c, idx(i - 1, j))
                            && fill(cells, i, j, idx(i - 1, j))
                        {
                            continue;
                        }
                        if j > lo[1] {
                            if same(cells, c, idx(i, j - 1)) && fill(cells, i, j, idx(i, j - 1)) {
                                continue;
                            }
                            if i < bhi[0]
                                && same(cells, c, idx(i + 1, j - 1))
                                && same(cells, c, idx(i + 1, j))
                                && fill(cells, i, j, idx(i + 1, j - 1))
                            {
                                continue;
                            }
                        }
                    }
                }
                for j in (lo[1]..=bhi[1]).rev() {
                    for i in (lo[0]..=bhi[0]).rev() {
                        let c = idx(i, j);
                        if cells[c].zone != 0 {
                            continue;
                        }
                        if i < bhi[0]
                            && same(cells, c, idx(i + 1, j))
                            && fill(cells, i, j, idx(i + 1, j))
                        {
                            continue;
                        }
                        if j < bhi[1] {
                            if same(cells, c, idx(i, j + 1)) && fill(cells, i, j, idx(i, j + 1)) {
                                continue;
                            }
                            if i < bhi[0]
                                && same(cells, c, idx(i + 1, j + 1))
                                && same(cells, c, idx(i + 1, j))
                                && fill(cells, i, j, idx(i + 1, j + 1))
                            {
                                continue;
                            }
                        }
                    }
                }
            }
        }
    }
    fn set_passable(&mut self, x: i32, y: i32, passable: bool) {
        if let Some(b) = self.block(x, y) {
            self.blocks[b].marked_passable = passable;
        }
    }
    fn is_passable(&self, x: i32, y: i32) -> bool {
        self.block(x, y)
            .is_some_and(|b| self.blocks[b].marked_passable)
    }
    fn set_all_passable(&mut self, passable: bool) {
        for b in &mut self.blocks {
            b.marked_passable = passable;
        }
    }
    fn interacts_with_bridge(&self, x: i32, y: i32) -> bool {
        self.block(x, y)
            .is_some_and(|b| self.blocks[b].interacts_with_bridge)
    }
    fn block_zone(&self, surfaces: u32, crusher: bool, x: i32, y: i32, zone: u16) -> u16 {
        let Some(b) = self.block(x, y) else { return 0 };
        let z = self.blocks[b].effective_zone(surfaces, crusher, zone);
        if z >= self.max_zone { 0 } else { z }
    }
    fn effective_terrain_zone(&self, zone: u16) -> u16 {
        self.hierarchical[self.terrain[zone as usize] as usize]
    }
    fn effective_zone(&self, surfaces: u32, crusher: bool, zone: u16) -> u16 {
        if zone > self.max_zone {
            return 0;
        }
        if surfaces & LOCOMOTORSURFACE_AIR != 0 {
            return 1;
        }
        let has = |s| surfaces & s != 0;
        if has(LOCOMOTORSURFACE_GROUND)
            && has(LOCOMOTORSURFACE_WATER)
            && has(LOCOMOTORSURFACE_CLIFF)
        {
            return 1;
        }
        let mut zone = zone;
        if crusher {
            zone = self.crusher[zone as usize];
        }
        if has(LOCOMOTORSURFACE_GROUND) && has(LOCOMOTORSURFACE_CLIFF) {
            return self.ground_cliff[zone as usize];
        }
        if has(LOCOMOTORSURFACE_GROUND) && has(LOCOMOTORSURFACE_WATER) {
            return self.ground_water[zone as usize];
        }
        if has(LOCOMOTORSURFACE_GROUND) && has(LOCOMOTORSURFACE_RUBBLE) {
            return self.ground_rubble[zone as usize];
        }
        self.hierarchical[zone as usize]
    }
}

/// The moving object's pathfinding inputs.
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Mover {
    pub id: u32,
    pub bounding_radius: f32,
    /// getCrusherLevel() > 0.
    pub crusher: bool,
    /// Controlling player is not PLAYER_COMPUTER.
    pub human: bool,
    pub infantry: bool,
    /// KINDOF_VEHICLE (findAttackPath's blocked-route backoff, ally-goal cost).
    pub vehicle: bool,
    /// KINDOF_DOZER (may path through non-enemy obstacles).
    pub dozer: bool,
    /// KINDOF_HARVESTER (moveAllies always clears its path, as for dozers).
    pub harvester: bool,
    /// KINDOF_NO_COLLIDE (tells no ally to move away).
    pub no_collide: bool,
    pub surfaces: u32,
    pub downhill_only: bool,
    /// AIUpdateInterface::getIgnoredObstacleID (0 = INVALID_ID).
    pub ignored_obstacle: u32,
    pub can_path_through_units: bool,
    /// The current locomotor flies (`!isDoingGroundMovement`): updateGoal/updatePos
    /// leave the ground occupancy maps alone.
    pub airborne: bool,
    /// KINDOF_AIRCRAFT (checkForAdjust assumes a path exists).
    pub aircraft: bool,
    /// isAircraftThatAdjustsDestination: current HOVER or WINGS locomotor.
    pub adjusts_aircraft_destination: bool,
    /// The current locomotor's appearance is WINGS (getAircraftPath clips the
    /// destination off tall buildings).
    #[serde(default)]
    pub wings: bool,
    /// AIUpdateInterface::getBuildingToNotPathAround (0 = INVALID_ID): a Chinook's
    /// combat-drop target.
    #[serde(default)]
    pub not_path_around: u32,
    /// Object::getLayer: LAYER_GROUND or the bridge layer it stands on.
    pub layer: u8,
    /// GeometryInfo::getMinorRadius (objectInteractsWithBridgeLayer/End).
    pub minor_radius: f32,
}

/// computeNormalRadialOffset: the point `radius` from `center` along the normal of
/// `from`→`to` on the center's side of it, at the center's height.
fn normal_radial_offset(from: [f32; 3], to: [f32; 3], center: [f32; 3], radius: f32) -> [f32; 3] {
    let (dx, dy) = (to[0] - from[0], to[1] - from[1]);
    let (ox, oy) = (center[0] - from[0], center[1] - from[1]);
    let cross = dx * oy - dy * ox;
    let mut normal = if cross > 0.0 { [dy, -dx] } else { [-dy, dx] };
    // Coord3D::normalize leaves a zero vector unchanged.
    let length = (normal[0] * normal[0] + normal[1] * normal[1]).sqrt();
    if length != 0.0 {
        normal = [normal[0] / length, normal[1] / length];
    }
    [
        center[0] + normal[0] * radius,
        center[1] + normal[1] * radius,
        center[2],
    ]
}

/// Object queries the original pathfinder makes through TheGameLogic.
pub trait Units {
    /// TheGameLogic->findObjectByID(id) is non-null.
    fn exists(&self, id: u32) -> bool;
    /// a->getRelationship(b) == ALLIES.
    fn allies(&self, a: u32, b: u32) -> bool;
    fn infantry(&self, id: u32) -> bool;
    fn has_ai(&self, id: u32) -> bool;
    /// a->canCrushOrSquish(b, TEST_CRUSH_OR_SQUISH).
    fn can_crush_or_squish(&self, a: u32, b: u32) -> bool;
    /// getAI()->isIdle().
    fn idle(&self, id: u32) -> bool;
    /// a->getRelationship(b) == ENEMIES.
    fn enemies(&self, a: u32, b: u32) -> bool {
        self.exists(b) && !self.allies(a, b)
    }
    /// moveAllies' test: an AI that is not moving, attacking, busy or using an ability.
    fn can_move_aside(&self, _id: u32) -> bool {
        false
    }
    /// moveAlliesDestinationCallback's test: an AI that is not moving, busy or using
    /// an ability.
    fn idle_for_destination(&self, _id: u32) -> bool {
        false
    }
    /// The object's position (doPathfind reads the repulsors' positions).
    fn position(&self, _id: u32) -> Option<[f32; 3]> {
        None
    }
    /// A KINDOF_AIRCRAFT_PATH_AROUND object's position and bounding circle radius.
    fn path_around(&self, _id: u32) -> Option<([f32; 3], f32)> {
        None
    }
    /// `getClosestObject(pos, radius, FROM_BOUNDINGSPHERE_2D)` over
    /// KINDOF_AIRCRAFT_PATH_AROUND objects.
    fn closest_path_around(&self, _position: [f32; 3], _radius: f32) -> Option<u32> {
        None
    }
}
/// No other objects exist.
pub struct NoUnits;
impl Units for NoUnits {
    fn exists(&self, _: u32) -> bool {
        false
    }
    fn allies(&self, _: u32, _: u32) -> bool {
        false
    }
    fn infantry(&self, _: u32) -> bool {
        false
    }
    fn has_ai(&self, _: u32) -> bool {
        false
    }
    fn can_crush_or_squish(&self, _: u32, _: u32) -> bool {
        false
    }
    fn idle(&self, _: u32) -> bool {
        false
    }
}

/// A victim object's geometry for attack range and line of sight.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Victim {
    pub id: u32,
    pub position: [f32; 3],
    pub bounding_radius: f32,
    /// GeometryInfo::getZDeltaToCenterPosition (0 for spheres, height/2 otherwise).
    pub center_offset: f32,
    /// The victim's slaver (0: none), whose obstacle never blocks the view of it.
    pub slaver: u32,
    /// Object::isSignificantlyAboveTerrain: the attack states never check the view
    /// of such a victim for obstacles.
    pub above_terrain: bool,
}
/// The current weapon and geometry inputs of findAttackPath/isAttackViewBlockedByObstacle.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AttackQuery {
    pub shooter: u32,
    /// WeaponTemplate::getAttackRange (neutral bonus, RATIONALIZE undersize).
    pub attack_range: f32,
    /// WeaponTemplate::getMinimumAttackRange.
    pub minimum_range: f32,
    pub shooter_radius: f32,
    /// GeometryInfo::getMaxHeightAbovePosition of the shooter.
    pub shooter_height: f32,
    /// AIData AttackUsesLineOfSight && KINDOF_ATTACK_NEEDS_LINE_OF_SIGHT.
    pub line_of_sight: bool,
    pub victim: Option<Victim>,
    /// computeAttackPath's localVictimPos (ground height at the victim).
    pub victim_pos: [f32; 3],
    /// The attacker's container (0: none), whose obstacle never blocks its view.
    pub container: u32,
    /// The attacker's slaver (0: none): a Stinger Site never blocks its soldiers.
    pub slaver: u32,
}
impl AttackQuery {
    /// The attack states' `!victim->isSignificantlyAboveTerrain()` gate before
    /// isAttackViewBlockedByObstacle (a position attack always checks).
    pub fn checks_view(&self) -> bool {
        self.victim.is_none_or(|v| !v.above_terrain)
    }
    /// WeaponTemplate::isContactWeapon (the attack range is already undersized).
    pub fn is_contact(&self) -> bool {
        self.attack_range < CELL_SIZE
    }
    /// Weapon::isGoalPosWithinAttackRange (2D boundary distance; no bridges).
    pub fn goal_within_range(&self, goal: [f32; 3]) -> bool {
        let range = self.attack_range - CELL_SIZE * 0.25;
        let range_sqr = range * range;
        let (target, radius) = match self.victim {
            Some(v) => (v.position, v.bounding_radius),
            None => (self.victim_pos, 0.0),
        };
        let (dist_sqr, _) =
            crate::geometry::boundary_distance(goal, target, self.shooter_radius, radius);
        let minimum = self.minimum_range + CELL_SIZE * 0.25;
        if dist_sqr < minimum * minimum {
            return false;
        }
        dist_sqr <= range_sqr
    }
    /// `Weapon::computeApproachTarget` without the minimum-range retreat (`None` when
    /// it would apply) or contact weapons: the point at 90% of the attack range from
    /// the victim along the 2D boundary vector toward `source`.
    pub fn approach_target(&self, source: [f32; 3]) -> Option<[f32; 3]> {
        let (target, vector) = match self.victim {
            // getVectorTo(target, source, FROM_BOUNDINGSPHERE_2D).
            Some(v) => (
                v.position,
                crate::geometry::boundary_distance(
                    v.position,
                    source,
                    v.bounding_radius,
                    self.shooter_radius,
                )
                .1,
            ),
            None => {
                let (_, v) = crate::geometry::boundary_distance(
                    source,
                    self.victim_pos,
                    self.shooter_radius,
                    0.0,
                );
                (self.victim_pos, [-v[0], -v[1], -v[2]])
            }
        };
        let dist = (vector[0] * vector[0] + vector[1] * vector[1] + vector[2] * vector[2]).sqrt();
        // getMinimumAttackRange (less the undersize, as the query holds it).
        if self.minimum_range > CELL_SIZE && dist < self.minimum_range {
            return None;
        }
        if dist < 0.001 {
            return Some(source);
        }
        let dir = vector.map(|v| v / dist);
        let range = self.attack_range * 0.9;
        Some([
            range * dir[0] + target[0],
            range * dir[1] + target[1],
            range * dir[2] + target[2],
        ])
    }
    /// `Weapon::computeApproachTarget`'s too-close branch for an airborne source: fly to
    /// the opposite side (no 180 degree turn), halfway between the ranges.
    pub fn retreat_target(&self, source: [f32; 3], orientation: f32) -> [f32; 3] {
        let target = self.victim.as_ref().map_or(self.victim_pos, |v| v.position);
        let mut dir = [
            source[0] - target[0],
            source[1] - target[1],
            source[2] - target[2],
        ];
        let length = (dir[0] * dir[0] + dir[1] * dir[1] + dir[2] * dir[2]).sqrt();
        if length > 0.0 {
            dir = dir.map(|v| v / length);
        }
        let angle = rgenerals_compat::numeric::atan2(-dir[1], -dir[0]);
        let mut relative = orientation - angle;
        if relative > 2.0 * std::f32::consts::PI {
            relative -= 2.0 * std::f32::consts::PI;
        }
        if relative < -2.0 * std::f32::consts::PI {
            relative += 2.0 * std::f32::consts::PI;
        }
        if relative.abs() < std::f32::consts::FRAC_PI_2 {
            dir = dir.map(|v| -v);
        }
        let mut range = (self.attack_range + self.minimum_range) / 2.0 + self.shooter_radius;
        if let Some(v) = &self.victim {
            range += v.bounding_radius;
        }
        [
            range * dir[0] + target[0],
            range * dir[1] + target[1],
            range * dir[2] + target[2],
        ]
    }
    /// Weapon::getAttackDistance with ATTACK_RANGE_IS_2D.
    pub fn attack_distance(&self) -> f32 {
        let mut range = self.attack_range;
        if let Some(v) = self.victim {
            range += self.shooter_radius;
            range += v.bounding_radius;
        }
        range
    }
}

struct Ctx<'a> {
    mover: &'a Mover,
    units: &'a dyn Units,
    /// obj->getPosition(), for destination adjustment.
    position: [f32; 3],
}

#[derive(Debug, Default)]
struct MovementInfo {
    ally_fixed_count: i32,
    ally_moving: bool,
    ally_goal: bool,
    enemy_fixed: bool,
}

/// The per-unit cells AIUpdateInterface and Object keep for the pathfinder.
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct UnitCells {
    pub goal: [i32; 2],
    pub current: [i32; 2],
    pub destination_layer: u8,
    /// The position and layer of the last updatePos (obj->getPosition/getLayer for
    /// updateGoal's and removePos's bridge-end tests).
    pub position: [f32; 3],
    pub layer: u8,
}
impl Default for UnitCells {
    fn default() -> Self {
        Self {
            goal: [-1; 2],
            current: [-1; 2],
            destination_layer: LAYER_GROUND,
            position: [0.0; 3],
            layer: LAYER_GROUND,
        }
    }
}

#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct PathNode {
    pub pos: [f32; 3],
    pub layer: u8,
    pub can_optimize: bool,
    pub next_optimized: Option<usize>,
    pub next_optimized_dist: f32,
    pub next_optimized_dir: [f32; 2],
}
/// ClosestPointOnPathInfo.
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct PointOnPath {
    pub dist_along_path: f32,
    pub pos_on_path: [f32; 3],
    pub layer: u8,
}
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Path {
    pub nodes: Vec<PathNode>,
    pub optimized: bool,
    pub blocked_by_ally: bool,
    cpop_valid: bool,
    cpop_countdown: i32,
    cpop_in: [f32; 3],
    cpop_out: PointOnPath,
    /// m_cpopRecentStart: computeFlightDistToGoal's cached start node.
    recent_start: Option<usize>,
}
const MAX_CPOP: i32 = 20;
impl Default for Path {
    fn default() -> Self {
        Self {
            nodes: vec![],
            optimized: false,
            blocked_by_ally: false,
            cpop_valid: false,
            cpop_countdown: MAX_CPOP,
            cpop_in: [0.0; 3],
            cpop_out: PointOnPath {
                dist_along_path: 0.0,
                pos_on_path: [0.0; 3],
                layer: LAYER_GROUND,
            },
            recent_start: None,
        }
    }
}
impl Path {
    /// `Path::peekCachedPointOnPath`: the last computePointOnPath result.
    pub fn cached_point(&self) -> [f32; 3] {
        self.cpop_out.pos_on_path
    }
    /// `Path::appendNode`: a new tail, linked from the old one on an optimized path
    /// (where a repeat of the tail's x and y is ignored).
    pub fn append_node(&mut self, pos: [f32; 3], layer: u8) {
        let tail = self.nodes.len().checked_sub(1);
        if self.optimized
            && let Some(t) = tail
            && self.nodes[t].pos[..2] == pos[..2]
        {
            return;
        }
        self.nodes.push(PathNode {
            pos,
            layer,
            can_optimize: false,
            next_optimized: None,
            next_optimized_dist: 0.0,
            next_optimized_dir: [0.0; 2],
        });
        if self.optimized
            && let Some(t) = tail
        {
            self.set_next_optimized(t, Some(t + 1));
        }
        self.recent_start = None;
    }
    fn prepend(&mut self, pos: [f32; 3], layer: u8) {
        self.nodes.insert(
            0,
            PathNode {
                pos,
                layer,
                can_optimize: false,
                next_optimized: None,
                next_optimized_dist: 0.0,
                next_optimized_dir: [0.0; 2],
            },
        );
        self.optimized = false;
    }
    fn set_next_optimized(&mut self, node: usize, next: Option<usize>) {
        self.nodes[node].next_optimized = next;
        let Some(next) = next else {
            self.nodes[node].next_optimized_dist = 0.0;
            return;
        };
        let (a, b) = (self.nodes[node].pos, self.nodes[next].pos);
        let mut dir = [b[0] - a[0], b[1] - a[1]];
        let mut dist = (dir[0] * dir[0] + dir[1] * dir[1]).sqrt();
        if dist == 0.0 {
            dist = 0.01;
        }
        dir[0] /= dist;
        dir[1] /= dist;
        let n = &mut self.nodes[node];
        n.next_optimized_dist = dist;
        n.next_optimized_dir = dir;
    }
    pub fn last(&self) -> &PathNode {
        self.nodes.last().unwrap()
    }
    /// Path::updateLastNode: move the tail onto `layer` (getLayerForDestination) and
    /// relink the optimized node that leads to it.
    pub fn update_last_node(&mut self, pos: [f32; 3], layer: u8) {
        let tail = self.nodes.len() - 1;
        self.nodes[tail].pos = pos;
        self.nodes[tail].layer = layer;
        if self.optimized
            && let Some(node) = (0..tail).find(|&i| self.nodes[i].next_optimized == Some(tail))
        {
            self.set_next_optimized(node, Some(tail));
        }
    }
    /// AIUpdateInterface::computeQuickPath's ground path: start (at the destination's
    /// height, on the object's `layer`) linked straight to the destination on the
    /// ground layer; not optimized. A unit on a bridge deck keeps its bridge layer.
    pub fn quick(from: [f32; 3], layer: u8, destination: [f32; 3]) -> Self {
        let mut path = Self::default();
        path.prepend(destination, LAYER_GROUND);
        path.prepend([from[0], from[1], destination[2]], layer);
        path.set_next_optimized(0, Some(1));
        path
    }
    /// A hand-built path: `prependNode(start)`, `markOptimized`, then `appendNode` for
    /// each point (a point at the tail's XY is skipped as a zero-length segment).
    pub fn preset(start: [f32; 3], points: &[[f32; 3]]) -> Self {
        let mut path = Self::default();
        path.prepend(start, LAYER_GROUND);
        path.optimized = true;
        for &pos in points {
            let tail = path.nodes.len() - 1;
            let t = path.nodes[tail].pos;
            if pos[0] == t[0] && pos[1] == t[1] {
                continue;
            }
            path.nodes.push(PathNode {
                pos,
                layer: LAYER_GROUND,
                can_optimize: false,
                next_optimized: None,
                next_optimized_dist: 0.0,
                next_optimized_dir: [0.0; 2],
            });
            path.set_next_optimized(tail, Some(tail + 1));
        }
        path
    }
    /// Path::computeFlightDistToGoal: distance and goal for straight flying paths.
    pub fn flight_distance_to_goal(&mut self, pos: [f32; 3]) -> (f32, [f32; 3]) {
        if self.nodes.is_empty() {
            return (0.0, [0.0; 3]);
        }
        let mut cur = match self.recent_start {
            Some(n) => n,
            None => {
                self.recent_start = Some(0);
                0
            }
        };
        let mut goal = self.nodes[cur].pos;
        let mut distance = 0.0_f32;
        let mut use_next = true;
        while let Some(next) = self.nodes[cur].next_optimized {
            if use_next {
                goal = self.nodes[next].pos;
            }
            let (start, end) = (self.nodes[cur].pos, self.nodes[next].pos);
            let to_goal = [end[0] - pos[0], end[1] - pos[1]];
            let mut path_vector = [end[0] - start[0], end[1] - start[1]];
            // Coord2D::normalize leaves a zero-length vector unchanged.
            let length = (path_vector[0] * path_vector[0] + path_vector[1] * path_vector[1]).sqrt();
            if length != 0.0 {
                path_vector = [path_vector[0] / length, path_vector[1] / length];
            }
            let dot = to_goal[0] * path_vector[0] + to_goal[1] * path_vector[1];
            if dot >= 0.0 {
                distance += dot;
                use_next = false;
            } else if use_next {
                self.recent_start = Some(next);
            }
            cur = next;
        }
        (distance, goal)
    }
}

pub use crate::partition::Shape;
/// The object inputs of Pathfinder::classifyObjectFootprint.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Footprint {
    pub id: u32,
    pub position: [f32; 3],
    pub angle: f32,
    pub shape: Shape,
    pub major: f32,
    pub minor: f32,
    pub small: bool,
    pub structure: bool,
    pub mobile: bool,
    /// getHeightAboveTerrain.
    pub height_above_terrain: f32,
    pub blast_crater: bool,
    pub mine: bool,
    pub projectile: bool,
    pub bridge_tower: bool,
    pub fence_width: f32,
    pub fence_x_offset: f32,
    pub walk_on_top_of_wall: bool,
    /// Body damage state BODY_RUBBLE (setTypeAsObstacle makes rubble).
    pub rubble: bool,
    /// KINDOF_CAN_SEE_THROUGH_STRUCTURE.
    pub transparent: bool,
}

#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub struct Pathfinder {
    terrain: Arc<Terrain>,
    /// The ground map (x-major, `ground` cells), then each bridge layer's cells.
    cells: Vec<Cell>,
    ground: usize,
    layers: Vec<Layer>,
    height: usize,
    extent: [[i32; 2]; 2],
    logical_extent: [[i32; 2]; 2],
    infos: Vec<Info>,
    first_free: u32,
    open: u32,
    closed: u32,
    /// Per total cost, the info last inserted into the open list with it: a hint for
    /// where the next cell of that cost goes, checked before use.
    #[serde(skip)]
    open_tails: std::collections::BTreeMap<u16, u32>,
    tunneling: bool,
    cumulative_cells: i32,
    zones: ZoneManager,
    units: std::collections::BTreeMap<u32, UnitCells>,
    aircraft_goals: std::collections::BTreeMap<usize, u32>,
    /// m_ignoreObstacleID (setIgnoreObstacleID around searches).
    ignore_obstacle: u32,
    /// The static classification (type | pinched << 4) before object footprints.
    static_cells: Arc<[u8]>,
    /// m_queuedPathfindRequests ring (PATHFIND_QUEUE_LEN) with head/tail.
    queue: Vec<u32>,
    queue_head: usize,
    queue_tail: usize,
    /// The map's water tables (TerrainLogic's water handles).
    #[serde(default)]
    water: crate::pathfinding::Water,
}
const PATHFIND_QUEUE_LEN: usize = 512;
/// PATHFIND_CELLS_PER_FRAME.
pub const PATHFIND_CELLS_PER_FRAME: i32 = 5000;

/// Cell occupancy as the original records it: flags, goal unit, position unit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Occupancy {
    pub cell: [i32; 2],
    pub flags: u8,
    pub goal_unit: u32,
    pub pos_unit: u32,
}

impl std::fmt::Debug for Pathfinder {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Pathfinder")
            .field("extent", &self.extent)
            .field("free_cell_infos", &self.free_cell_infos())
            .field("units", &self.units)
            .finish_non_exhaustive()
    }
}

impl Pathfinder {
    /// `TerrainLogic::isUnderwater`'s water Z: the highest water table here.
    pub fn water_height(&self, x: f32, y: f32) -> Option<f32> {
        self.water.height(x, y)
    }
    /// `Pathfinder::newMap` over the classified grid, with no objects.
    pub fn new(grid: &GroundGrid) -> Result<Self, String> {
        let summary = grid.summary();
        let hi = summary.bounds[1];
        let height = summary.height;
        let mut cells: Vec<Cell> = grid
            .cells()
            .iter()
            .map(|c| Cell {
                info: NONE,
                zone: 0,
                pinched: c & PINCHED != 0,
                kind: c & 0xf,
                flags: NO_UNITS,
                layer: LAYER_GROUND,
                connect: LAYER_INVALID,
            })
            .collect();
        let ground = cells.len();
        let terrain = grid.terrain().clone();
        let mut layers = Self::classify_layers(&terrain, &mut cells, height, summary.bounds);
        if let Some(wall) = terrain.wall() {
            // classifyWallCells: the wall layer has no ground entry cells.
            let base = cells.len();
            cells.extend(wall.cells.iter().map(|&kind| Cell {
                info: NONE,
                zone: 0,
                pinched: false,
                kind,
                flags: NO_UNITS,
                layer: LAYER_WALL,
                connect: LAYER_INVALID,
            }));
            layers.push(Layer {
                layer: LAYER_WALL,
                origin: wall.origin,
                size: wall.size,
                base,
                zone: 0,
                start: [-1, -1],
                end: [-1, -1],
                destroyed: false,
            });
        }
        let mut infos = vec![EMPTY_INFO; CELL_INFOS_TO_ALLOCATE];
        for (i, info) in infos.iter_mut().enumerate() {
            info.path_parent = if i + 1 < CELL_INFOS_TO_ALLOCATE {
                i as u32 + 1
            } else {
                NONE
            };
        }
        let extent = [
            (hi[0] + 1 + ZONE_BLOCK_SIZE - 1) / ZONE_BLOCK_SIZE,
            (hi[1] + 1 + ZONE_BLOCK_SIZE - 1) / ZONE_BLOCK_SIZE,
        ];
        let mut zones = ZoneManager {
            blocks: vec![
                ZoneBlock {
                    marked_passable: true,
                    ..Default::default()
                };
                (extent[0] * extent[1]) as usize
            ],
            extent,
            ..Default::default()
        };
        zones.calculate(&mut cells, &[], height, hi, &mut layers)?;
        let static_cells: Arc<[u8]> = cells[..ground]
            .iter()
            .map(|c| c.kind | (c.pinched as u8) << 4)
            .collect();
        let logical_extent = Self::logical_extent_of(&terrain);
        Ok(Self {
            terrain,
            cells,
            ground,
            layers,
            height,
            extent: summary.bounds,
            logical_extent,
            infos,
            first_free: 0,
            open: NONE,
            closed: NONE,
            open_tails: Default::default(),
            tunneling: false,
            cumulative_cells: 0,
            zones,
            units: Default::default(),
            aircraft_goals: Default::default(),
            ignore_obstacle: 0,
            static_cells,
            water: grid.water().clone(),
            queue: vec![0; PATHFIND_QUEUE_LEN],
            queue_head: 0,
            queue_tail: 0,
        })
    }

    /// PathfindLayer::allocateCells and classifyCells for every bridge the terrain
    /// holds, after the ground classification: entry cells link both ways to the
    /// ground, and ground under a low deck becomes CELL_BRIDGE_IMPASSABLE.
    fn classify_layers(
        terrain: &Terrain,
        cells: &mut Vec<Cell>,
        height: usize,
        extent: [[i32; 2]; 2],
    ) -> Vec<Layer> {
        use rgenerals_compat::numeric::real_to_int_ceil;
        let mut layers = vec![];
        for bridge in terrain.bridges() {
            if bridge.layer == LAYER_GROUND {
                continue;
            }
            let (lo, hi) = bridge.bounds;
            let pad = CELL_SIZE / 100.0;
            let mut origin = [
                floor_int((lo[0] - pad) / CELL_SIZE) - 1,
                floor_int((lo[1] - pad) / CELL_SIZE) - 1,
            ];
            let mut max = [
                real_to_int_ceil((hi[0] + pad) / CELL_SIZE) + 1,
                real_to_int_ceil((hi[1] + pad) / CELL_SIZE) + 1,
            ];
            for k in 0..2 {
                origin[k] = origin[k].max(extent[0][k]);
                max[k] = max[k].min(extent[1][k]);
            }
            if max[0] <= origin[0] || max[1] <= origin[1] {
                continue;
            }
            let size = [max[0] - origin[0], max[1] - origin[1]];
            let base = cells.len();
            let blank = Cell {
                info: NONE,
                zone: 0,
                pinched: false,
                kind: CELL_IMPASSABLE,
                flags: NO_UNITS,
                layer: bridge.layer,
                connect: LAYER_INVALID,
            };
            cells.resize(base + (size[0] * size[1]) as usize, blank);
            for i in 0..size[0] {
                for j in 0..size[1] {
                    let (x, y) = (i + origin[0], j + origin[1]);
                    let c = base + (i * size[1] + j) as usize;
                    Self::classify_layer_cell(terrain, cells, height, bridge, x, y, c);
                }
            }
            let info = &bridge.info;
            let mut dir = [
                info.to[0] - info.from[0],
                info.to[1] - info.from[1],
                info.to[2] - info.from[2],
            ];
            let len = (dir[0] * dir[0] + dir[1] * dir[1] + dir[2] * dir[2]).sqrt();
            dir = dir.map(|d| d / len * CELL_SIZE * 0.7);
            layers.push(Layer {
                layer: bridge.layer,
                origin,
                size,
                base,
                zone: 0,
                start: [
                    floor_int((info.from[0] - dir[0]) / CELL_SIZE),
                    floor_int((info.from[1] - dir[1]) / CELL_SIZE),
                ],
                end: [
                    floor_int((info.to[0] + dir[0]) / CELL_SIZE),
                    floor_int((info.to[1] + dir[1]) / CELL_SIZE),
                ],
                destroyed: false,
            });
        }
        layers
    }
    /// PathfindLayer::classifyLayerMapCell.
    fn classify_layer_cell(
        terrain: &Terrain,
        cells: &mut [Cell],
        height: usize,
        bridge: &crate::bridge::Bridge,
        x: i32,
        y: i32,
        c: usize,
    ) {
        let lo = [x as f32 * CELL_SIZE, y as f32 * CELL_SIZE];
        let hi = [lo[0] + CELL_SIZE, lo[1] + CELL_SIZE];
        let count = [lo, [lo[0], hi[1]], hi, [hi[0], lo[1]]]
            .into_iter()
            .filter(|p| bridge.contains(*p))
            .count();
        let ground = x as usize * height + y as usize;
        let cell = &mut cells[c];
        cell.kind = CELL_IMPASSABLE;
        cell.connect = LAYER_INVALID;
        if count == 4 {
            cell.kind = CELL_CLEAR;
        } else {
            if count != 0 {
                cell.kind = CELL_BRIDGE_IMPASSABLE;
            }
            let region = (lo, hi);
            if bridge.cell_on_side(&region) {
                cell.kind = CELL_BRIDGE_IMPASSABLE;
            } else {
                if bridge.cell_on_end(&region) {
                    cell.kind = CELL_CLEAR;
                }
                if bridge.cell_entry_point(&region) {
                    cell.kind = CELL_CLEAR;
                    cell.connect = LAYER_GROUND;
                    cells[ground].connect = bridge.layer;
                }
            }
        }
        let cell = cells[c];
        if cell.kind != CELL_IMPASSABLE && cell.connect != LAYER_GROUND {
            // Bridge clearance: ground less than a layer step below the deck.
            let center = [lo[0] + CELL_SIZE / 2.0, lo[1] + CELL_SIZE / 2.0];
            let ground_height = terrain
                .sample(center[0], center[1])
                .map_or(0.0, |s| s.height);
            if ground_height + crate::bridge::LAYER_Z_CLOSE_ENOUGH > bridge.height(center).0
                && cells[ground].kind != CELL_OBSTACLE
            {
                cells[ground].kind = CELL_BRIDGE_IMPASSABLE;
            }
        }
    }

    pub fn free_cell_infos(&self) -> usize {
        let mut n = 0;
        let mut i = self.first_free;
        while i != NONE {
            n += 1;
            i = self.infos[i as usize].path_parent;
        }
        n
    }
    /// m_cumulativeCellsAllocated; processPathfindQueue resets it each frame.
    pub fn cumulative_cells(&self) -> i32 {
        self.cumulative_cells
    }
    /// processPathfindQueue's start of a frame's requests: the current logical
    /// extent from TerrainLogic::getExtent (the active boundary, which
    /// MAP_SWITCH_BORDER changes) and m_cumulativeCellsAllocated reset.
    pub fn begin_queue_frame(&mut self) {
        self.logical_extent = Self::logical_extent_of(&self.terrain);
        self.cumulative_cells = 0;
    }
    fn logical_extent_of(terrain: &Terrain) -> [[i32; 2]; 2] {
        let e = terrain.info().extent;
        [
            [
                floor_int(e.lo[0] / CELL_SIZE),
                floor_int(e.lo[1] / CELL_SIZE),
            ],
            [
                floor_int(e.hi[0] / CELL_SIZE) - 1,
                floor_int(e.hi[1] / CELL_SIZE) - 1,
            ],
        ]
    }
    /// Pathfinder::queueForPath.
    pub fn queue_for_path(&mut self, id: u32) -> bool {
        let mut slot = self.queue_head;
        while slot != self.queue_tail {
            if self.queue[slot] == id {
                return true;
            }
            slot = (slot + 1) % PATHFIND_QUEUE_LEN;
        }
        let next = (self.queue_tail + 1) % PATHFIND_QUEUE_LEN;
        if next == self.queue_head {
            return false; // ran out of queue slots
        }
        self.queue[self.queue_tail] = id;
        self.queue_tail = next;
        true
    }
    /// processPathfindQueue: the next request while the per-frame budget lasts.
    /// The slot is cleared first; call `finish_queued` after doPathfind.
    pub fn begin_queued(&mut self) -> Option<u32> {
        if self.cumulative_cells >= PATHFIND_CELLS_PER_FRAME || self.queue_tail == self.queue_head {
            return None;
        }
        let id = self.queue[self.queue_head];
        self.queue[self.queue_head] = 0;
        Some(id)
    }
    pub fn finish_queued(&mut self) {
        self.queue_head = (self.queue_head + 1) % PATHFIND_QUEUE_LEN;
    }
    pub fn unit_cells(&self, id: u32) -> UnitCells {
        self.units.get(&id).copied().unwrap_or_default()
    }
    /// Every occupied cell, x-major.
    pub fn occupancy(&self) -> Vec<Occupancy> {
        (0..self.cells.len())
            .filter(|&c| self.cells[c].flags != NO_UNITS)
            .map(|c| Occupancy {
                cell: self.cell_xy(c),
                flags: self.cells[c].flags,
                goal_unit: self.goal_unit(c),
                pos_unit: self.pos_unit(c),
            })
            .collect()
    }
    pub fn hash_state(&self, crc: &mut rgenerals_compat::checksum::Crc) {
        crc.update(&(self.free_cell_infos() as u32).to_le_bytes());
        for o in self.occupancy() {
            for v in [
                o.cell[0] as u32,
                o.cell[1] as u32,
                o.flags as u32,
                o.goal_unit,
                o.pos_unit,
            ] {
                crc.update(&v.to_le_bytes());
            }
        }
        for (cell, id, kind) in self.obstacles() {
            for v in [cell[0] as u32, cell[1] as u32, id, kind as u32] {
                crc.update(&v.to_le_bytes());
            }
        }
        crc.update(&self.zones.next_calculate.to_le_bytes());
        // Zone-block passable flags are per-search scratch, reset by every findPath.
        crc.update(&(self.queue_head as u32).to_le_bytes());
        crc.update(&(self.queue_tail as u32).to_le_bytes());
        let mut slot = self.queue_head;
        while slot != self.queue_tail {
            crc.update(&self.queue[slot].to_le_bytes());
            slot = (slot + 1) % PATHFIND_QUEUE_LEN;
        }
        for (cell, id) in &self.aircraft_goals {
            crc.update(&(*cell as u32).to_le_bytes());
            crc.update(&id.to_le_bytes());
        }
        for (id, u) in &self.units {
            for v in [
                *id,
                u.goal[0] as u32,
                u.goal[1] as u32,
                u.current[0] as u32,
                u.current[1] as u32,
            ] {
                crc.update(&v.to_le_bytes());
            }
        }
    }

    // ---- cell access -------------------------------------------------------
    fn get_cell(&self, x: i32, y: i32) -> Option<usize> {
        let [lo, hi] = self.extent;
        (x >= lo[0] && x <= hi[0] && y >= lo[1] && y <= hi[1])
            .then(|| x as usize * self.height + y as usize)
    }
    /// Pathfinder::getCell(layer, x, y): a bridge layer's cell, falling back to the
    /// ground where the layer has none or it is CELL_IMPASSABLE.
    fn get_cell_on(&self, layer: u8, x: i32, y: i32) -> Option<usize> {
        let ground = self.get_cell(x, y)?;
        if layer > LAYER_GROUND
            && let Some(l) = self.layers.iter().find(|l| l.layer == layer)
        {
            let (i, j) = (x - l.origin[0], y - l.origin[1]);
            if i >= 0 && i < l.size[0] && j >= 0 && j < l.size[1] {
                let c = l.base + (i * l.size[1] + j) as usize;
                if self.cells[c].kind != CELL_IMPASSABLE {
                    return Some(c);
                }
            }
        }
        Some(ground)
    }
    fn get_cell_on_at(&self, layer: u8, pos: [f32; 3]) -> Option<usize> {
        let (c, overflow) = self.world_to_cell(pos);
        if overflow {
            None
        } else {
            self.get_cell_on(layer, c[0], c[1])
        }
    }
    fn get_clipped_cell_on(&self, layer: u8, pos: [f32; 3]) -> usize {
        let (c, _) = self.world_to_cell(pos);
        self.get_cell_on(layer, c[0], c[1]).unwrap()
    }
    /// The grid coordinates of any cell, ground or layer.
    fn cell_xy(&self, c: usize) -> [i32; 2] {
        if c < self.ground {
            return [(c / self.height) as i32, (c % self.height) as i32];
        }
        let l = self
            .layers
            .iter()
            .rev()
            .find(|l| l.base <= c)
            .expect("layer cell");
        let local = (c - l.base) as i32;
        [
            l.origin[0] + local / l.size[1],
            l.origin[1] + local % l.size[1],
        ]
    }
    /// The ground cell type at a cell index (getCell(...)->getType()).
    pub fn cell_kind(&self, x: i32, y: i32) -> Option<(u8, bool)> {
        self.get_cell(x, y)
            .map(|c| (self.cells[c].kind, self.cells[c].pinched))
    }
    /// getCell(layer, x, y)'s type and pinch: a bridge layer's cell, else the ground's.
    pub fn cell_kind_on(&self, layer: u8, x: i32, y: i32) -> Option<(u8, bool)> {
        self.get_cell_on(layer, x, y)
            .map(|c| (self.cells[c].kind, self.cells[c].pinched))
    }
    fn world_to_cell(&self, pos: [f32; 3]) -> ([i32; 2], bool) {
        let mut c = [floor_int(pos[0] / CELL_SIZE), floor_int(pos[1] / CELL_SIZE)];
        let mut overflow = false;
        // Clamp low then high, as the original does per axis.
        for (v, lo) in c.iter_mut().zip(self.extent[0]) {
            if *v < lo {
                overflow = true;
                *v = lo;
            }
        }
        for (v, hi) in c.iter_mut().zip(self.extent[1]) {
            if *v > hi {
                overflow = true;
                *v = hi;
            }
        }
        (c, overflow)
    }
    fn get_cell_at(&self, pos: [f32; 3]) -> Option<usize> {
        let (c, overflow) = self.world_to_cell(pos);
        if overflow {
            None
        } else {
            self.get_cell(c[0], c[1])
        }
    }
    /// Pathfinder::isPointOnWall.
    pub fn point_on_wall(&self, x: f32, y: f32) -> bool {
        self.terrain.point_on_wall(x, y)
    }
    /// Pathfinder::getWallHeight.
    pub fn wall_height(&self) -> f32 {
        self.terrain.wall_height()
    }
    /// TerrainLogic::getLayerForDestination.
    pub fn layer_for_destination(&self, pos: [f32; 3]) -> u8 {
        self.terrain.layer_for_destination(pos)
    }
    /// TerrainLogic::getHighestLayerForDestination with onlyHealthyBridges: a rubble
    /// bridge (a destroyed layer) is skipped.
    pub fn highest_healthy_layer_for_destination(&self, pos: [f32; 3]) -> u8 {
        self.terrain
            .highest_layer_for_destination_where(pos, |layer| {
                !self.layers.iter().any(|l| l.layer == layer && l.destroyed)
            })
    }
    /// TerrainLogic::getLayerHeight.
    pub fn layer_height(&self, x: f32, y: f32, layer: u8) -> f32 {
        self.terrain.layer_height(x, y, layer)
    }
    /// `Weapon.cpp`'s clipToTerrainExtent: one cell inside TerrainLogic::getExtent.
    pub fn clip_to_terrain_extent(&self, p: &mut [f32; 3]) {
        let e = self.terrain.info().extent;
        p[0] = p[0].max(e.lo[0] + CELL_SIZE).min(e.hi[0] - CELL_SIZE);
        p[1] = p[1].max(e.lo[1] + CELL_SIZE).min(e.hi[1] - CELL_SIZE);
    }
    pub fn ground_height(&self, x: f32, y: f32) -> f32 {
        self.terrain.sample(x, y).map(|s| s.height).unwrap_or(0.0)
    }

    // ---- cell info pool and lists -----------------------------------------
    fn info(&self, cell: usize) -> &Info {
        &self.infos[self.cells[cell].info as usize]
    }
    fn info_mut(&mut self, cell: usize) -> &mut Info {
        let i = self.cells[cell].info as usize;
        &mut self.infos[i]
    }
    fn has_info(&self, cell: usize) -> bool {
        self.cells[cell].info != NONE
    }
    fn allocate_info(&mut self, cell: usize, pos: [i32; 2]) -> bool {
        if self.cells[cell].info != NONE {
            return true;
        }
        let i = self.first_free;
        if i != NONE {
            self.first_free = self.infos[i as usize].path_parent;
            self.infos[i as usize] = Info {
                cell: cell as u32,
                pos,
                ..EMPTY_INFO
            };
        }
        self.cells[cell].info = i;
        i != NONE
    }
    fn release_info(&mut self, cell: usize) {
        let c = self.cells[cell];
        if c.kind == CELL_OBSTACLE || c.flags != NO_UNITS || c.info == NONE {
            return;
        }
        let info = self.infos[c.info as usize];
        if info.prev_open != NONE || info.next_open != NONE || info.open || info.closed {
            return;
        }
        self.infos[c.info as usize].path_parent = self.first_free;
        self.first_free = c.info;
        self.cells[cell].info = NONE;
    }
    fn goal_unit(&self, cell: usize) -> u32 {
        if self.has_info(cell) {
            self.info(cell).goal_unit
        } else {
            0
        }
    }
    fn pos_unit(&self, cell: usize) -> u32 {
        if self.has_info(cell) {
            self.info(cell).pos_unit
        } else {
            0
        }
    }
    /// PathfindCell::setGoalUnit.
    fn set_goal_unit(&mut self, cell: usize, unit: u32, pos: [i32; 2]) {
        if unit == 0 {
            if self.has_info(cell) {
                self.info_mut(cell).goal_unit = 0;
                if self.info(cell).pos_unit == 0 {
                    self.cells[cell].flags = NO_UNITS;
                    self.release_info(cell);
                } else {
                    self.cells[cell].flags = UNIT_PRESENT_MOVING;
                }
            }
            return;
        }
        if !self.has_info(cell) {
            self.allocate_info(cell, pos);
        }
        if !self.has_info(cell) {
            return;
        }
        self.info_mut(cell).goal_unit = unit;
        let p = self.info(cell).pos_unit;
        self.cells[cell].flags = if unit == p {
            UNIT_PRESENT_FIXED
        } else if p == 0 {
            UNIT_GOAL
        } else {
            UNIT_GOAL_OTHER_MOVING
        };
    }
    /// PathfindCell::setPosUnit.
    fn set_pos_unit(&mut self, cell: usize, unit: u32, pos: [i32; 2]) {
        if unit == 0 {
            if self.has_info(cell) {
                self.info_mut(cell).pos_unit = 0;
                if self.info(cell).goal_unit == 0 {
                    self.cells[cell].flags = NO_UNITS;
                    self.release_info(cell);
                } else {
                    self.cells[cell].flags = UNIT_GOAL;
                }
            }
            return;
        }
        if !self.has_info(cell) {
            self.allocate_info(cell, pos);
        }
        if !self.has_info(cell) {
            return;
        }
        let g = self.info(cell).goal_unit;
        if g != 0 && g == self.info(cell).pos_unit {
            return;
        }
        self.info_mut(cell).pos_unit = unit;
        self.cells[cell].flags = if unit == g {
            UNIT_PRESENT_FIXED
        } else if g == 0 {
            UNIT_PRESENT_MOVING
        } else {
            UNIT_GOAL_OTHER_MOVING
        };
    }
    fn x_index(&self, cell: usize) -> i32 {
        self.info(cell).pos[0] as u16 as i32
    }
    fn y_index(&self, cell: usize) -> i32 {
        self.info(cell).pos[1] as u16 as i32
    }
    fn info_cell(&self, info: u32) -> u32 {
        if info == NONE {
            NONE
        } else {
            self.infos[info as usize].cell
        }
    }
    fn parent_cell(&self, cell: usize) -> Option<usize> {
        let i = self.cells[cell].info;
        if i == NONE {
            return None;
        }
        let p = self.infos[i as usize].path_parent;
        (p != NONE).then(|| self.infos[p as usize].cell as usize)
    }
    fn set_parent(&mut self, cell: usize, parent: usize) {
        let p = self.cells[parent].info;
        self.info_mut(cell).path_parent = p;
    }
    fn open(&self, cell: usize) -> bool {
        self.info(cell).open
    }
    fn closed(&self, cell: usize) -> bool {
        self.info(cell).closed
    }
    fn on_list(&self, cell: usize) -> bool {
        self.has_info(cell) && (self.open(cell) || self.closed(cell))
    }
    fn cost_so_far_value(&self, cell: usize) -> u32 {
        self.info(cell).cost_so_far as u32
    }
    fn set_cost_so_far(&mut self, cell: usize, cost: u32) {
        if self.has_info(cell) {
            self.info_mut(cell).cost_so_far = cost as u16;
        }
    }
    fn set_total_cost(&mut self, cell: usize, cost: u32) {
        if self.has_info(cell) {
            self.info_mut(cell).total_cost = cost as u16;
        }
    }
    fn start_pathfind(&mut self, cell: usize, goal: usize) {
        self.start_pathfind_to(cell, Some(goal));
    }
    fn start_pathfind_to(&mut self, cell: usize, goal: Option<usize>) {
        let total = goal.map_or(0, |g| self.cost_to_goal(cell, g));
        let info = self.info_mut(cell);
        info.next_open = NONE;
        info.prev_open = NONE;
        info.path_parent = NONE;
        info.cost_so_far = 0;
        info.total_cost = total as u16;
        info.open = true;
        info.closed = false;
    }
    fn put_on_sorted_open_list(&mut self, cell: usize, list: u32) -> u32 {
        let me = self.cells[cell].info;
        let mut list = list;
        if list == NONE {
            list = cell as u32;
            let info = self.info_mut(cell);
            info.prev_open = NONE;
            info.next_open = NONE;
        } else {
            let total = self.info(cell).total_cost;
            // The cell goes after the last one costing no more (equal costs keep their
            // order) and before the first costing more.
            let after = |info: u32| {
                let Some(i) = self.infos.get(info as usize) else {
                    return false;
                };
                i.open
                    && i.total_cost <= total
                    && (i.next_open == NONE || self.infos[i.next_open as usize].total_cost > total)
            };
            let hint = self.open_tails.range(..=total).next_back().map(|(_, &i)| i);
            let (mut c, mut last) = match hint.filter(|&i| after(i)) {
                Some(i) => (
                    self.info_cell(self.infos[i as usize].next_open),
                    self.infos[i as usize].cell,
                ),
                None => (list, NONE),
            };
            while c != NONE {
                if self.info(c as usize).total_cost > total {
                    break;
                }
                last = c;
                c = self.info_cell(self.info(c as usize).next_open);
            }
            if c != NONE {
                let ci = self.cells[c as usize].info;
                let prev = self.infos[ci as usize].prev_open;
                if prev != NONE {
                    self.infos[prev as usize].next_open = me;
                } else {
                    list = cell as u32;
                }
                self.infos[me as usize].prev_open = prev;
                self.infos[ci as usize].prev_open = me;
                self.infos[me as usize].next_open = ci;
            } else {
                let li = self.cells[last as usize].info;
                self.infos[li as usize].next_open = me;
                self.infos[me as usize].prev_open = li;
                self.infos[me as usize].next_open = NONE;
            }
        }
        let total = self.info(cell).total_cost;
        self.open_tails.insert(total, me);
        let info = self.info_mut(cell);
        info.open = true;
        info.closed = false;
        list
    }
    fn unlink(&mut self, cell: usize, list: u32) -> u32 {
        let me = self.cells[cell].info as usize;
        let (next, prev) = (self.infos[me].next_open, self.infos[me].prev_open);
        let mut list = list;
        if next != NONE {
            self.infos[next as usize].prev_open = prev;
        }
        if prev != NONE {
            self.infos[prev as usize].next_open = next;
        } else {
            list = self.info_cell(next);
        }
        self.infos[me].next_open = NONE;
        self.infos[me].prev_open = NONE;
        list
    }
    fn remove_from_open_list(&mut self, cell: usize, list: u32) -> u32 {
        let me = self.cells[cell].info;
        let (total, prev) = (
            self.infos[me as usize].total_cost,
            self.infos[me as usize].prev_open,
        );
        if self.open_tails.get(&total) == Some(&me) {
            if prev != NONE && self.infos[prev as usize].total_cost == total {
                self.open_tails.insert(total, prev);
            } else {
                self.open_tails.remove(&total);
            }
        }
        let list = self.unlink(cell, list);
        self.info_mut(cell).open = false;
        list
    }
    fn remove_from_closed_list(&mut self, cell: usize, list: u32) -> u32 {
        let list = self.unlink(cell, list);
        self.info_mut(cell).closed = false;
        list
    }
    fn put_on_closed_list(&mut self, cell: usize, list: u32) -> u32 {
        if self.info(cell).closed {
            return list;
        }
        let me = self.cells[cell].info;
        let next = if list == NONE {
            NONE
        } else {
            self.cells[list as usize].info
        };
        let info = self.info_mut(cell);
        info.closed = true;
        info.prev_open = NONE;
        info.next_open = next;
        if list != NONE {
            self.infos[next as usize].prev_open = me;
        }
        cell as u32
    }
    fn release_list(&mut self, list: u32, open: bool) -> i32 {
        let mut count = 0;
        let mut list = list;
        while list != NONE {
            count += 1;
            let cur = list as usize;
            let ci = self.cells[cur].info as usize;
            list = self.info_cell(self.infos[ci].next_open);
            let info = &mut self.infos[ci];
            info.next_open = NONE;
            info.prev_open = NONE;
            if open {
                info.open = false;
            } else {
                info.closed = false;
            }
            self.release_info(cur);
        }
        count
    }
    fn clean_open_and_closed_lists(&mut self) {
        let mut count = 0;
        if self.open != NONE {
            count += self.release_list(self.open, true);
            self.open = NONE;
        }
        self.open_tails.clear();
        if self.closed != NONE {
            count += self.release_list(self.closed, false);
            self.closed = NONE;
        }
        self.cumulative_cells += count;
    }

    // ---- costs ------------------------------------------------------------
    fn cost_to_goal(&self, cell: usize, goal: usize) -> u32 {
        let dx = (self.info(cell).pos[0] - self.x_index(goal)).abs();
        let dy = (self.info(cell).pos[1] - self.y_index(goal)).abs();
        (if dx > dy {
            COST_ORTHOGONAL * dx + (COST_ORTHOGONAL * dy) / 2
        } else {
            COST_ORTHOGONAL * dy + (COST_ORTHOGONAL * dx) / 2
        }) as u32
    }
    fn cost_to_hier_goal(&self, cell: usize, goal: usize) -> u32 {
        if !self.has_info(cell) {
            return 100000;
        }
        let dx = self.info(cell).pos[0] - self.x_index(goal);
        let dy = self.info(cell).pos[1] - self.y_index(goal);
        let d = ((dx * dx + dy * dy) as f32).sqrt();
        floor_int(COST_ORTHOGONAL as f32 * d + 0.5) as u32
    }
    fn cost_so_far(&self, cell: usize, parent: usize) -> u32 {
        let prev = [
            self.x_index(parent) - self.info(cell).pos[0],
            self.y_index(parent) - self.info(cell).pos[1],
        ];
        let mut cost = self.cost_so_far_value(parent) as i32
            + if prev[0] == 0 || prev[1] == 0 {
                COST_ORTHOGONAL
            } else {
                COST_DIAGONAL
            };
        if self.cells[cell].pinched {
            cost += COST_DIAGONAL;
        }
        let mut turns = 0;
        if let Some(pp) = self.parent_cell(parent) {
            let dir = [
                self.x_index(pp) - self.x_index(parent),
                self.y_index(pp) - self.y_index(parent),
            ];
            if dir != prev {
                let dot = dir[0] * prev[0] + dir[1] * prev[1];
                turns = if dot > 0 {
                    4
                } else if dot == 0 {
                    8
                } else {
                    16
                };
            }
        }
        (cost + turns) as u32
    }

    // ---- predicates -------------------------------------------------------
    fn valid_movement_cell(&self, crusher: bool, acceptable: u32, cell: Option<usize>) -> bool {
        let Some(c) = cell else { return false };
        if self.is_obstacle_present(c, self.ignore_obstacle) {
            return true;
        }
        if crusher && self.is_obstacle_fence(c) {
            return true;
        }
        surfaces(self.cells[c].kind) & acceptable != 0
    }
    /// PathfindCell::isObstaclePresent.
    fn is_obstacle_present(&self, cell: usize, id: u32) -> bool {
        id != 0
            && self.cells[cell].kind == CELL_OBSTACLE
            && self.has_info(cell)
            && self.info(cell).obstacle == id
    }
    /// Every cell's isObstacleFence, for the zone calculation.
    fn fence_cells(&self) -> Vec<bool> {
        (0..self.cells.len())
            .map(|c| self.is_obstacle_fence(c))
            .collect()
    }
    fn is_obstacle_fence(&self, cell: usize) -> bool {
        self.has_info(cell) && self.info(cell).obstacle_fence
    }
    /// setIgnoreObstacleID.
    /// The original logical heightmap is edited in place during construction.
    pub fn set_terrain(&mut self, terrain: Arc<Terrain>) {
        self.terrain = terrain;
    }
    pub fn set_ignore_obstacle(&mut self, id: u32) {
        self.ignore_obstacle = id;
    }

    // ---- object footprints --------------------------------------------------
    /// PathfindCell::setTypeAsObstacle.
    fn set_type_as_obstacle(&mut self, cell: usize, fp: &Footprint, pos: [i32; 2]) -> bool {
        if !matches!(self.cells[cell].kind, CELL_CLEAR | CELL_IMPASSABLE) {
            return false;
        }
        if fp.rubble {
            self.cells[cell].kind = CELL_RUBBLE;
            if self.has_info(cell) {
                self.info_mut(cell).obstacle = 0;
                self.release_info(cell);
            }
            return true;
        }
        self.cells[cell].kind = CELL_OBSTACLE;
        if !self.has_info(cell) && !self.allocate_info(cell, pos) {
            return false;
        }
        let info = self.info_mut(cell);
        info.obstacle = fp.id;
        info.obstacle_fence = false;
        info.obstacle_transparent = fp.transparent;
        true
    }
    /// PathfindCell::removeObstacle.
    fn remove_obstacle(&mut self, cell: usize, id: u32) -> bool {
        if self.cells[cell].kind == CELL_RUBBLE {
            self.cells[cell].kind = CELL_CLEAR;
        }
        if !self.has_info(cell) || self.info(cell).obstacle != id {
            return false;
        }
        self.cells[cell].kind = CELL_CLEAR;
        self.info_mut(cell).obstacle = 0;
        self.release_info(cell);
        true
    }
    /// PathfindCell::setType: obstacle cells keep their type.
    fn set_type(&mut self, cell: usize, kind: u8) {
        if self.has_info(cell) && self.info(cell).obstacle != 0 {
            self.cells[cell].kind = CELL_OBSTACLE;
            return;
        }
        self.cells[cell].kind = kind;
    }
    /// Pathfinder::classifyObjectFootprint (insert: addObjectToPathfindMap).
    /// Unit goal/position removal on delete is the caller's removeUnitFromPathfindMap.
    pub fn classify_object_footprint(&mut self, fp: &Footprint, insert: bool, frame: u32) {
        if fp.mine || fp.projectile || fp.bridge_tower {
            return;
        }
        if fp.fence_width > 0.0 {
            self.classify_fence(fp, insert, frame);
            return;
        }
        if !insert && fp.blast_crater {
            return;
        }
        if !fp.structure || fp.mobile || fp.small {
            return;
        }
        if fp.height_above_terrain > CELL_SIZE && !fp.blast_crater {
            return;
        }
        self.internal_classify_object_footprint(fp, insert, frame);
    }
    /// Pathfinder::classifyFence: a FenceWidth-long, one-tenth-cell-thick strip from
    /// FenceXOffset along the object's direction, stepped at half a cell, marks fence
    /// obstacles; only a change refreshes the zones (no pinch pass).
    fn classify_fence(&mut self, fp: &Footprint, insert: bool, frame: u32) {
        let pos = fp.position;
        let (halfx, halfy) = (fp.fence_width / 2.0, CELL_SIZE / 10.0);
        let offset = fp.fence_x_offset;
        let (c, s) = (
            rgenerals_compat::numeric::cos(fp.angle),
            rgenerals_compat::numeric::sin(fp.angle),
        );
        const STEP: f32 = CELL_SIZE * 0.5;
        let (ydx, ydy, xdx, xdy) = (s * STEP, -c * STEP, c * STEP, s * STEP);
        let steps_x = rgenerals_compat::numeric::real_to_int_ceil(2.0 * halfx / STEP);
        let steps_y = rgenerals_compat::numeric::real_to_int_ceil(2.0 * halfy / STEP);
        let mut tl_x = pos[0] - offset * c - halfy * s;
        let mut tl_y = pos[1] + halfy * c - offset * s;
        let start = [
            floor_int((pos[0] + 0.5) / CELL_SIZE),
            floor_int((pos[1] + 0.5) / CELL_SIZE),
        ];
        // The original leaves cellBounds.hi uninitialized; here it starts at lo.
        let mut bounds = [start, start];
        let hi = self.extent[1];
        let mut changed = false;
        for _ in 0..steps_y {
            let (mut x, mut y) = (tl_x, tl_y);
            for _ in 0..steps_x {
                let cx = floor_int((x + 0.5) / CELL_SIZE);
                let cy = floor_int((y + 0.5) / CELL_SIZE);
                if cx >= 0 && cy >= 0 && cx < hi[0] && cy < hi[1] {
                    let cell = cx as usize * self.height + cy as usize;
                    let did = if insert {
                        self.set_type_as_fence(cell, fp, [cx, cy])
                    } else {
                        self.remove_obstacle(cell, fp.id)
                    };
                    if did {
                        changed = true;
                        self.cells[cell].set_zone(0);
                    }
                    bounds[0][0] = bounds[0][0].min(cx);
                    bounds[0][1] = bounds[0][1].min(cy);
                    bounds[1][0] = bounds[1][0].max(cx);
                    bounds[1][1] = bounds[1][1].max(cy);
                }
                x += xdx;
                y += xdy;
            }
            tl_x += ydx;
            tl_y += ydy;
        }
        if changed {
            self.zones.mark_dirty(frame);
            let height = self.height;
            self.zones
                .update_for_modify(&mut self.cells, height, bounds, self.extent[1]);
        }
    }
    /// PathfindCell::setTypeAsObstacle(obj, isFence = true).
    fn set_type_as_fence(&mut self, cell: usize, fp: &Footprint, pos: [i32; 2]) -> bool {
        let done = self.set_type_as_obstacle(cell, fp, pos);
        if done && self.has_info(cell) && !fp.rubble {
            self.info_mut(cell).obstacle_fence = true;
        }
        done
    }
    /// `createAWallFromMyFootprint` / `removeWallFromMyFootprint`.
    pub fn wall_from_footprint(&mut self, fp: &Footprint, insert: bool, frame: u32) {
        self.internal_classify_object_footprint(fp, insert, frame);
    }
    fn internal_classify_object_footprint(&mut self, fp: &Footprint, insert: bool, frame: u32) {
        let pos = fp.position;
        let start = [
            floor_int((pos[0] + 0.5) / CELL_SIZE),
            floor_int((pos[1] + 0.5) / CELL_SIZE),
        ];
        let mut bounds = [start, start];
        let hi = self.extent[1];
        let mark = |pf: &mut Self, i: i32, j: i32, bounds: &mut [[i32; 2]; 2]| {
            if i >= 0 && j >= 0 && i < hi[0] && j < hi[1] {
                let c = i as usize * pf.height + j as usize;
                let changed = if insert {
                    pf.set_type_as_obstacle(c, fp, [i, j])
                } else {
                    pf.remove_obstacle(c, fp.id)
                };
                if changed {
                    pf.cells[c].set_zone(0);
                }
                bounds[0][0] = bounds[0][0].min(i);
                bounds[0][1] = bounds[0][1].min(j);
                bounds[1][0] = bounds[1][0].max(i);
                bounds[1][1] = bounds[1][1].max(j);
            }
        };
        match fp.shape {
            Shape::Box => {
                self.zones.mark_dirty(frame);
                let (halfx, halfy) = (fp.major, fp.minor);
                // DEFAULT_TRIG Cos/Sin are the CRT single-precision functions.
                let (c, s) = (
                    rgenerals_compat::numeric::cos(fp.angle),
                    rgenerals_compat::numeric::sin(fp.angle),
                );
                const STEP: f32 = CELL_SIZE * 0.5;
                let (ydx, ydy, xdx, xdy) = (s * STEP, -c * STEP, c * STEP, s * STEP);
                let steps_x = rgenerals_compat::numeric::real_to_int_ceil(2.0 * halfx / STEP);
                let steps_y = rgenerals_compat::numeric::real_to_int_ceil(2.0 * halfy / STEP);
                let mut tl_x = pos[0] - halfx * c - halfy * s;
                let mut tl_y = pos[1] + halfy * c - halfx * s;
                for _ in 0..steps_y {
                    let (mut x, mut y) = (tl_x, tl_y);
                    for _ in 0..steps_x {
                        let cx = floor_int((x + 0.5) / CELL_SIZE);
                        let cy = floor_int((y + 0.5) / CELL_SIZE);
                        mark(self, cx, cy, &mut bounds);
                        x += xdx;
                        y += xdy;
                    }
                    tl_x += ydx;
                    tl_y += ydy;
                }
            }
            Shape::Sphere | Shape::Cylinder => {
                self.zones.mark_dirty(frame);
                let radius = fp.major;
                let top_left = [
                    floor_int(0.5 + (pos[0] - radius) / CELL_SIZE) - 1,
                    floor_int(0.5 + (pos[1] - radius) / CELL_SIZE) - 1,
                ];
                let mut size = radius / CELL_SIZE;
                let center = [pos[0] / CELL_SIZE, pos[1] / CELL_SIZE];
                size += 0.4;
                let r2 = size * size;
                // Int + Real is a Real expression truncated back to Int.
                let bottom_right = [
                    (top_left[0] as f32 + 2.0 * size + 2.0) as i32,
                    (top_left[1] as f32 + 2.0 * size + 2.0) as i32,
                ];
                for j in top_left[1]..bottom_right[1] {
                    for i in top_left[0]..bottom_right[0] {
                        let dx = i as f32 + 0.5 - center[0];
                        let dy = j as f32 + 0.5 - center[1];
                        if dx * dx + dy * dy <= r2 {
                            mark(self, i, j, &mut bounds);
                        }
                    }
                }
            }
        }
        let height = self.height;
        self.zones
            .update_for_modify(&mut self.cells, height, bounds, self.extent[1]);
        let [lo, hi] = self.extent;
        let mut b = [
            [bounds[0][0] - 2, bounds[0][1] - 2],
            [bounds[1][0] + 2, bounds[1][1] + 2],
        ];
        b[0][0] = b[0][0].max(lo[0]);
        b[0][1] = b[0][1].max(lo[1]);
        b[1][0] = b[1][0].min(hi[0]);
        b[1][1] = b[1][1].min(hi[1]);
        let idx = |i: i32, j: i32| i as usize * height + j as usize;
        if !insert {
            for j in b[0][1]..=b[1][1] {
                for i in b[0][0]..=b[1][0] {
                    if self.cells[idx(i, j)].kind == CELL_IMPASSABLE {
                        self.set_type(idx(i, j), CELL_CLEAR);
                    }
                }
            }
        }
        for j in b[0][1]..=b[1][1] {
            for i in b[0][0]..=b[1][0] {
                self.cells[idx(i, j)].pinched = false;
                if self.cells[idx(i, j)].kind != CELL_CLEAR {
                    continue;
                }
                let (mut total, mut orthogonal) = (0, 0);
                for k in i - 1..i + 2 {
                    if k < lo[0] || k > hi[0] {
                        continue;
                    }
                    for l in j - 1..j + 2 {
                        if l < lo[1] || l > hi[1] || (k == i && l == j) {
                            continue;
                        }
                        if self.cells[idx(k, l)].kind == CELL_CLEAR {
                            total += 1;
                            if k == i || l == j {
                                orthogonal += 1;
                            }
                        }
                    }
                }
                if orthogonal < 2 || total < 4 {
                    self.cells[idx(i, j)].pinched = true;
                }
            }
        }
        for j in b[0][1]..=b[1][1] {
            for i in b[0][0]..=b[1][0] {
                let c = idx(i, j);
                if self.cells[c].pinched && self.cells[c].kind == CELL_CLEAR {
                    self.set_type(c, CELL_IMPASSABLE);
                    self.cells[c].pinched = false;
                }
            }
        }
        // MARK_BORDER_PINCHED
        for j in b[0][1]..=b[1][1] {
            for i in b[0][0]..=b[1][0] {
                if self.cells[idx(i, j)].kind != CELL_CLEAR {
                    continue;
                }
                let mut adjacent = false;
                'scan: for k in i - 1..i + 2 {
                    if k < lo[0] || k > hi[0] {
                        continue;
                    }
                    for l in j - 1..j + 2 {
                        if l < lo[1] || l > hi[1] || (k == i && l == j) || (k != i && l != j) {
                            continue;
                        }
                        if self.cells[idx(k, l)].kind == CELL_OBSTACLE {
                            adjacent = true;
                            break 'scan;
                        }
                    }
                }
                if adjacent {
                    self.cells[idx(i, j)].pinched = true;
                }
            }
        }
    }
    /// The water polygons the ground cells were classified with.
    pub fn water(&self) -> &crate::pathfinding::Water {
        &self.water
    }
    /// `Pathfinder::forceMapRecalculation` (classifyMap) with new water: every ground
    /// cell is classified again, obstacles stay unpinched obstacles, bridge-covered
    /// cells keep CELL_BRIDGE_IMPASSABLE (the unchanged layers' classifyCells), and
    /// the zones are recalculated.
    pub fn set_water(&mut self, water: crate::pathfinding::Water) -> Result<(), String> {
        use crate::pathfinding::{CELL_BRIDGE_IMPASSABLE, CELL_OBSTACLE, GroundGrid};
        let size = [self.ground / self.height, self.height];
        let cells = &self.cells;
        let classified = GroundGrid::classify(&self.terrain, &water, size, |i| {
            cells[i].kind == CELL_OBSTACLE
        })?;
        for (i, c) in classified.into_iter().enumerate() {
            let cell = &mut self.cells[i];
            if cell.kind != CELL_BRIDGE_IMPASSABLE {
                cell.kind = c & 0xf;
                cell.pinched = c & crate::pathfinding::PINCHED != 0;
            }
        }
        self.static_cells = self.cells[..self.ground]
            .iter()
            .map(|c| c.kind | (c.pinched as u8) << 4)
            .collect();
        self.water = water;
        let (height, hi) = (self.height, self.extent[1]);
        let fence = self.fence_cells();
        self.zones
            .calculate(&mut self.cells, &fence, height, hi, &mut self.layers)
    }
    /// processPathfindQueue's zone recalculation; true means the queue waits a frame.
    pub fn recalculate_zones_if_needed(&mut self, frame: u32) -> Result<bool, String> {
        if self.zones.next_calculate > frame {
            return Ok(false);
        }
        let (height, hi) = (self.height, self.extent[1]);
        let fence = self.fence_cells();
        self.zones
            .calculate(&mut self.cells, &fence, height, hi, &mut self.layers)?;
        Ok(true)
    }
    /// m_nextFrameToCalculateZones.
    pub fn next_zone_calculation(&self) -> u32 {
        self.zones.next_calculate
    }
    /// Cells whose type/pinched state differs from the static classification, as
    /// (cell, obstacle ID, type | pinched << 4).
    pub fn obstacles(&self) -> Vec<([i32; 2], u32, u8)> {
        (0..self.ground)
            .filter_map(|c| {
                let state = self.cells[c].kind | (self.cells[c].pinched as u8) << 4;
                let id = if self.has_info(c) {
                    self.info(c).obstacle
                } else {
                    0
                };
                (state != self.static_cells[c] || id != 0).then(|| {
                    (
                        [(c / self.height) as i32, (c % self.height) as i32],
                        id,
                        state,
                    )
                })
            })
            .collect()
    }
    /// `validMovementTerrain` on the ground layer: obstacle and impassable cells
    /// count as valid (the obstacle is not this test's business).
    pub fn valid_movement_terrain(&self, surfaces_mask: u32, pos: [f32; 3]) -> bool {
        self.valid_movement_terrain_on(LAYER_GROUND, surfaces_mask, pos)
    }
    /// `validMovementTerrain` on the mover's current ground/bridge layer.
    pub fn valid_movement_terrain_on(&self, layer: u8, surfaces_mask: u32, pos: [f32; 3]) -> bool {
        let (x, y) = (floor_int(pos[0] / CELL_SIZE), floor_int(pos[1] / CELL_SIZE));
        let Some(c) = self.get_cell_on(layer, x, y) else {
            return false;
        };
        let kind = self.cells[c].kind;
        if kind == CELL_OBSTACLE || kind == CELL_IMPASSABLE {
            return true;
        }
        surfaces(kind) & surfaces_mask != 0
    }
    /// chooseBestLocomotorForPosition's acceptable surfaces: the cell type's
    /// (a cell off the map counts as clear).
    pub fn surfaces_at(&self, layer: u8, pos: [f32; 3]) -> u32 {
        let (x, y) = (floor_int(pos[0] / CELL_SIZE), floor_int(pos[1] / CELL_SIZE));
        surfaces(
            self.get_cell_on(layer, x, y)
                .map_or(CELL_CLEAR, |c| self.cells[c].kind),
        )
    }
    /// validMovementPosition(pos): REAL_TO_INT truncation, unlike worldToCell.
    pub fn valid_movement_position(&self, crusher: bool, surfaces: u32, pos: [f32; 3]) -> bool {
        self.valid_movement_position_on(crusher, LAYER_GROUND, surfaces, pos)
    }
    /// validMovementPosition(isCrusher, layer, locomotorSet, pos).
    pub fn valid_movement_position_on(
        &self,
        crusher: bool,
        layer: u8,
        surfaces: u32,
        pos: [f32; 3],
    ) -> bool {
        let (x, y) = ((pos[0] / CELL_SIZE) as i32, (pos[1] / CELL_SIZE) as i32);
        self.valid_movement_cell(crusher, surfaces, self.get_cell_on(layer, x, y))
    }
    pub fn radius_and_center(mover: &Mover) -> (i32, bool) {
        let mut diameter = 2.0 * mover.bounding_radius;
        if diameter > CELL_SIZE && diameter < 2.0 * CELL_SIZE {
            diameter = 2.0 * CELL_SIZE;
        }
        let mut radius = floor_int(diameter / CELL_SIZE + 0.3);
        let mut center = false;
        if radius == 0 {
            radius += 1;
        }
        if radius & 1 != 0 {
            center = true;
        }
        radius /= 2;
        if radius > 2 {
            radius = 2;
            center = true;
        }
        (radius, center)
    }
    /// Pathfinder::checkForMovement.
    fn check_for_movement(
        &self,
        ctx: &Ctx,
        cell: [i32; 2],
        radius: i32,
        center: bool,
        consider_transient: bool,
        layer: u8,
    ) -> (bool, MovementInfo) {
        let mut info = MovementInfo::default();
        // The original's five-entry ally array (no allocation per cell).
        let (mut allies, mut known) = ([0u32; 5], 0);
        let (me, units) = (ctx.mover.id, ctx.units);
        let ignore = ctx.mover.ignored_obstacle;
        let above = radius + center as i32;
        for i in cell[0] - radius..cell[0] + above {
            for j in cell[1] - radius..cell[1] + above {
                let Some(c) = self.get_cell_on(layer, i, j) else {
                    return (false, info);
                };
                let flags = self.cells[c].flags;
                let pos_unit = self.pos_unit(c);
                if flags == UNIT_GOAL || flags == UNIT_GOAL_OTHER_MOVING {
                    info.ally_goal = true;
                }
                if flags == NO_UNITS || pos_unit == me || pos_unit == ignore {
                    continue;
                }
                let mut check = false;
                let mut unit = None;
                if flags == UNIT_PRESENT_MOVING || flags == UNIT_GOAL_OTHER_MOVING {
                    unit = units.exists(pos_unit).then_some(pos_unit);
                    if unit.is_some() && units.allies(me, pos_unit) {
                        info.ally_moving = true;
                    }
                    if consider_transient {
                        check = true;
                    }
                }
                if flags == UNIT_PRESENT_FIXED {
                    check = true;
                    unit = units.exists(pos_unit).then_some(pos_unit);
                }
                if check && unit == Some(ignore) {
                    check = false;
                }
                let Some(unit) = unit.filter(|_| check) else {
                    continue;
                };
                // INFANTRY_MOVES_THROUGH_INFANTRY
                if ctx.mover.infantry && units.infantry(unit) {
                    continue;
                }
                if units.allies(me, unit) {
                    if !units.has_ai(unit) {
                        return (false, info);
                    }
                    if !allies[..known].contains(&unit) {
                        info.ally_fixed_count += 1;
                        if known < 5 {
                            allies[known] = unit;
                            known += 1;
                        }
                    }
                } else if !units.can_crush_or_squish(me, unit) {
                    info.enemy_fixed = true;
                }
            }
        }
        (true, info)
    }
    /// `Pathfinder::adjustTargetDestination` for an aircraft that adjusts its
    /// destination (HOVER): spiral out from `dest` to the first cell whose footprint is
    /// on the map and whose center can fire at the victim. `checkDestination` only
    /// tests other aircraft's reserved goal cells for such movers.
    pub fn adjust_aircraft_target_destination(
        &self,
        mover: &Mover,
        query: &AttackQuery,
        dest: &mut [f32; 3],
    ) -> bool {
        let (radius, center) = Self::radius_and_center(mover);
        let mut adjust = *dest;
        if !center {
            adjust[0] += CELL_SIZE / 2.0;
            adjust[1] += CELL_SIZE / 2.0;
        }
        let (cell, overflow) = self.world_to_cell(adjust);
        if overflow {
            return false;
        }
        let check = |i: i32, j: i32, dest: &mut [f32; 3]| {
            let above = radius + center as i32;
            let on_map = (i - radius..i + above)
                .all(|x| (j - radius..j + above).all(|y| self.get_cell(x, y).is_some()));
            let free = (i - radius..i + above).all(|x| {
                (j - radius..j + above).all(|y| {
                    self.get_cell(x, y).is_some_and(|c| {
                        self.aircraft_goals.get(&c).is_none_or(|&id| id == mover.id)
                    })
                })
            });
            if !on_map || !free {
                return false;
            }
            let goal = self.adjust_coord_to_cell(i, j, center, LAYER_GROUND);
            if query.goal_within_range(goal) {
                *dest = goal;
                return true;
            }
            false
        };
        let (mut i, mut j) = (cell[0], cell[1]);
        if check(i, j, dest) {
            return true;
        }
        let mut limit = 400;
        let mut delta = 1;
        while limit > 0 {
            for _ in 0..delta {
                i += 1;
                limit -= 1;
                if check(i, j, dest) {
                    return true;
                }
            }
            for _ in 0..delta {
                j += 1;
                limit -= 1;
                if check(i, j, dest) {
                    return true;
                }
            }
            delta += 1;
            for _ in 0..delta {
                i -= 1;
                limit -= 1;
                if check(i, j, dest) {
                    return true;
                }
            }
            for _ in 0..delta {
                j -= 1;
                limit -= 1;
                if check(i, j, dest) {
                    return true;
                }
            }
            delta += 1;
        }
        false
    }
    /// Pathfinder::adjustToLandingDestination/checkForLanding on the destination's
    /// layer (`getLayerForDestination`).
    pub fn adjust_landing_destination(
        &self,
        mover: &Mover,
        position: [f32; 3],
        dest: &mut [f32; 3],
    ) -> bool {
        let (radius, center) = Self::radius_and_center(mover);
        if self.world_to_cell(*dest).1 && self.world_to_cell(position).1 {
            return true;
        }
        let mut adjusted = *dest;
        if !center {
            adjusted[0] += CELL_SIZE * 0.5;
            adjusted[1] += CELL_SIZE * 0.5;
        }
        let ([mut x, mut y], _) = self.world_to_cell(adjusted);
        let layer = self.layer_for_destination(*dest);
        let check = |x, y, dest: &mut [f32; 3]| {
            let Some(c) = self.get_cell_on(layer, x, y) else {
                return false;
            };
            if matches!(
                self.cells[c].kind,
                CELL_CLIFF | CELL_WATER | CELL_IMPASSABLE
            ) {
                return false;
            }
            let cell_layer = self.cells[c].layer;
            let above = radius + center as i32;
            for i in x - radius..x + above {
                for j in y - radius..y + above {
                    let Some(c) = self.get_cell_on(layer, i, j) else {
                        return false;
                    };
                    if self.cells[c].kind == CELL_OBSTACLE {
                        if self.is_obstacle_present(c, 0) {
                            continue;
                        }
                        return false;
                    }
                    if matches!(self.cells[c].kind, CELL_IMPASSABLE | CELL_BRIDGE_IMPASSABLE) {
                        return false;
                    }
                    if self.cells[c].flags != NO_UNITS && self.goal_unit(c) != 0 {
                        return false;
                    }
                }
            }
            *dest = self.adjust_coord_to_cell(x, y, center, cell_layer);
            true
        };
        if check(x, y, dest) {
            return true;
        }
        let (mut limit, mut delta) = (400, 1);
        while limit > 0 {
            for (dx, dy, count) in [
                (1, 0, delta),
                (0, 1, delta),
                (-1, 0, delta + 1),
                (0, -1, delta + 1),
            ] {
                for _ in 0..count {
                    x += dx;
                    y += dy;
                    limit -= 1;
                    if check(x, y, dest) {
                        return true;
                    }
                }
            }
            delta += 2;
        }
        false
    }
    fn check_destination(
        &self,
        ctx: &Ctx,
        cell: [i32; 2],
        layer: u8,
        radius: i32,
        center: bool,
    ) -> bool {
        let (me, units) = (ctx.mover.id, ctx.units);
        let ignore = ctx.mover.ignored_obstacle;
        let above = radius + center as i32;
        for i in cell[0] - radius..cell[0] + above {
            for j in cell[1] - radius..cell[1] + above {
                let Some(c) = self.get_cell_on(layer, i, j) else {
                    return false;
                };
                if ctx.mover.adjusts_aircraft_destination {
                    if self.aircraft_goals.get(&c).is_some_and(|&id| id != me) {
                        return false;
                    }
                    continue;
                }
                if self.cells[c].kind == CELL_OBSTACLE {
                    if self.is_obstacle_present(c, ignore) {
                        continue;
                    }
                    return false;
                }
                if matches!(self.cells[c].kind, CELL_IMPASSABLE | CELL_BRIDGE_IMPASSABLE) {
                    return false;
                }
                let flags = self.cells[c].flags;
                if flags == NO_UNITS {
                    continue;
                }
                let goal = self.goal_unit(c);
                if goal == me || goal == ignore {
                    continue;
                }
                if goal != 0 && units.exists(goal) {
                    if units.allies(me, goal) {
                        return false;
                    }
                    if flags == UNIT_PRESENT_FIXED && !units.can_crush_or_squish(me, goal) {
                        return false;
                    }
                }
            }
        }
        true
    }

    // ---- unit goal/position occupancy --------------------------------------
    fn occupy_cell(mover: &Mover, pos: [f32; 3]) -> [i32; 2] {
        let (_, center) = Self::radius_and_center(mover);
        if center {
            [floor_int(pos[0] / CELL_SIZE), floor_int(pos[1] / CELL_SIZE)]
        } else {
            [
                floor_int(0.5 + pos[0] / CELL_SIZE),
                floor_int(0.5 + pos[1] / CELL_SIZE),
            ]
        }
    }
    /// Pathfinder::updateGoal for a ground mover.
    pub fn update_goal(&mut self, mover: &Mover, pos: [f32; 3], layer: u8) {
        if mover.airborne {
            self.remove_goal(mover);
            if !mover.adjusts_aircraft_destination {
                return;
            }
            let (radius, center) = Self::radius_and_center(mover);
            let above = radius + center as i32;
            let new = Self::occupy_cell(mover, pos);
            self.units.entry(mover.id).or_default().goal = new;
            for i in new[0] - radius..new[0] + above {
                for j in new[1] - radius..new[1] + above {
                    if let Some(c) = self.get_cell(i, j) {
                        self.aircraft_goals.insert(c, mover.id);
                    }
                }
            }
            return;
        }
        let unit = self.unit_cells(mover.id);
        let layer_changed = unit.destination_layer != layer;
        // A goal on a bridge end also claims the ground cells it overlaps.
        let do_layer = layer != LAYER_GROUND;
        let do_ground = !do_layer || self.interacts_with_bridge_end(mover, unit.position, layer);
        let (radius, center) = Self::radius_and_center(mover);
        let above = radius + center as i32;
        let new = Self::occupy_cell(mover, pos);
        if !layer_changed && new == unit.goal {
            return;
        }
        self.remove_goal(mover);
        let u = self.units.entry(mover.id).or_default();
        u.destination_layer = layer;
        u.goal = new;
        for i in new[0] - radius..new[0] + above {
            for j in new[1] - radius..new[1] + above {
                if do_layer && let Some(c) = self.get_cell_on(layer, i, j) {
                    self.set_goal_unit(c, mover.id, [i, j]);
                }
                if do_ground && let Some(c) = self.get_cell(i, j) {
                    self.set_goal_unit(c, mover.id, [i, j]);
                }
            }
        }
    }
    /// TerrainLogic::objectInteractsWithBridgeEnd.
    fn interacts_with_bridge_end(&self, mover: &Mover, pos: [f32; 3], layer: u8) -> bool {
        let Some(b) = self.terrain.bridge_on_layer(layer) else {
            return false;
        };
        let r = mover.minor_radius + CELL_SIZE / 2.0;
        let bounds = ([pos[0] - r, pos[1] - r], [pos[0] + r, pos[1] + r]);
        b.cell_on_end(&bounds)
            && (pos[2] - b.height([pos[0], pos[1]]).0).abs() <= crate::bridge::LAYER_Z_CLOSE_ENOUGH
    }
    /// Pathfinder::updateLayer: a bridge layer only while the object is on it.
    pub fn update_layer(&self, mover: &Mover, pos: [f32; 3], layer: u8) -> u8 {
        // objectInteractsWithBridgeLayer: an object already on the wall stays on it.
        let on_wall = layer == LAYER_WALL && mover.layer == LAYER_WALL;
        // considerBridgeHealth: a rubble bridge carries nothing.
        let rubble = self.layers.iter().any(|l| l.layer == layer && l.destroyed);
        if layer != LAYER_GROUND
            && !on_wall
            && (rubble
                || !self
                    .terrain
                    .interacts_with_bridge_layer(pos, mover.minor_radius, layer))
        {
            return LAYER_GROUND;
        }
        layer
    }
    /// Pathfinder::changeBridgeState -> PathfindLayer::setDestroyed: the layer's
    /// cells are classified again; a destroyed layer then disconnects the ground
    /// cells that entered it and makes all of its cells BRIDGE_IMPASSABLE. The zones
    /// are recalculated with the next zone update.
    pub fn change_bridge_state(&mut self, layer: u8, repaired: bool, frame: u32) {
        let Some(k) = self.layers.iter().position(|l| l.layer == layer) else {
            return;
        };
        if self.layers[k].destroyed == !repaired {
            return;
        }
        self.layers[k].destroyed = !repaired;
        let terrain = self.terrain.clone();
        let Some(bridge) = terrain.bridges().iter().find(|b| b.layer == layer) else {
            return;
        };
        let l = self.layers[k].clone();
        let height = self.height;
        for i in 0..l.size[0] {
            for j in 0..l.size[1] {
                let c = l.base + (i * l.size[1] + j) as usize;
                self.cells[c].connect = LAYER_INVALID;
                self.cells[c].layer = layer;
                let (x, y) = (i + l.origin[0], j + l.origin[1]);
                Self::classify_layer_cell(&terrain, &mut self.cells, height, bridge, x, y, c);
            }
        }
        if l.destroyed {
            for i in 0..l.size[0] {
                for j in 0..l.size[1] {
                    let c = l.base + (i * l.size[1] + j) as usize;
                    if self.cells[c].connect == LAYER_GROUND {
                        let ground =
                            (i + l.origin[0]) as usize * height + (j + l.origin[1]) as usize;
                        self.cells[ground].connect = LAYER_INVALID;
                    }
                    self.cells[c].kind = CELL_BRIDGE_IMPASSABLE;
                }
            }
        }
        self.zones.mark_dirty(frame);
    }
    /// classifyWallCells after a wall piece is removed: the wall layer's cells take
    /// the terrain's new wall classification.
    pub fn reclassify_wall(&mut self, terrain: Arc<Terrain>) {
        self.terrain = terrain;
        let Some(wall) = self.terrain.wall() else {
            return;
        };
        let Some(l) = self.layers.iter().find(|l| l.layer == LAYER_WALL) else {
            return;
        };
        for (k, &kind) in wall.cells.iter().enumerate() {
            self.cells[l.base + k].kind = kind;
        }
    }
    /// Pathfinder::removeGoal.
    pub fn remove_goal(&mut self, mover: &Mover) {
        self.aircraft_goals.retain(|_, id| *id != mover.id);
        let goal = self.unit_cells(mover.id).goal;
        let (mut radius, center) = Self::radius_and_center(mover);
        if radius == 0 {
            radius += 1;
        }
        let above = radius + center as i32;
        if goal == [-1, -1] {
            return;
        }
        let layer = self.unit_cells(mover.id).destination_layer;
        self.units.entry(mover.id).or_default().goal = [-1, -1];
        if goal[0] >= 0 && goal[1] >= 0 {
            for i in goal[0] - radius..goal[0] + above {
                for j in goal[1] - radius..goal[1] + above {
                    if let Some(c) = self.get_cell(i, j)
                        && self.goal_unit(c) == mover.id
                    {
                        self.set_goal_unit(c, 0, [i, j]);
                    }
                    if layer != LAYER_GROUND
                        && let Some(c) = self.get_cell_on(layer, i, j)
                        && self.goal_unit(c) == mover.id
                    {
                        self.set_goal_unit(c, 0, [i, j]);
                    }
                }
            }
        }
    }
    /// Pathfinder::updatePos for a ground mover: on a bridge layer, the layer's cells
    /// (and the ground too where it touches a bridge end).
    pub fn update_pos(&mut self, mover: &Mover, pos: [f32; 3]) {
        if mover.airborne {
            return;
        }
        let layer = mover.layer;
        let unit = self.units.entry(mover.id).or_default();
        unit.position = pos;
        unit.layer = layer;
        let current = unit.current;
        let do_layer = layer != LAYER_GROUND;
        let do_ground = !do_layer || self.interacts_with_bridge_end(mover, pos, layer);
        let (radius, center) = Self::radius_and_center(mover);
        let above = radius + center as i32;
        let new = Self::occupy_cell(mover, pos);
        if new == current {
            return;
        }
        self.units.entry(mover.id).or_default().current = new;
        if current[0] >= 0 && current[1] >= 0 {
            self.clear_pos(mover.id, current, radius, above, layer);
        }
        for i in new[0] - radius..new[0] + above {
            for j in new[1] - radius..new[1] + above {
                if do_layer && let Some(c) = self.get_cell_on(layer, i, j) {
                    self.set_pos_unit(c, mover.id, [i, j]);
                }
                if do_ground && let Some(c) = self.get_cell(i, j) {
                    self.set_pos_unit(c, mover.id, [i, j]);
                }
            }
        }
    }
    /// updatePos/removePos: clear the unit from `layer`'s cells and the ground's.
    fn clear_pos(&mut self, id: u32, cell: [i32; 2], radius: i32, above: i32, layer: u8) {
        for i in cell[0] - radius..cell[0] + above {
            for j in cell[1] - radius..cell[1] + above {
                for c in [self.get_cell_on(layer, i, j), self.get_cell(i, j)]
                    .into_iter()
                    .flatten()
                {
                    if self.pos_unit(c) == id {
                        self.set_pos_unit(c, 0, [i, j]);
                    }
                }
            }
        }
    }
    /// Pathfinder::removePos.
    pub fn remove_pos(&mut self, mover: &Mover) {
        let unit = self.unit_cells(mover.id);
        let (radius, center) = Self::radius_and_center(mover);
        let above = radius + center as i32;
        self.units.entry(mover.id).or_default().current = [-1, -1];
        if unit.current[0] >= 0 && unit.current[1] >= 0 {
            self.clear_pos(mover.id, unit.current, radius, above, unit.layer);
        }
    }
    /// Pathfinder::goalPosition.
    pub fn goal_position(&self, mover: &Mover) -> Option<[f32; 3]> {
        let (_, center) = Self::radius_and_center(mover);
        let cell = self.unit_cells(mover.id).goal;
        if cell[0] < 0 || cell[1] < 0 {
            return None;
        }
        Some(self.adjust_coord_to_cell(cell[0], cell[1], center, LAYER_GROUND))
    }
    /// Pathfinder::snapPosition.
    pub fn snap_position(&self, mover: &Mover, pos: [f32; 3]) -> [f32; 3] {
        let (_, center) = Self::radius_and_center(mover);
        let mut adjust = pos;
        if !center {
            adjust[0] += CELL_SIZE / 2.0;
            adjust[1] += CELL_SIZE / 2.0;
        }
        let (cell, _) = self.world_to_cell(adjust);
        self.adjust_coord_to_cell(cell[0], cell[1], center, LAYER_GROUND)
    }
    /// Pathfinder::snapClosestGoalPosition.
    pub fn snap_closest_goal_position(
        &self,
        mover: &Mover,
        units: &dyn Units,
        pos: [f32; 3],
    ) -> [f32; 3] {
        let ctx = Ctx {
            mover,
            units,
            position: [0.0; 3],
        };
        let (radius, center) = Self::radius_and_center(mover);
        let mut adjust = pos;
        if !center {
            adjust[0] += CELL_SIZE / 2.0;
            adjust[1] += CELL_SIZE / 2.0;
        }
        let (cell, _) = self.world_to_cell(adjust);
        let snapped = self.adjust_coord_to_cell(cell[0], cell[1], center, LAYER_GROUND);
        if self.check_destination(&ctx, cell, LAYER_GROUND, radius, center) {
            return snapped;
        }
        let around = |f: &dyn Fn(i32, i32) -> bool| {
            for i in cell[0] - 1..cell[0] + 2 {
                for j in cell[1] - 1..cell[1] + 2 {
                    if f(i, j) {
                        return Some(self.adjust_coord_to_cell(i, j, center, LAYER_GROUND));
                    }
                }
            }
            None
        };
        if let Some(p) =
            around(&|i, j| self.check_destination(&ctx, [i, j], LAYER_GROUND, radius, center))
        {
            return p;
        }
        if radius == 0 {
            let goal = |i, j| {
                self.get_cell(i, j).is_some_and(|c| {
                    matches!(self.goal_unit(c), 0) || self.goal_unit(c) == mover.id
                })
            };
            if let Some(p) = around(&goal) {
                return p;
            }
            let fixed = |i, j| {
                self.get_cell(i, j)
                    .is_some_and(|c| self.cells[c].flags != UNIT_PRESENT_FIXED)
            };
            if let Some(p) = around(&fixed) {
                return p;
            }
        }
        snapped
    }

    // ---- destination adjustment and path cost -----------------------------
    /// Pathfinder::checkForAdjust. `dest` is None for tightenPath's first,
    /// never-written position.
    #[allow(clippy::too_many_arguments)] // mirrors the original signature
    fn check_for_adjust(
        &mut self,
        ctx: &Ctx,
        human: bool,
        cell: [i32; 2],
        layer: u8,
        radius: i32,
        center: bool,
        dest: Option<[f32; 3]>,
        group_dest: Option<[f32; 3]>,
    ) -> Option<[f32; 3]> {
        let c = self.get_cell_on(layer, cell[0], cell[1])?;
        if self.cells[c].kind == CELL_CLIFF {
            return None;
        }
        if human {
            let [lo, hi] = self.logical_extent;
            if cell[0] < lo[0] || cell[1] < lo[1] || cell[0] > hi[0] || cell[1] > hi[1] {
                return None;
            }
        }
        if !self.check_destination(ctx, cell, layer, radius, center) {
            return None;
        }
        let cell_layer = self.cells[c].layer;
        let mut adjust = self.adjust_coord_to_cell(cell[0], cell[1], center, cell_layer);
        let surfaces = ctx.mover.surfaces;
        let mut adjusted =
            ctx.mover.aircraft || self.quick_does_path_exist(surfaces, ctx.position, adjust);
        if !adjusted {
            let dest = dest?;
            if !self.quick_does_path_exist(surfaces, ctx.position, dest)
                && self.quick_does_path_exist(surfaces, dest, adjust)
            {
                adjusted = true;
            }
        }
        if !adjusted {
            return None;
        }
        if let Some(g) = group_dest {
            self.tighten_path(ctx, &mut adjust, g);
            let cost = self.check_path_cost(ctx, g, adjust);
            let dx = ((g[0] - adjust[0]) as i32).abs();
            let dy = ((g[1] - adjust[1]) as i32).abs();
            if 1.4 * ((dx + dy) as f32) < cost as f32 {
                return None;
            }
        }
        Some(adjust)
    }
    /// Pathfinder::adjustDestination for a ground, non-projectile mover.
    pub fn adjust_destination(
        &mut self,
        mover: &Mover,
        units: &dyn Units,
        position: [f32; 3],
        dest: &mut [f32; 3],
        group_dest: Option<[f32; 3]>,
    ) -> bool {
        let ctx = Ctx {
            mover,
            units,
            position,
        };
        let human = mover.human;
        let (radius, center) = Self::radius_and_center(mover);
        let mut adjust = *dest;
        if !center {
            adjust[0] += CELL_SIZE / 2.0;
            adjust[1] += CELL_SIZE / 2.0;
        }
        let (cell, _) = self.world_to_cell(adjust);
        let layer = self.layer_for_destination(group_dest.unwrap_or(*dest));
        let try_cell = |pf: &mut Self, i: i32, j: i32, dest: &mut [f32; 3]| {
            if let Some(p) = pf.check_for_adjust(
                &ctx,
                human,
                [i, j],
                layer,
                radius,
                center,
                Some(*dest),
                group_dest,
            ) {
                *dest = p;
                true
            } else {
                false
            }
        };
        let (mut i, mut j) = (cell[0], cell[1]);
        if try_cell(self, i, j, dest) {
            return true;
        }
        let mut limit = 400;
        let mut delta = 1;
        while limit > 0 {
            for (di, dj, grow) in [(1, 0, false), (0, 1, true), (-1, 0, false), (0, -1, true)] {
                for _ in 0..delta {
                    i += di;
                    j += dj;
                    limit -= 1;
                    if try_cell(self, i, j, dest) {
                        return true;
                    }
                }
                if grow {
                    delta += 1;
                }
            }
        }
        if group_dest.is_some() {
            return self.adjust_destination(mover, units, position, dest, None);
        }
        false
    }
    /// Pathfinder::checkForPossible: a passable cell in `from_zone` moves `dest` to it.
    #[allow(clippy::too_many_arguments)]
    fn check_for_possible(
        &self,
        crusher: bool,
        from_zone: u16,
        center: bool,
        surfaces: u32,
        cell: [i32; 2],
        layer: u8,
        dest: &mut [f32; 3],
        starting_in_obstacle: bool,
    ) -> bool {
        let Some(c) = self.get_cell_on(layer, cell[0], cell[1]) else {
            return false;
        };
        // IS_IMPASSABLE.
        if matches!(
            self.cells[c].kind,
            CELL_IMPASSABLE | CELL_OBSTACLE | CELL_BRIDGE_IMPASSABLE
        ) {
            return false;
        }
        let mut zone = self
            .zones
            .effective_zone(surfaces, crusher, self.cells[c].zone);
        if starting_in_obstacle {
            zone = self.zones.effective_terrain_zone(zone);
        }
        if from_zone != zone {
            return false;
        }
        *dest = self.adjust_coord_to_cell(cell[0], cell[1], center, layer);
        true
    }
    /// Pathfinder::adjustToPossibleDestination for a ground mover. As in the original,
    /// a goal cell in the start zone that passes checkDestination leaves `dest`
    /// unchanged, and `dest` keeps the last zone-matching spiral cell on failure.
    pub fn adjust_to_possible_destination(
        &mut self,
        mover: &Mover,
        units: &dyn Units,
        position: [f32; 3],
        dest: &mut [f32; 3],
    ) -> bool {
        let ctx = Ctx {
            mover,
            units,
            position,
        };
        let (radius, center) = Self::radius_and_center(mover);
        let mut adjust = *dest;
        if !center {
            adjust[0] += CELL_SIZE / 2.0;
            adjust[1] += CELL_SIZE / 2.0;
        }
        let (goal, outside) = self.world_to_cell(adjust);
        if outside {
            return false;
        }
        let (surfaces, crusher) = (mover.surfaces, mover.crusher);
        let destination_layer = self.terrain.layer_for_destination(*dest);
        let parent = self.get_clipped_cell_on(mover.layer, position);
        let mut zone1 = self
            .zones
            .effective_zone(surfaces, crusher, self.cells[parent].zone);
        let obstacle = self.cells[parent].kind == CELL_OBSTACLE;
        if obstacle {
            zone1 = self.zones.effective_zone(
                surfaces,
                crusher,
                self.zones.effective_terrain_zone(zone1),
            );
        }
        let g = self
            .get_cell_on(destination_layer, goal[0], goal[1])
            .unwrap();
        let zone2 = self
            .zones
            .effective_zone(surfaces, crusher, self.cells[g].zone);
        if zone1 == zone2 && self.check_destination(&ctx, goal, destination_layer, radius, center) {
            return true;
        }
        let (mut i, mut j) = (goal[0], goal[1]);
        let mut limit = 400;
        let mut delta = 1;
        while limit > 0 {
            for (di, dj, grow) in [(1, 0, false), (0, 1, true), (-1, 0, false), (0, -1, true)] {
                for _ in 0..delta {
                    i += di;
                    j += dj;
                    limit -= 1;
                    if self.check_for_possible(
                        crusher,
                        zone1,
                        center,
                        surfaces,
                        [i, j],
                        destination_layer,
                        dest,
                        obstacle,
                    ) && self.check_destination(&ctx, [i, j], destination_layer, radius, center)
                    {
                        return true;
                    }
                }
                if grow {
                    delta += 1;
                }
            }
        }
        false
    }
    /// Pathfinder::tightenPath.
    fn tighten_path(&mut self, ctx: &Ctx, from: &mut [f32; 3], to: [f32; 3]) {
        let (radius, center) = Self::radius_and_center(ctx.mover);
        let (s, _) = self.world_to_cell(*from);
        let (e, _) = self.world_to_cell(to);
        // tightenPathCallback passes its uninitialized local `pos` as the destination;
        // as compiled that slot holds the last destination a call wrote, so a cell
        // before the first success is rejected.
        let mut found = None;
        let layer = self.layer_for_destination(*from);
        self.iterate_cells_along_line(s, e, layer, |pf, prev, to, x, y| {
            if prev.is_none() {
                return 0;
            }
            let to_layer = pf.cells[to].layer;
            if let Some(p) =
                pf.check_for_adjust(ctx, true, [x, y], to_layer, radius, center, found, None)
            {
                found = Some(p);
            }
            0
        });
        if let Some(p) = found {
            *from = p;
        }
    }
    /// Pathfinder::checkPathCost.
    fn check_path_cost(&mut self, ctx: &Ctx, from: [f32; 3], raw_to: [f32; 3]) -> i32 {
        const MAX_COST: i32 = 0x7fff0000;
        const MAX_CELL_COUNT: i32 = 500;
        let crusher = ctx.mover.crusher;
        let surfaces = ctx.mover.surfaces;
        let mut cell_count = 0;
        let goal_layer = self.terrain.layer_for_destination(raw_to);
        let goal = self.get_clipped_cell_on(goal_layer, raw_to);
        let (start, _) = self.world_to_cell(from);
        let from_layer = self.terrain.layer_for_destination(from);
        let Some(mut parent) = self.get_cell_on_at(from_layer, from) else {
            return MAX_COST;
        };
        let (pos2d, _) = self.world_to_cell(raw_to);
        if !self.allocate_info(goal, pos2d) {
            return MAX_COST;
        }
        if parent != goal && !self.allocate_info(parent, start) {
            self.release_info(goal);
            return MAX_COST;
        }
        if !self.valid_movement_cell(crusher, surfaces, Some(parent)) {
            self.release_info(parent);
            self.release_info(goal);
            return MAX_COST;
        }
        self.start_pathfind(parent, goal);
        self.open = parent as u32;
        self.closed = NONE;
        while self.open != NONE {
            parent = self.open as usize;
            self.open = self.remove_from_open_list(parent, self.open);
            self.closed = self.put_on_closed_list(parent, self.closed);
            if parent == goal {
                let cost = self.info(parent).total_cost as i32;
                self.tunneling = false;
                self.clean_open_and_closed_lists();
                return cost;
            }
            if cell_count > MAX_CELL_COUNT {
                continue;
            }
            self.check_change_layers(parent);
            let mut flags = [false; 8];
            let (px, py) = (self.x_index(parent), self.y_index(parent));
            let layer = self.cells[parent].layer;
            for i in 0..8 {
                flags[i] = false;
                let coord = [px + DELTA[i][0], py + DELTA[i][1]];
                let Some(new) = self.get_cell_on(layer, coord[0], coord[1]) else {
                    continue;
                };
                let on_list = self.on_list(new);
                if i >= 4 && !flags[ADJACENT[i - 4]] && !flags[ADJACENT[i - 3]] {
                    continue;
                }
                if !self.valid_movement_cell(crusher, surfaces, Some(new)) {
                    continue;
                }
                flags[i] = true;
                if !self.allocate_info(new, coord) {
                    // The original returns without releasing its lists.
                    return cell_count;
                }
                cell_count += 1;
                let new_cost = self.cost_so_far(new, parent);
                self.info_mut(new).blocked_by_ally = false;
                if on_list && self.cost_so_far_value(new) <= new_cost {
                    continue;
                }
                self.set_parent(new, parent);
                self.set_cost_so_far(new, new_cost);
                let remaining = self.cost_to_goal(new, goal);
                let total = self.cost_so_far_value(new) + remaining;
                self.set_total_cost(new, total);
                if self.closed(new) {
                    self.closed = self.remove_from_closed_list(new, self.closed);
                }
                if self.open(new) {
                    self.open = self.remove_from_open_list(new, self.open);
                }
                self.open = self.put_on_sorted_open_list(new, self.open);
            }
        }
        self.tunneling = false;
        if self.has_info(goal) && !self.closed(goal) && !self.open(goal) {
            self.release_info(goal);
        }
        self.clean_open_and_closed_lists();
        MAX_COST
    }

    // ---- line iteration ---------------------------------------------------
    /// The `to` cells iterateCellsAlongLine visits (they do not depend on the callback).
    fn line_steps(&self, start: [i32; 2], end: [i32; 2]) -> Vec<usize> {
        let dx = (end[0] - start[0]).abs();
        let dy = (end[1] - start[1]).abs();
        let (mut x, mut y) = (start[0], start[1]);
        let (mut xinc1, mut xinc2) = if end[0] >= start[0] { (1, 1) } else { (-1, -1) };
        let (mut yinc1, mut yinc2) = if end[1] >= start[1] { (1, 1) } else { (-1, -1) };
        let (den, mut num, numadd, pixels);
        if dx >= dy {
            (xinc1, yinc2, den, num, numadd, pixels) = (0, 0, dx, dx / 2, dy, dx);
        } else {
            (xinc2, yinc1, den, num, numadd, pixels) = (0, 0, dy, dy / 2, dx, dy);
        }
        let mut out = vec![];
        for _ in 0..=pixels {
            let Some(to) = self.get_cell(x, y) else {
                return out;
            };
            out.push(to);
            num += numadd;
            if num >= den {
                num -= den;
                x += xinc1;
                y += yinc1;
                let Some(to) = self.get_cell(x, y) else {
                    return out;
                };
                out.push(to);
            }
            x += xinc2;
            y += yinc2;
        }
        out
    }
    /// Pathfinder::getAircraftPath: a straight path from the object (at the
    /// destination's height) that jogs around KINDOF_AIRCRAFT_PATH_AROUND buildings
    /// crossing it, up to 20 segment checks; a WINGS flyer's destination is first
    /// moved off a tall building within 100 of it (`circleClipsTallBuilding`). The
    /// mover's `not_path_around` building is ignored.
    pub fn aircraft_path(
        &mut self,
        units: &dyn Units,
        mover: &Mover,
        from: [f32; 3],
        to: [f32; 3],
    ) -> Path {
        let avoid = mover.not_path_around;
        let mut destination = to;
        if mover.wings {
            const RADIUS: f32 = 100.0;
            if let Some(tall) = units.closest_path_around(to, RADIUS)
                && let Some((center, bounding)) = units.path_around(tall)
            {
                let radius = bounding + 2.0 * CELL_SIZE;
                destination = normal_radial_offset(from, to, center, RADIUS + radius);
                if let Some(other) = units.closest_path_around(destination, RADIUS)
                    && other != tall
                    && let Some((center, bounding)) = units.path_around(other)
                {
                    let radius = bounding + 2.0 * CELL_SIZE;
                    destination = normal_radial_offset(from, destination, center, RADIUS + radius);
                }
            }
        }
        let mut path = Path::default();
        path.prepend(destination, LAYER_GROUND);
        path.prepend([from[0], from[1], to[2]], LAYER_GROUND);
        let mut limit = 20;
        let mut cur = 0;
        while cur + 1 < path.nodes.len() {
            if let Some(inserts) =
                self.segment_intersects_tall_building(units, &mut path, cur, avoid)
            {
                for (k, pos) in inserts.into_iter().enumerate() {
                    path.nodes.insert(
                        cur + 1 + k,
                        PathNode {
                            pos,
                            layer: LAYER_GROUND,
                            can_optimize: false,
                            next_optimized: None,
                            next_optimized_dist: 0.0,
                            next_optimized_dir: [0.0; 2],
                        },
                    );
                }
                // Continue from the middle jog point; its next is the last one.
                cur += 2;
            }
            cur += 1;
            limit -= 1;
            if limit < 0 {
                break;
            }
        }
        for node in 0..path.nodes.len().saturating_sub(1) {
            path.set_next_optimized(node, Some(node + 1));
        }
        path.optimized = true;
        path
    }
    /// Pathfinder::segmentIntersectsTallBuilding: the three jog points around the
    /// first KINDOF_AIRCRAFT_PATH_AROUND obstacle cell on the segment from node `cur`
    /// to the next. A segment ending inside the building's radius (bounding circle
    /// plus two cells, with 2% slack) first moves its end node to the radius and is
    /// checked again; a start inside it is moved out for the jog computation only.
    fn segment_intersects_tall_building(
        &mut self,
        units: &dyn Units,
        path: &mut Path,
        cur: usize,
        ignore: u32,
    ) -> Option<[[f32; 3]; 3]> {
        let mut from = path.nodes[cur].pos;
        let mut to = path.nodes[cur + 1].pos;
        let mut building = None;
        for _ in 0..2 {
            let (s, _) = self.world_to_cell(from);
            let (e, _) = self.world_to_cell(to);
            let ret = self.iterate_cells_along_line(s, e, LAYER_GROUND, |pf, _, cell, _, _| {
                if pf.cells[cell].kind != CELL_OBSTACLE || !pf.has_info(cell) {
                    return 0;
                }
                let obstacle = pf.info(cell).obstacle;
                if obstacle == ignore || units.path_around(obstacle).is_none() {
                    return 0;
                }
                building = Some(obstacle);
                1
            });
            let Some((center, bounding)) = building
                .filter(|_| ret != 0)
                .and_then(|b| units.path_around(b))
            else {
                continue;
            };
            let radius = bounding + 2.0 * CELL_SIZE;
            let push_out = |p: [f32; 3]| -> Option<[f32; 3]> {
                let mut delta = [p[0] - center[0], p[1] - center[1]];
                let length = (delta[0] * delta[0] + delta[1] * delta[1]).sqrt();
                if length > radius * 0.98 {
                    return None;
                }
                if length < 0.1 {
                    delta[0] = 1.0;
                }
                let length = (delta[0] * delta[0] + delta[1] * delta[1]).sqrt();
                if length != 0.0 {
                    delta = [delta[0] / length, delta[1] / length];
                }
                Some([
                    center[0] + delta[0] * radius,
                    center[1] + delta[1] * radius,
                    p[2],
                ])
            };
            if let Some(moved) = push_out(to) {
                to = moved;
                path.nodes[cur + 1].pos = to;
                continue;
            }
            if let Some(moved) = push_out(from) {
                from = moved;
            }
            let second = normal_radial_offset(from, to, center, radius);
            let first = normal_radial_offset(from, second, center, radius);
            let third = normal_radial_offset(second, to, center, radius);
            return Some([first, second, third]);
        }
        None
    }
    fn iterate_cells_along_line(
        &mut self,
        start: [i32; 2],
        end: [i32; 2],
        layer: u8,
        mut proc: impl FnMut(&mut Self, Option<usize>, usize, i32, i32) -> i32,
    ) -> i32 {
        let dx = (end[0] - start[0]).abs();
        let dy = (end[1] - start[1]).abs();
        let (mut x, mut y) = (start[0], start[1]);
        let (mut xinc1, mut xinc2) = if end[0] >= start[0] { (1, 1) } else { (-1, -1) };
        let (mut yinc1, mut yinc2) = if end[1] >= start[1] { (1, 1) } else { (-1, -1) };
        let (den, mut num, numadd, pixels);
        if dx >= dy {
            xinc1 = 0;
            yinc2 = 0;
            den = dx;
            num = dx / 2;
            numadd = dy;
            pixels = dx;
        } else {
            xinc2 = 0;
            yinc1 = 0;
            den = dy;
            num = dy / 2;
            numadd = dx;
            pixels = dy;
        }
        let mut from = None;
        for _ in 0..=pixels {
            let Some(mut to) = self.get_cell_on(layer, x, y) else {
                return 0;
            };
            let r = proc(self, from, to, x, y);
            if r != 0 {
                return r;
            }
            num += numadd;
            if num >= den {
                num -= den;
                x += xinc1;
                y += yinc1;
                from = Some(to);
                let Some(t) = self.get_cell_on(layer, x, y) else {
                    return 0;
                };
                to = t;
                let r = proc(self, from, to, x, y);
                if r != 0 {
                    return r;
                }
            }
            x += xinc2;
            y += yinc2;
            from = Some(to);
        }
        0
    }
    #[allow(clippy::too_many_arguments)] // mirrors the original signature
    fn line_passable(
        &mut self,
        ctx: &Ctx,
        layer: u8,
        start: [f32; 3],
        end: [f32; 3],
        blocked: bool,
        allow_pinched: bool,
    ) -> bool {
        let (radius, center) = Self::radius_and_center(ctx.mover);
        let (s, _) = self.world_to_cell(start);
        let (e, _) = self.world_to_cell(end);
        let mover = ctx.mover;
        self.iterate_cells_along_line(s, e, layer, |pf, from, to, x, y| {
            let to_layer = pf.cells[to].layer;
            let (ok, info) = pf.check_for_movement(ctx, [x, y], radius, center, blocked, to_layer);
            if !ok || info.ally_fixed_count != 0 || info.enemy_fixed {
                return 1;
            }
            if !allow_pinched && pf.cells[to].pinched {
                return 1;
            }
            // A clear cell continuing along the same bridge layer is passable.
            if let Some(from) = from
                && to_layer != LAYER_GROUND
                && pf.cells[from].layer == to_layer
                && pf.cells[to].kind == CELL_CLEAR
            {
                return 0;
            }
            if !pf.valid_movement_cell(mover.crusher, mover.surfaces, Some(to)) {
                return 1;
            }
            0
        }) == 0
    }
    /// Pathfinder::isLinePassable on the mover's layer.
    pub fn is_line_passable(
        &mut self,
        mover: &Mover,
        units: &dyn Units,
        start: [f32; 3],
        end: [f32; 3],
        blocked: bool,
        allow_pinched: bool,
    ) -> bool {
        let ctx = Ctx {
            mover,
            units,
            position: start,
        };
        self.line_passable(&ctx, mover.layer, start, end, blocked, allow_pinched)
    }

    // ---- clip -------------------------------------------------------------
    fn clip(&self, from: &mut [f32; 3], to: &mut [f32; 3]) {
        let fc = [floor_int(from[0] / 10.0), floor_int(from[1] / 10.0)];
        let tc = [floor_int(to[0] / 10.0), floor_int(to[1] / 10.0)];
        if let Some((cf, ct)) = clip_line_2d(fc, tc, self.extent) {
            if fc != cf {
                from[0] = cf[0] as f32 * CELL_SIZE + 0.05;
                from[1] = cf[1] as f32 * CELL_SIZE + 0.05;
            }
            if tc != ct {
                to[0] = ct[0] as f32 * CELL_SIZE + 0.05;
                to[1] = ct[1] as f32 * CELL_SIZE + 0.05;
            }
        }
    }
    /// TerrainLogic::getMaximumPathfindExtent.
    pub fn maximum_extent(&self) -> crate::terrain::Extent {
        self.terrain.info().maximum_pathfind_extent.clone()
    }
    /// The maximum pathfind extent contains `pos` (Region3D::isInRegionNoZ).
    pub fn in_maximum_extent(&self, pos: [f32; 3]) -> bool {
        let e = self.terrain.info().maximum_pathfind_extent;
        pos[0] >= e.lo[0] && pos[0] <= e.hi[0] && pos[1] >= e.lo[1] && pos[1] <= e.hi[1]
    }

    // ---- searches ---------------------------------------------------------
    /// `Pathfinder::findBrokenBridge`: the first destroyed bridge layer whose repair
    /// would join `from` and `to`, unless their terrain zones already connect. A
    /// layer joins them when its ground entry cells (`connectsZones`, with crusher
    /// zones) touch both ends' zones.
    pub fn find_broken_bridge(&self, surfaces: u32, from: [f32; 3], to: [f32; 3]) -> Option<u8> {
        let parent = self.get_clipped_cell_on(self.layer_for_destination(from), from);
        let goal = self.get_clipped_cell_on(self.layer_for_destination(to), to);
        let z = &self.zones;
        let terrain = |cell: usize| {
            let zone = z.effective_zone(surfaces, false, self.cells[cell].zone);
            z.effective_zone(surfaces, false, z.effective_terrain_zone(zone))
        };
        let (z1, z2) = (terrain(parent), terrain(goal));
        if z1 == z2 {
            return None;
        }
        let mut layers: Vec<&Layer> = self.layers.iter().filter(|l| l.destroyed).collect();
        layers.sort_by_key(|l| l.layer);
        let connects = |l: &Layer| {
            let (mut found1, mut found2) = (false, false);
            for i in 0..l.size[0] {
                for j in 0..l.size[1] {
                    let c = l.base + (i * l.size[1] + j) as usize;
                    if self.cells[c].connect != LAYER_GROUND {
                        continue;
                    }
                    let Some(ground) = self.get_cell(i + l.origin[0], j + l.origin[1]) else {
                        continue;
                    };
                    let zone = z.effective_zone(surfaces, true, self.cells[ground].zone);
                    let zone = z.effective_terrain_zone(zone);
                    found1 |= zone == z1;
                    found2 |= zone == z2;
                }
            }
            found1 && found2
        };
        layers.into_iter().find(|l| connects(l)).map(|l| l.layer)
    }
    /// TerrainLogic's ground: cliff bits, heights and layers.
    pub fn terrain(&self) -> &Terrain {
        &self.terrain
    }
    /// `clientSafeQuickDoesPathExistForUI`: the move cursor's screen. No goals on
    /// cliffs; uninitialized zones pass; otherwise the effective terrain zones (no
    /// structures, which the player sees anyway) must match.
    pub fn quick_does_path_exist_for_ui(
        &self,
        surfaces: u32,
        from: [f32; 3],
        to: [f32; 3],
    ) -> bool {
        let destination_layer = self.terrain.layer_for_destination(to);
        let from_layer = self.terrain.layer_for_destination(from);
        let parent = self.get_clipped_cell_on(from_layer, from);
        let goal = self.get_clipped_cell_on(destination_layer, to);
        if self.cells[goal].kind == CELL_CLIFF {
            return false;
        }
        let z = &self.zones;
        if z.effective_zone(surfaces, false, self.cells[parent].zone) == 0
            || z.effective_zone(surfaces, false, self.cells[goal].zone) == 0
        {
            return true;
        }
        let terrain = |zone| {
            z.effective_terrain_zone(z.effective_zone(
                surfaces,
                false,
                z.effective_terrain_zone(zone),
            ))
        };
        let z1 = terrain(self.cells[parent].zone);
        if z1 == 0 {
            return true;
        }
        z1 == terrain(self.cells[goal].zone)
    }
    /// `clientSafeQuickDoesPathExist`: zone-equivalence screen.
    pub fn quick_does_path_exist(&self, surfaces: u32, from: [f32; 3], to: [f32; 3]) -> bool {
        let destination_layer = self.terrain.layer_for_destination(to);
        if !self.valid_movement_position_on(false, destination_layer, surfaces, to) {
            return false;
        }
        let from_layer = self.terrain.layer_for_destination(from);
        let parent = self.get_clipped_cell_on(from_layer, from);
        let goal = self.get_clipped_cell_on(destination_layer, to);
        if self.cells[goal].kind == CELL_CLIFF {
            return false;
        }
        let mut z1 = self
            .zones
            .effective_zone(surfaces, false, self.cells[parent].zone);
        let mut z2;
        let mut terrain_zone = false;
        if self.cells[parent].kind == CELL_OBSTACLE {
            terrain_zone = true;
            if z1 == 0 {
                return true;
            }
        }
        z2 = self
            .zones
            .effective_zone(surfaces, false, self.cells[goal].zone);
        if self.cells[goal].kind == CELL_OBSTACLE {
            terrain_zone = true;
        }
        if terrain_zone {
            let z = &self.zones;
            z1 = z.effective_terrain_zone(z.effective_zone(
                surfaces,
                false,
                z.effective_terrain_zone(self.cells[parent].zone),
            ));
            z2 = z.effective_terrain_zone(z.effective_zone(
                surfaces,
                false,
                z.effective_terrain_zone(self.cells[goal].zone),
            ));
        }
        z1 == z2
    }

    /// `Pathfinder::findPath`.
    pub fn find_path(
        &mut self,
        mover: &Mover,
        units: &dyn Units,
        from: [f32; 3],
        to: [f32; 3],
    ) -> Option<Path> {
        if !self.quick_does_path_exist(mover.surfaces, from, to) {
            return None;
        }
        self.zones.set_all_passable(false);
        if self
            .find_hierarchical_path(mover.human, mover.surfaces, from, to, false, false)
            .is_none()
        {
            self.zones.set_all_passable(true);
        }
        let ctx = Ctx {
            mover,
            units,
            position: from,
        };
        self.internal_find_path(&ctx, from, to)
    }

    fn internal_find_path(&mut self, ctx: &Ctx, from: [f32; 3], raw_to: [f32; 3]) -> Option<Path> {
        let mover = ctx.mover;
        let (radius, center) = Self::radius_and_center(mover);
        if raw_to[0] == 0.0 && raw_to[1] == 0.0 {
            return None;
        }
        let mut to = raw_to;
        let mut clip_from = from;
        self.clip(&mut clip_from, &mut to);
        if !center {
            to[0] += CELL_SIZE / 2.0;
            to[1] += CELL_SIZE / 2.0;
        }
        self.tunneling = false;
        let destination_layer = self.terrain.layer_for_destination(to);
        let goal = self.get_cell_on_at(destination_layer, to)?;
        let (cell, _) = self.world_to_cell(to);
        if !self.check_destination(ctx, cell, destination_layer, radius, center) {
            return None;
        }
        let (start_ndx, _) = self.world_to_cell(clip_from);
        let mut parent = self.get_clipped_cell_on(mover.layer, clip_from);
        if !self.allocate_info(goal, cell) {
            return None;
        }
        if parent != goal && !self.allocate_info(parent, start_ndx) {
            self.release_info(goal);
            return None;
        }
        self.tunneling = self.cells[parent].kind == CELL_OBSTACLE;
        let crusher = mover.crusher;
        let z1 = self
            .zones
            .effective_zone(mover.surfaces, crusher, self.cells[parent].zone);
        let z2 = self
            .zones
            .effective_zone(mover.surfaces, crusher, self.cells[goal].zone);
        let (mut z1, mut z2) = (z1, z2);
        if self.is_obstacle_present(goal, self.ignore_obstacle) || self.tunneling {
            // Moving into or out of a building: use terrain zones.
            let z = &self.zones;
            z2 = z.effective_zone(mover.surfaces, crusher, z.effective_terrain_zone(z2));
            z1 = z.effective_zone(mover.surfaces, crusher, z.effective_terrain_zone(z1));
        }
        if z1 != z2 {
            self.release_info(goal);
            self.release_info(parent);
            return None;
        }
        if !self.valid_movement_position_on(crusher, destination_layer, mover.surfaces, to) {
            self.tunneling = false;
            self.release_info(goal);
            self.release_info(parent);
            return None;
        }
        if !self.valid_movement_position_on(crusher, mover.layer, mover.surfaces, from) {
            self.tunneling = true;
        }
        self.start_pathfind(parent, goal);
        self.open = parent as u32;
        self.closed = NONE;
        while self.open != NONE {
            parent = self.open as usize;
            self.open = self.remove_from_open_list(parent, self.open);
            if parent == goal {
                self.tunneling = false;
                let path = self.build_actual_path(ctx, from, goal, center, false);
                self.release_info(parent);
                self.clean_open_and_closed_lists();
                return Some(path);
            }
            self.closed = self.put_on_closed_list(parent, self.closed);
            self.check_change_layers(parent);
            self.examine_neighboring_cells(ctx, parent, Some(goal), center, radius, start_ndx, 0);
        }
        self.tunneling = false;
        self.release_info(goal);
        self.clean_open_and_closed_lists();
        None
    }

    /// `Pathfinder::patchPath` for a blocked-and-stuck mover: searches (at most 2000
    /// cells) from its position back to the nearest node of the unoccupied tail of
    /// `original`, then keeps the rest of that path. Nodes within two cells also
    /// treat moving units as obstacles.
    pub fn patch_path(
        &mut self,
        mover: &Mover,
        units: &dyn Units,
        position: [f32; 3],
        original: &Path,
        blocked: bool,
    ) -> Option<Path> {
        const CELL_LIMIT: i32 = 2000;
        let (radius, center) = Self::radius_and_center(mover);
        self.zones.set_all_passable(true);
        let mut start_pos = position;
        if !center {
            // As written, both half-cell shifts go to x.
            start_pos[0] += CELL_SIZE * 0.5;
            start_pos[0] += CELL_SIZE * 0.5;
        }
        let (start_ndx, _) = self.world_to_cell(start_pos);
        let parent = self.get_clipped_cell_on(mover.layer, position);
        self.tunneling = false;
        if !self.allocate_info(parent, start_ndx) {
            return None;
        }
        self.start_pathfind_to(parent, None);
        self.open = parent as u32;
        self.closed = NONE;
        let ctx = Ctx {
            mover,
            units,
            position,
        };
        let nodes = &original.nodes;
        let last = nodes.len() - 1;
        let delta = |p: [f32; 3]| {
            let (dx, dy) = (p[0] - position[0], p[1] - position[1]);
            dx * dx + dy * dy
        };
        let mut goal_pos = nodes[last].pos;
        let mut goal_delta = delta(goal_pos);
        // Walk back from the goal until a node is occupied (the first node is never
        // tested).
        let mut start = last;
        while start != 0 {
            let node = &nodes[start];
            let (cell, _) = self.world_to_cell(node.pos);
            let (dx, dy) = (cell[0] - start_ndx[0], cell[1] - start_ndx[1]);
            let transient = blocked && (-2..=2).contains(&dx) && (-2..=2).contains(&dy);
            let (ok, info) =
                self.check_for_movement(&ctx, cell, radius, center, transient, node.layer);
            if !ok || info.ally_fixed_count != 0 || info.enemy_fixed {
                break; // Don't patch through cells that are occupied.
            }
            if delta(node.pos) < goal_delta {
                goal_pos = node.pos;
                goal_delta = delta(node.pos);
            }
            start -= 1;
        }
        // The candidate goal cell only serves cost estimates.
        let candidate = self.get_cell_on_at(LAYER_GROUND, goal_pos);
        let (goal_ndx, _) = self.world_to_cell(goal_pos);
        if start == last || !candidate.is_some_and(|c| self.allocate_info(c, goal_ndx)) {
            self.clean_open_and_closed_lists();
            return None;
        }
        let candidate = candidate.unwrap();
        let mut cell_count = 0;
        while self.open != NONE {
            let parent = self.open as usize;
            self.open = self.remove_from_open_list(parent, self.open);
            let (x, y) = (self.x_index(parent), self.y_index(parent));
            let at = self.adjust_coord_to_cell(x, y, center, self.cells[parent].layer);
            let matched = (start + 1..=last)
                .rev()
                .find(|&i| nodes[i].pos[0] == at[0] && nodes[i].pos[1] == at[1]);
            if let Some(m) = matched {
                self.tunneling = false;
                let mut path = Path::default();
                for node in nodes[m + 1..].iter().rev() {
                    path.prepend(node.pos, node.layer);
                }
                self.prepend_cells(&mut path, position, parent, center);
                self.optimize(&mut path, &ctx, blocked);
                self.release_info(parent);
                self.clean_open_and_closed_lists();
                self.release_info(candidate);
                return Some(path);
            }
            self.closed = self.put_on_closed_list(parent, self.closed);
            if cell_count < CELL_LIMIT {
                self.check_change_layers(parent);
                cell_count += self
                    .examine_neighboring_cells(&ctx, parent, None, center, radius, start_ndx, 0);
            }
        }
        self.tunneling = false;
        if !self.open(candidate) && !self.closed(candidate) {
            self.release_info(candidate);
        }
        self.clean_open_and_closed_lists();
        None
    }

    /// Pathfinder::checkChangeLayers: an entry cell opens the linked layer's cell at
    /// the same coordinates for the same cost.
    fn check_change_layers(&mut self, parent: usize) {
        let connect = self.cells[parent].connect;
        if connect == LAYER_INVALID {
            return;
        }
        let xy = [self.x_index(parent), self.y_index(parent)];
        let Some(new) = self.get_cell_on(connect, xy[0], xy[1]) else {
            return;
        };
        if self.on_list(new) {
            return;
        }
        if !self.allocate_info(new, xy) {
            return;
        }
        self.set_parent(new, parent);
        let (cost, total) = (self.cost_so_far_value(parent), self.info(parent).total_cost);
        self.set_cost_so_far(new, cost);
        self.set_total_cost(new, total as u32);
        self.open = self.put_on_sorted_open_list(new, self.open);
    }

    #[allow(clippy::too_many_arguments)] // mirrors the original signature
    fn examine_neighboring_cells(
        &mut self,
        ctx: &Ctx,
        parent: usize,
        goal: Option<usize>,
        center: bool,
        radius: i32,
        start: [i32; 2],
        attack_distance: i32,
    ) -> i32 {
        let mover = ctx.mover;
        let crusher = mover.crusher;
        let surfaces = mover.surfaces;
        if attack_distance == 0
            && !self.tunneling
            && !mover.downhill_only
            && let Some(goal) = goal
        {
            let s = [self.x_index(parent), self.y_index(parent)];
            let e = [self.x_index(goal), self.y_index(goal)];
            let human = mover.human;
            let layer = self.cells[parent].layer;
            self.iterate_cells_along_line(s, e, layer, |pf, from, to, x, y| {
                if pf.tunneling {
                    return 1;
                }
                let Some(from) = from else { return 0 };
                if !pf.valid_movement_cell(crusher, surfaces, Some(to)) {
                    return 1;
                }
                if pf.cells[to].layer == LAYER_GROUND && !pf.zones.is_passable(x, y) {
                    return 1;
                }
                let on_list = pf.on_list(to);
                if pf.cells[to].pinched {
                    return 1;
                }
                if human {
                    let [lo, hi] = pf.logical_extent;
                    if x < lo[0] || y < lo[1] || x > hi[0] || y > hi[1] {
                        return 1;
                    }
                }
                let from_layer = pf.cells[from].layer;
                let (ok, info) =
                    pf.check_for_movement(ctx, [x, y], radius, center, false, from_layer);
                if !ok || info.enemy_fixed {
                    return 1;
                }
                let new_cost =
                    (pf.cost_so_far_value(from) as f32 + 0.5 * COST_ORTHOGONAL as f32) as u32;
                if pf.cells[to].kind == CELL_CLIFF {
                    return 1;
                }
                if info.ally_fixed_count != 0 {
                    return 1;
                }
                if !pf.allocate_info(to, [x, y]) {
                    return 1;
                }
                pf.info_mut(to).blocked_by_ally = false;
                let remaining = pf.cost_to_goal(to, goal);
                if on_list && pf.cost_so_far_value(to) <= new_cost {
                    return 0;
                }
                pf.set_cost_so_far(to, new_cost);
                pf.set_parent(to, from);
                let total = pf.cost_so_far_value(to) + remaining;
                pf.set_total_cost(to, total);
                if pf.closed(to) {
                    pf.closed = pf.remove_from_closed_list(to, pf.closed);
                }
                if pf.open(to) {
                    pf.open = pf.remove_from_open_list(to, pf.open);
                }
                pf.open = pf.put_on_sorted_open_list(to, pf.open);
                0
            });
        }
        let mut flags = [false; 8];
        let mut count = 0;
        let px = self.x_index(parent);
        let py = self.y_index(parent);
        let layer = self.cells[parent].layer;
        for i in 0..8 {
            flags[i] = false;
            let coord = [px + DELTA[i][0], py + DELTA[i][1]];
            let Some(new) = self.get_cell_on(layer, coord[0], coord[1]) else {
                continue;
            };
            let not_zone_passable = self.cells[new].layer == LAYER_GROUND
                && !self.zones.is_passable(coord[0], coord[1]);
            if mover.human {
                let [lo, hi] = self.logical_extent;
                if coord[0] < lo[0] || coord[1] < lo[1] || coord[0] > hi[0] || coord[1] > hi[1] {
                    continue;
                }
            }
            if self.on_list(new) {
                continue;
            }
            if i >= 4 && !flags[ADJACENT[i - 4]] && !flags[ADJACENT[i - 3]] {
                continue;
            }
            if mover.downhill_only {
                let fz = self.ground_height(px as f32 * CELL_SIZE, py as f32 * CELL_SIZE);
                let tz =
                    self.ground_height(coord[0] as f32 * CELL_SIZE, coord[1] as f32 * CELL_SIZE);
                if fz < tz {
                    continue;
                }
            }
            let mut movement_valid = true;
            let mut dozer_hack = false;
            if !self.valid_movement_cell(crusher, surfaces, Some(new)) {
                movement_valid = false;
                if mover.dozer && self.cells[new].kind == CELL_OBSTACLE {
                    let obstacle = self.info(new).obstacle;
                    if ctx.units.exists(obstacle) && !ctx.units.enemies(mover.id, obstacle) {
                        movement_valid = true;
                        dozer_hack = true;
                    }
                }
                if !movement_valid && !self.tunneling {
                    continue;
                }
            }
            if !dozer_hack {
                flags[i] = true;
            }
            let dx = (coord[0] - start[0]).abs();
            let dy = (coord[1] - start[1]).abs();
            let (ok, info) = self.check_for_movement(ctx, coord, radius, center, false, layer);
            if !ok || info.enemy_fixed {
                if !self.tunneling {
                    continue;
                }
                movement_valid = false;
            }
            if movement_valid && !self.cells[new].pinched {
                self.tunneling = false;
            }
            if !self.has_info(new) {
                if !self.allocate_info(new, coord) {
                    return count;
                }
                count += 1;
            }
            let mut new_cost = self.cost_so_far(new, parent);
            if info.ally_moving && dx < 10 && dy < 10 {
                new_cost += 3 * COST_DIAGONAL as u32;
            }
            if self.cells[new].kind == CELL_CLIFF && !self.cells[new].pinched {
                let fz = self.ground_height(px as f32 * CELL_SIZE, py as f32 * CELL_SIZE);
                let tz =
                    self.ground_height(coord[0] as f32 * CELL_SIZE, coord[1] as f32 * CELL_SIZE);
                if (fz - tz).abs() < CELL_SIZE {
                    new_cost += 7 * COST_DIAGONAL as u32;
                }
            } else if self.cells[new].pinched {
                new_cost += COST_ORTHOGONAL as u32;
            }
            self.info_mut(new).blocked_by_ally = false;
            if info.ally_fixed_count > 0 {
                if !mover.can_path_through_units {
                    self.info_mut(new).blocked_by_ally = true;
                }
                new_cost += 3 * COST_DIAGONAL as u32;
            }
            let mut remaining: i32 = if let Some(goal) = goal.filter(|_| attack_distance == 0) {
                self.cost_to_goal(new, goal) as i32
            } else if let Some(goal) = goal {
                let dx = coord[0] - self.x_index(goal);
                let dy = coord[1] - self.y_index(goal);
                // COST_ORTHOGONAL*sqrt(...) is a double expression truncated to Int.
                let mut r = (COST_ORTHOGONAL as f32 * ((dx * dx + dy * dy) as f32).sqrt()) as i32;
                r -= attack_distance / 2;
                if r < 0 {
                    r = 0;
                }
                if info.ally_goal {
                    new_cost += if mover.vehicle {
                        3 * COST_ORTHOGONAL as u32
                    } else {
                        COST_ORTHOGONAL as u32
                    };
                }
                r
            } else {
                0
            };
            if not_zone_passable {
                new_cost += 100 * COST_ORTHOGONAL as u32;
            }
            if self.cells[new].kind == CELL_OBSTACLE {
                new_cost += 100 * COST_ORTHOGONAL as u32;
            }
            if self.tunneling && !self.valid_movement_cell(crusher, surfaces, Some(new)) {
                new_cost += 10 * COST_ORTHOGONAL as u32;
            }
            self.set_cost_so_far(new, new_cost);
            self.set_parent(new, parent);
            if self.tunneling {
                remaining = 0;
            }
            let total = (self.cost_so_far_value(new) as i32 + remaining) as u32;
            self.set_total_cost(new, total);
            if self.closed(new) {
                self.closed = self.remove_from_closed_list(new, self.closed);
            }
            if self.open(new) {
                self.open = self.remove_from_open_list(new, self.open);
            }
            self.open = self.put_on_sorted_open_list(new, self.open);
        }
        count
    }

    /// Pathfinder::isAttackViewBlockedByObstacle for a ground attacker with a weapon:
    /// terrain firing line of sight; obstacle cells are not classified.
    pub fn attack_view_blocked(&self, q: &AttackQuery, attacker_pos: [f32; 3]) -> bool {
        if !q.line_of_sight {
            return false;
        }
        // getFiringLineOfSightOrigin; the victim's getCenterPosition (cylinder).
        let origin = [
            attacker_pos[0],
            attacker_pos[1],
            attacker_pos[2] + q.shooter_height,
        ];
        let target = match q.victim {
            Some(v) => [
                v.position[0],
                v.position[1],
                v.position[2] + v.center_offset,
            ],
            None => q.victim_pos,
        };
        // An off-map or non-finite ray is treated as clear, like the terrain provider.
        if !self
            .terrain
            .clear_line_of_sight(origin, target)
            .unwrap_or(true)
        {
            return true;
        }
        // attackBlockedByObstacleCallback along the 2D cell line (ground layers).
        let victim_cell = self.get_cell_at(q.victim_pos);
        let (s, _) = self.world_to_cell(attacker_pos);
        let (e, _) = self.world_to_cell(q.victim_pos);
        let pf = self;
        self.line_steps(s, e).into_iter().any(|to| {
            if pf.cells[to].kind != CELL_OBSTACLE {
                return false;
            }
            if pf.is_obstacle_present(to, q.shooter)
                || q.victim.is_some_and(|v| {
                    pf.is_obstacle_present(to, v.id) || pf.is_obstacle_present(to, v.slaver)
                })
                || pf.is_obstacle_present(to, q.container)
                || pf.is_obstacle_present(to, q.slaver)
                || pf.has_info(to) && pf.info(to).obstacle_transparent
                || victim_cell.is_some_and(|vc| {
                    let id = if pf.has_info(vc) {
                        pf.info(vc).obstacle
                    } else {
                        0
                    };
                    pf.is_obstacle_present(to, id)
                })
            {
                return false;
            }
            true
        })
    }

    /// Pathfinder::findAttackPath, starting on the attacker's layer (`obj->getLayer()`).
    pub fn find_attack_path(
        &mut self,
        mover: &Mover,
        units: &dyn Units,
        position: [f32; 3],
        q: &AttackQuery,
    ) -> Option<Path> {
        let ctx = Ctx {
            mover,
            units,
            position,
        };
        let crusher = mover.crusher;
        let surfaces = mover.surfaces;
        let (radius, center) = Self::radius_and_center(mover);
        {
            let cur = position;
            let goal = q.victim.map_or(q.victim_pos, |v| v.position);
            let mut delta = [goal[0] - cur[0], goal[1] - cur[1], 0.0f32];
            let len = (delta[0] * delta[0] + delta[1] * delta[1] + delta[2] * delta[2]).sqrt();
            if len != 0.0 {
                delta = [delta[0] / len, delta[1] / len, delta[2] / len];
            }
            delta[0] *= CELL_SIZE;
            delta[1] *= CELL_SIZE;
            for i in 1..10 {
                let mut test = cur;
                test[0] += delta[0] * i as f32 * 0.5;
                test[1] += delta[1] * i as f32 * 0.5;
                let (cell, _) = self.world_to_cell(test);
                let Some(c) = self.get_cell_on(mover.layer, cell[0], cell[1]) else {
                    break;
                };
                if !self.valid_movement_cell(crusher, surfaces, Some(c)) {
                    break;
                }
                if !self.check_destination(&ctx, cell, mover.layer, radius, center) {
                    break;
                }
                if q.goal_within_range(test) && !self.attack_view_blocked(q, test) {
                    let mut path = Path::default();
                    path.prepend(test, mover.layer);
                    path.prepend(cur, mover.layer);
                    path.set_next_optimized(0, Some(1));
                    return Some(path);
                }
            }
        }
        const ATTACK_CELL_LIMIT: i32 = 2500;
        self.zones.set_all_passable(false);
        if self
            .find_hierarchical_path(mover.human, surfaces, position, q.victim_pos, crusher, true)
            .is_none()
        {
            self.zones.set_all_passable(true);
        }
        let mut cell_count = 0;
        let attack_distance = q.attack_distance() as i32 + 3 * CELL_SIZE as i32;
        let mut obj_pos = position;
        if center {
            obj_pos[0] += CELL_SIZE / 2.0;
            obj_pos[1] += CELL_SIZE / 2.0;
        }
        let (start_ndx, _) = self.world_to_cell(obj_pos);
        let mut parent = self.get_clipped_cell_on(mover.layer, obj_pos);
        let start = parent;
        if !self.allocate_info(parent, start_ndx) {
            return None;
        }
        self.start_pathfind_to(parent, None);
        let (victim_ndx, _) = self.world_to_cell(q.victim.map_or(q.victim_pos, |v| v.position));
        let goal = self.get_cell(victim_ndx[0], victim_ndx[1])?;
        if !self.allocate_info(goal, victim_ndx) {
            return None;
        }
        self.open = parent as u32;
        self.closed = NONE;
        // The closest-cell fallback is compiled out (#if 0) in 1.04.
        while self.open != NONE {
            parent = self.open as usize;
            self.open = self.remove_from_open_list(parent, self.open);
            let (px, py) = (self.x_index(parent), self.y_index(parent));
            let layer = self.cells[parent].layer;
            let cell_center = self.adjust_coord_to_cell(px, py, center, layer);
            if q.goal_within_range(cell_center)
                && self.check_destination(&ctx, [px, py], layer, radius, center)
            {
                // checkLOS: no victim, or a victim not significantly above terrain.
                let mut blocked = self.attack_view_blocked(q, cell_center);
                if start == parent {
                    blocked = true;
                } else {
                    let (dx, dy) = (cell_center[0] - obj_pos[0], cell_center[1] - obj_pos[1]);
                    let half = CELL_SIZE * 0.5;
                    if dx * dx + dy * dy < half * half {
                        blocked = true;
                    }
                }
                if !blocked {
                    self.closed = self.put_on_closed_list(parent, self.closed);
                    if mover.vehicle {
                        parent = self.vehicle_attack_backoff(&ctx, parent, radius, center);
                    }
                    let path = self.build_actual_path(&ctx, position, parent, center, false);
                    if self.has_info(goal) && !self.closed(goal) && !self.open(goal) {
                        self.release_info(goal);
                    }
                    self.clean_open_and_closed_lists();
                    return Some(path);
                }
            }
            self.closed = self.put_on_closed_list(parent, self.closed);
            if cell_count < ATTACK_CELL_LIMIT {
                cell_count += self.examine_neighboring_cells(
                    &ctx,
                    parent,
                    Some(goal),
                    center,
                    radius,
                    start_ndx,
                    attack_distance,
                );
            }
        }
        self.tunneling = false;
        if self.has_info(goal) && !self.closed(goal) && !self.open(goal) {
            self.release_info(goal);
        }
        self.clean_open_and_closed_lists();
        None
    }
    /// Pathfinder::findSafePath: the nearest reachable cell farther than `radius`
    /// from both repulsors (or the farthest one so far once the search passed 2000
    /// cells, or the last one when the search space is exhausted).
    pub fn find_safe_path(
        &mut self,
        mover: &Mover,
        units: &dyn Units,
        position: [f32; 3],
        repulsors: [[f32; 3]; 2],
        radius: f32,
    ) -> Option<Path> {
        const MAX_CELLS: i32 = 2000;
        let ctx = Ctx {
            mover,
            units,
            position,
        };
        let (cell_radius, center) = Self::radius_and_center(mover);
        let repulsor_dist_sqr = radius * radius;
        let mut cell_count = 0;
        self.zones.set_all_passable(true);
        let (start_ndx, _) = self.world_to_cell(position);
        let mut parent = self.get_clipped_cell_on(mover.layer, position);
        if !self.allocate_info(parent, start_ndx) {
            return None;
        }
        self.start_pathfind_to(parent, None);
        self.open = parent as u32;
        self.closed = NONE;
        let mut farthest = 0.0f32;
        while self.open != NONE {
            parent = self.open as usize;
            self.open = self.remove_from_open_list(parent, self.open);
            let (px, py) = (self.x_index(parent), self.y_index(parent));
            let layer = self.cells[parent].layer;
            let at = self.adjust_coord_to_cell(px, py, center, layer);
            let squared = |r: [f32; 3]| {
                let (dx, dy) = (at[0] - r[0], at[1] - r[1]);
                dx * dx + dy * dy
            };
            let dist_sqr = squared(repulsors[0]).min(squared(repulsors[1]));
            let mut ok = dist_sqr > repulsor_dist_sqr;
            if self.open == NONE && cell_count > 0 {
                ok = true; // Exhausted the search space: take the last cell.
            }
            if dist_sqr > farthest {
                farthest = dist_sqr;
                if cell_count > MAX_CELLS {
                    ok = true; // Already a big search: take this one.
                }
            }
            if ok && self.check_destination(&ctx, [px, py], layer, cell_radius, center) {
                let path = self.build_actual_path(&ctx, position, parent, center, false);
                self.release_info(parent);
                self.clean_open_and_closed_lists();
                return Some(path);
            }
            self.closed = self.put_on_closed_list(parent, self.closed);
            self.check_change_layers(parent);
            cell_count += self.examine_neighboring_cells(
                &ctx,
                parent,
                None,
                center,
                cell_radius,
                start_ndx,
                0,
            );
        }
        self.tunneling = false;
        self.clean_open_and_closed_lists();
        None
    }
    /// findAttackPath's vehicle backoff from cells blocked near the attack spot.
    fn vehicle_attack_backoff(&self, ctx: &Ctx, found: usize, radius: i32, center: bool) -> usize {
        let mut last_blocked = None;
        let mut cur = Some(found);
        let mut large = false;
        let mut limit = 12;
        while let Some(c) = cur {
            limit -= 1;
            if limit < 0 {
                break;
            }
            let cell = [self.x_index(c), self.y_index(c)];
            let (r, ctr) = if large { (radius, center) } else { (0, true) };
            let idle = self.get_cell(cell[0], cell[1]).is_some_and(|g| {
                ctx.units.exists(self.pos_unit(g)) && ctx.units.idle(self.pos_unit(g))
            });
            let (ok, info) = self.check_for_movement(ctx, cell, r, ctr, false, self.cells[c].layer);
            let mut by_allies = info.ally_fixed_count != 0 || info.ally_goal;
            if idle {
                by_allies = false;
            }
            if !ok || info.enemy_fixed || by_allies {
                last_blocked = Some(c);
                large = true;
            } else {
                large = false;
            }
            cur = self.parent_cell(c);
        }
        match last_blocked {
            Some(b) => self.parent_cell(b).unwrap_or(b),
            None => found,
        }
    }

    /// Pathfinder::adjustCoordToCell: the cell's corner or center on `layer`'s height.
    fn adjust_coord_to_cell(&self, x: i32, y: i32, center: bool, layer: u8) -> [f32; 3] {
        let (px, py) = if center {
            ((x as f32 + 0.5) * CELL_SIZE, (y as f32 + 0.5) * CELL_SIZE)
        } else {
            // (Real)x + 0.05 is a double expression; verified equal under x87 single precision.
            (
                ((x as f32 as f64 + 0.05) as f32) * CELL_SIZE,
                ((y as f32 as f64 + 0.05) as f32) * CELL_SIZE,
            )
        };
        [px, py, self.terrain.layer_height(px, py, layer)]
    }

    fn prepend_cells(&mut self, path: &mut Path, from: [f32; 3], goal: usize, center: bool) {
        let goal_null = self.parent_cell(goal).is_none();
        let mut cell = goal;
        let mut prev: Option<usize> = None;
        while let Some(parent) = self.parent_cell(cell) {
            let (x, y) = (self.x_index(cell), self.y_index(cell));
            self.zones.set_passable(x, y, true);
            let layer = self.cells[cell].layer;
            let pos = self.adjust_coord_to_cell(x, y, center, layer);
            if let Some(p) = prev
                && x == self.x_index(p)
                && y == self.y_index(p)
            {
                // Transitioning layers: the node keeps the non-ground layer.
                path.nodes[0].layer = if layer == LAYER_GROUND {
                    self.cells[p].layer
                } else {
                    layer
                };
                cell = parent;
                continue;
            }
            let mut can_optimize = true;
            if self.cells[cell].kind == CELL_CLIFF {
                if prev.is_some_and(|p| self.cells[p].kind != CELL_CLIFF) && !path.nodes.is_empty()
                {
                    path.nodes[0].can_optimize = false;
                }
            } else if prev.is_some_and(|p| self.cells[p].kind == CELL_CLIFF) {
                can_optimize = false;
            }
            path.prepend(pos, layer);
            path.nodes[0].can_optimize = can_optimize;
            if self.info(cell).blocked_by_ally {
                path.blocked_by_ally = true;
            }
            if let Some(p) = prev {
                self.info_mut(p).path_parent = NONE;
            }
            prev = Some(cell);
            cell = parent;
        }
        let (x, y) = (self.x_index(cell), self.y_index(cell));
        self.zones.set_passable(x, y, true);
        let layer = self.cells[cell].layer;
        if goal_null {
            let pos = self.adjust_coord_to_cell(x, y, center, layer);
            path.prepend(pos, layer);
        }
        if from[0] != path.nodes[0].pos[0] || from[1] != path.nodes[0].pos[1] {
            path.prepend(from, layer);
        }
    }

    fn build_actual_path(
        &mut self,
        ctx: &Ctx,
        from: [f32; 3],
        goal: usize,
        center: bool,
        blocked: bool,
    ) -> Path {
        let mut path = Path::default();
        let mut goal = goal;
        if self.cells[goal].pinched
            && let Some(p) = self.parent_cell(goal)
            && !self.cells[p].pinched
        {
            goal = p;
        }
        self.prepend_cells(&mut path, from, goal, center);
        self.optimize(&mut path, ctx, blocked);
        path
    }

    /// `Path::optimize`: segments may reach three steps onto or off a bridge layer;
    /// `blocked` also treats moving units as obstacles.
    fn optimize(&mut self, path: &mut Path, ctx: &Ctx, blocked: bool) {
        const ALLOWED_STEPS: i32 = 3;
        let last = path.nodes.len() - 1;
        let mut anchor = 0;
        let mut first = true;
        let first_layer = path.nodes[0].layer;
        while anchor != last {
            let mut optimized = false;
            let mut layer = path.nodes[anchor].layer;
            let mut cur = layer;
            let mut count = 0;
            let mut node = anchor + 1;
            while node < last {
                count += 1;
                if cur == LAYER_GROUND {
                    if path.nodes[node].layer != cur {
                        layer = path.nodes[node].layer;
                        if count > ALLOWED_STEPS {
                            break;
                        }
                    }
                } else if path.nodes[node + 1].layer != cur && count > ALLOWED_STEPS {
                    break;
                }
                cur = path.nodes[node].layer;
                if !path.nodes[node].can_optimize {
                    break;
                }
                node += 1;
            }
            if first {
                layer = first_layer;
                first = false;
            }
            while node != anchor {
                let (a, n) = (path.nodes[anchor].pos, path.nodes[node].pos);
                let mut passable = self.line_passable(ctx, layer, a, n, blocked, false);
                if let Some(c) = self.get_cell_on_at(layer, n)
                    && self.cells[c].kind == CELL_CLIFF
                    && !self.cells[c].pinched
                {
                    passable = true;
                }
                if !passable {
                    let mut dx = (n[0] - a[0]) as i32;
                    let mut dy = (n[1] - a[1]) as i32;
                    let mut might = false;
                    if dx.abs() == 10 && dy.abs() == 10 {
                        passable = true;
                    }
                    // Each probe walks back from node to anchor, leaving dx/dy at the
                    // last (anchor + 1) step, which the next probe then compares.
                    let steps = |pf: &Path, f: &dyn Fn([f32; 3], [f32; 3]) -> bool| {
                        (anchor + 1..node).all(|t| f(pf.nodes[t].pos, pf.nodes[t + 1].pos))
                    };
                    let step = |pf: &Path, k: usize| {
                        (pf.nodes[anchor + 2].pos[k] - pf.nodes[anchor + 1].pos[k]) as i32
                    };
                    if dx == 0 {
                        might = steps(path, &|p, q| (q[0] - p[0]) as i32 == 0);
                        if node - 1 > anchor {
                            dx = step(path, 0);
                        }
                    }
                    if dy == 0 {
                        might = steps(path, &|p, q| (q[1] - p[1]) as i32 == 0);
                        if node - 1 > anchor {
                            dy = step(path, 1);
                        }
                    }
                    if dx == dy {
                        might = steps(path, &|p, q| (q[1] - p[1]) as i32 == (q[0] - p[0]) as i32);
                        if node - 1 > anchor {
                            dx = step(path, 0);
                            dy = step(path, 1);
                        }
                    }
                    if dx == -dy {
                        might = steps(path, &|p, q| {
                            (q[1] - p[1]) as i32 == -((q[0] - p[0]) as i32)
                        });
                    }
                    if might {
                        passable = true;
                    }
                }
                if passable {
                    path.set_next_optimized(anchor, Some(node));
                    anchor = node;
                    optimized = true;
                    break;
                }
                node -= 1;
            }
            if !optimized {
                path.set_next_optimized(anchor, Some(anchor + 1));
                anchor += 1;
            }
        }
        path.optimized = true;
    }

    /// `Path::computePointOnPath` for a ground path (MAX_CPOP cached results).
    pub fn compute_point_on_path(
        &mut self,
        path: &mut Path,
        mover: &Mover,
        units: &dyn Units,
        pos: [f32; 3],
    ) -> PointOnPath {
        let mut out = PointOnPath {
            dist_along_path: 0.0,
            pos_on_path: [0.0; 3],
            layer: LAYER_GROUND,
        };
        if path.nodes.is_empty() {
            path.cpop_valid = false;
            return out;
        }
        out.layer = path.nodes[0].layer;
        let close = |a: [f32; 3], b: [f32; 3]| (0..3).all(|k| (a[k] - b[k]).abs() <= 0.1);
        if path.cpop_valid && path.cpop_countdown > 0 && close(pos, path.cpop_in) {
            path.cpop_countdown -= 1;
            return path.cpop_out;
        }
        path.cpop_countdown = MAX_CPOP;
        out.pos_on_path = path.last().pos;
        let mut close_node = None;
        let mut close_dist_sqr = 99999999.9f32;
        let mut total = 0.0f32;
        let mut along_to_pos = 0.0f32;
        let mut prev = 0;
        while let Some(node) = path.nodes[prev].next_optimized {
            let (dir, length) = (
                path.nodes[prev].next_optimized_dir,
                path.nodes[prev].next_optimized_dist,
            );
            let (pp, np) = (path.nodes[prev].pos, path.nodes[node].pos);
            let to = [pos[0] - pp[0], pos[1] - pp[1]];
            let mut along = dir[0] * to[0] + dir[1] * to[1];
            let point;
            if along < 0.0 {
                along = 0.0;
                point = pp;
            } else if along > length {
                if path.nodes[node].next_optimized.is_none() {
                    along = length;
                    point = np;
                } else {
                    total += length;
                    prev = node;
                    continue;
                }
            } else {
                point = [pp[0] + along * dir[0], pp[1] + along * dir[1], 0.0];
            }
            let offset = [pos[0] - point[0], pos[1] - point[1]];
            let offset_sqr = offset[0] * offset[0] + offset[1] * offset[1];
            if offset_sqr < close_dist_sqr {
                close_dist_sqr = offset_sqr;
                close_node = Some(prev);
                out.pos_on_path = point;
                along_to_pos = total + along;
            }
            total += length;
            prev = node;
        }
        if let Some(cn) = close_node
            && let Some(next) = path.nodes[cn].next_optimized
        {
            let (dir, length) = (
                path.nodes[cn].next_optimized_dir,
                path.nodes[cn].next_optimized_dist,
            );
            let next_pos = path.nodes[next].pos;
            let close_pos = path.nodes[cn].pos;
            let (close_layer, next_layer) = (path.nodes[cn].layer, path.nodes[next].layer);
            if cn > 0 && path.nodes[cn - 1].layer > LAYER_GROUND {
                out.layer = close_layer;
            }
            if close_layer > LAYER_GROUND {
                out.layer = close_layer;
            }
            if next_layer > LAYER_GROUND {
                out.layer = next_layer;
            }
            let to = [pos[0] - close_pos[0], pos[1] - close_pos[1]];
            let mut along = dir[0] * to[0] + dir[1] * to[1];
            if along < 0.0 {
                along = 0.0;
            }
            let to_dist_sqr = to[0] * to[0] + to[1] * to[1];
            let offset_sq = to_dist_sqr - along * along;
            let offset = if offset_sq <= 0.0 {
                0.0
            } else {
                offset_sq.sqrt()
            };
            const MAX_PATH_ERROR: f32 = 3.0 * CELL_SIZE;
            let inv = 1.0 / MAX_PATH_ERROR; // double 1.0/x under x87 single precision
            let mut k = offset * inv;
            if k > 1.0 {
                k = 1.0;
            }
            let mut got = false;
            let ctx = Ctx {
                mover,
                units,
                position: pos,
            };
            if self.line_passable(&ctx, out.layer, pos, next_pos, false, true) {
                out.pos_on_path = next_pos;
                got = true;
                let mut try_ahead = along as f64 > length as f64 * 0.5;
                if !path.nodes[next].can_optimize
                    || close_layer != next_layer
                    || mover.layer != LAYER_GROUND
                {
                    try_ahead = false;
                }
                let mut very_close = false;
                if length - along < 1.0 {
                    try_ahead = true;
                    very_close = true;
                }
                if try_ahead && let Some(after) = path.nodes[next].next_optimized {
                    let ap = path.nodes[after].pos;
                    let try_pos = [
                        ((next_pos[0] + ap[0]) as f64 * 0.5) as f32,
                        ((next_pos[1] + ap[1]) as f64 * 0.5) as f32,
                        next_pos[2],
                    ];
                    if very_close || self.line_passable(&ctx, next_layer, pos, try_pos, false, true)
                    {
                        got = true;
                        out.pos_on_path = try_pos;
                    }
                }
            } else if k > 0.5 {
                let try_dist = (along as f64 + 0.5 * (length - along) as f64) as f32;
                out.pos_on_path = [
                    close_pos[0] + try_dist * dir[0],
                    close_pos[1] + try_dist * dir[1],
                    close_pos[2],
                ];
                if self.line_passable(&ctx, out.layer, pos, out.pos_on_path, false, true) {
                    k = 0.5;
                    got = true;
                }
            }
            along += (1.0 - k) * (length - along);
            if !got {
                if along > length {
                    out.pos_on_path = next_pos;
                } else {
                    out.pos_on_path = [
                        close_pos[0] + along * dir[0],
                        close_pos[1] + along * dir[1],
                        close_pos[2],
                    ];
                    let dx = (pos[0] - out.pos_on_path[0]).abs();
                    let dy = (pos[1] - out.pos_on_path[1]).abs();
                    if dx < 1.0
                        && dy < 1.0
                        && let Some(n2) = path.nodes[next].next_optimized
                    {
                        out.pos_on_path = path.nodes[n2].pos;
                    }
                }
            }
        }
        out.dist_along_path = total - along_to_pos;
        let delta = [
            out.pos_on_path[0] - pos[0],
            out.pos_on_path[1] - pos[1],
            0.0f32,
        ];
        let len = (delta[0] * delta[0] + delta[1] * delta[1] + delta[2] * delta[2]).sqrt();
        if len > out.dist_along_path && out.dist_along_path > 1.0 {
            out.dist_along_path = len;
        }
        path.cpop_in = pos;
        path.cpop_out = out;
        path.cpop_valid = true;
        out
    }

    #[allow(clippy::too_many_arguments)] // mirrors the original signature
    fn process_hierarchical_cell(
        &mut self,
        scan: [i32; 2],
        delta: [i32; 2],
        parent: usize,
        goal: usize,
        parent_zone: u16,
        examined: &mut Vec<u16>,
        crusher: bool,
    ) {
        let [lo, hi] = self.extent;
        let outside = |c: [i32; 2]| c[0] < lo[0] || c[0] > hi[0] || c[1] < lo[1] || c[1] > hi[1];
        if outside(scan) || parent_zone == 0 {
            return;
        }
        let scan_cell = self.get_cell(scan[0], scan[1]).unwrap();
        if parent_zone
            != self.zones.block_zone(
                LOCOMOTORSURFACE_GROUND,
                crusher,
                scan[0],
                scan[1],
                self.cells[scan_cell].zone,
            )
        {
            return;
        }
        // 1.04 only continues from cells that already hold info.
        if !self.has_info(scan_cell) || self.open(scan_cell) || self.closed(scan_cell) {
            return;
        }
        if parent_zone != self.cells[scan_cell].zone {
            return;
        }
        let adjacent = [scan[0] + delta[0], scan[1] + delta[1]];
        if outside(adjacent) {
            return;
        }
        let adj = self.get_cell(adjacent[0], adjacent[1]).unwrap();
        if self.on_list(adj) {
            return;
        }
        let parent_global =
            self.zones
                .effective_zone(LOCOMOTORSURFACE_GROUND, crusher, parent_zone);
        let new_zone = self.zones.block_zone(
            LOCOMOTORSURFACE_GROUND,
            crusher,
            adjacent[0],
            adjacent[1],
            self.cells[adj].zone,
        );
        if self
            .zones
            .effective_zone(LOCOMOTORSURFACE_GROUND, crusher, new_zone)
            != parent_global
        {
            return;
        }
        if examined.contains(&new_zone) {
            return;
        }
        self.allocate_info(scan_cell, scan);
        if !self.closed(scan_cell) && !self.open(scan_cell) {
            self.closed = self.put_on_closed_list(scan_cell, self.closed);
        }
        self.allocate_info(adj, adjacent);
        if self.has_info(adj) {
            let mut cur = self.cost_to_hier_goal(adj, parent) as i32;
            let rem = self.cost_to_hier_goal(adj, goal) as i32;
            if self.cells[adj].pinched || self.cells[scan_cell].pinched {
                cur += 2 * COST_ORTHOGONAL;
            } else {
                examined.push(new_zone);
            }
            let cost = (self.cost_so_far_value(parent) as i32 + cur) as u32;
            self.set_cost_so_far(adj, cost);
            let total = (self.cost_so_far_value(adj) as i32 + rem) as u32;
            self.set_total_cost(adj, total);
            self.set_parent(adj, parent);
            self.open = self.put_on_sorted_open_list(adj, self.open);
        }
    }

    fn find_hierarchical_path(
        &mut self,
        human: bool,
        surfaces: u32,
        from: [f32; 3],
        raw_to: [f32; 3],
        crusher: bool,
        closest_ok: bool,
    ) -> Option<Path> {
        if raw_to[0] == 0.0 && raw_to[1] == 0.0 {
            return None;
        }
        let mut to = raw_to;
        let mut clip_from = from;
        self.clip(&mut clip_from, &mut to);
        self.tunneling = false;
        // The goal on the destination's layer, the start on the start point's.
        let destination_layer = self.terrain.layer_for_destination(to);
        let (cell, _) = self.world_to_cell(to);
        let goal = self.get_cell_on(destination_layer, cell[0], cell[1])?;
        if !self.allocate_info(goal, cell) {
            return None;
        }
        let from_layer = self.terrain.layer_for_destination(from);
        let mut parent = self.get_clipped_cell_on(from_layer, clip_from);
        if parent != goal {
            let (start, _) = self.world_to_cell(clip_from);
            if !self.allocate_info(parent, start) {
                self.release_info(goal);
                return None;
            }
        }
        let z1 = self
            .zones
            .effective_zone(surfaces, false, self.cells[parent].zone);
        let z2 = self
            .zones
            .effective_zone(surfaces, false, self.cells[goal].zone);
        if z1 != z2 {
            self.release_info(goal);
            self.release_info(parent);
            return None;
        }
        self.start_pathfind(parent, goal);
        self.closed = NONE;
        let (gx, gy) = (self.x_index(goal), self.y_index(goal));
        // A goal on a bridge matches the layer's zone in any block.
        let (goal_block_zone, goal_block) = if self.cells[goal].layer == LAYER_GROUND {
            (
                self.zones
                    .block_zone(surfaces, crusher, gx, gy, self.cells[goal].zone),
                Some([gx / ZONE_BLOCK_SIZE, gy / ZONE_BLOCK_SIZE]),
            )
        } else {
            (self.cells[goal].zone, None)
        };
        self.open = parent as u32;
        // Starting on a bridge, the search continues from the ground cells at both of
        // its ends.
        let start_layer = self.cells[parent].layer;
        if start_layer != LAYER_GROUND
            && let Some(l) = self.layers.iter().find(|l| l.layer == start_layer)
        {
            let (ndx, to_ndx) = (l.start, l.end);
            if let (Some(end), Some(start)) = (
                self.get_cell(to_ndx[0], to_ndx[1]),
                self.get_cell(ndx[0], ndx[1]),
            ) {
                self.open = self.remove_from_open_list(parent, self.open);
                self.closed = self.put_on_closed_list(parent, self.closed);
                for (c, at) in [(start, ndx), (end, to_ndx)] {
                    self.allocate_info(c, at);
                    self.set_parent(c, parent);
                    let cur = self.cost_to_hier_goal(c, parent);
                    let rem = self.cost_to_hier_goal(c, goal);
                    self.set_cost_so_far(c, cur);
                    self.set_total_cost(c, rem);
                    self.open = self.put_on_sorted_open_list(c, self.open);
                }
            }
        }
        let mut closest = None;
        let mut closest_dist = 1000000.0f32 * 1000000.0;
        while self.open != NONE {
            parent = self.open as usize;
            self.open = self.remove_from_open_list(parent, self.open);
            let (px, py) = (self.x_index(parent), self.y_index(parent));
            let parent_zone = if self.cells[parent].layer == LAYER_GROUND {
                self.zones
                    .block_zone(surfaces, crusher, px, py, self.cells[parent].zone)
            } else {
                self.cells[parent].zone
            };
            let block = [px / ZONE_BLOCK_SIZE, py / ZONE_BLOCK_SIZE];
            let mut reached =
                parent_zone == goal_block_zone && goal_block.is_none_or(|b| b == block);
            if !reached && self.zones.interacts_with_bridge(px, py) {
                reached = self.hierarchical_bridges(
                    surfaces,
                    crusher,
                    parent,
                    goal,
                    parent_zone,
                    goal_block_zone,
                );
            }
            if reached {
                if parent != goal {
                    self.set_parent(goal, parent);
                }
                self.tunneling = false;
                let path = self.build_hierarchical_path(from, goal);
                if self.has_info(goal) && !self.closed(goal) && !self.open(goal) {
                    self.release_info(goal);
                }
                self.release_info(parent);
                self.clean_open_and_closed_lists();
                return Some(path);
            }
            let dx = (gx - px).abs() as f32;
            let dy = (gy - py).abs() as f32;
            let dist = dx * dx + dy * dy;
            if dist < closest_dist {
                closest = Some(parent);
                closest_dist = dist;
            }
            self.closed = self.put_on_closed_list(parent, self.closed);
            let extent = self.zones.extent;
            let half = ZONE_BLOCK_SIZE / 2;
            let sides = [
                (block[0] > 0, [-1, 0]),
                (block[0] < extent[0] - 1, [1, 0]),
                (block[1] > 0, [0, -1]),
                (block[1] < extent[1] - 1, [0, 1]),
            ];
            for (ok, delta) in sides {
                if !ok {
                    continue;
                }
                let mut examined = Vec::with_capacity(ZONE_BLOCK_SIZE as usize);
                for i in 1..=ZONE_BLOCK_SIZE {
                    let offset = if i & 1 != 0 { -(i >> 1) } else { i >> 1 };
                    let scan = if delta[0] != 0 {
                        let x = block[0] * ZONE_BLOCK_SIZE
                            + if delta[0] > 0 { ZONE_BLOCK_SIZE - 1 } else { 0 };
                        [x, block[1] * ZONE_BLOCK_SIZE + half + offset]
                    } else {
                        let y = block[1] * ZONE_BLOCK_SIZE
                            + if delta[1] > 0 { ZONE_BLOCK_SIZE - 1 } else { 0 };
                        [block[0] * ZONE_BLOCK_SIZE + half + offset, y]
                    };
                    let Some(c) = self.get_cell(scan[0], scan[1]) else {
                        continue;
                    };
                    if self.on_list(c)
                        && parent_zone
                            == self.zones.block_zone(
                                surfaces,
                                crusher,
                                scan[0],
                                scan[1],
                                self.cells[c].zone,
                            )
                    {
                        break;
                    }
                    if human {
                        let [lo, hi] = self.logical_extent;
                        if scan[0] < lo[0] || scan[0] > hi[0] || scan[1] < lo[1] || scan[1] > hi[1]
                        {
                            continue;
                        }
                    }
                    self.process_hierarchical_cell(
                        scan,
                        delta,
                        parent,
                        goal,
                        parent_zone,
                        &mut examined,
                        crusher,
                    );
                }
            }
        }
        if closest_ok && let Some(c) = closest {
            self.tunneling = false;
            let path = self.build_hierarchical_path(from, c);
            if self.has_info(goal) && !self.closed(goal) && !self.open(goal) {
                self.release_info(goal);
            }
            self.clean_open_and_closed_lists();
            return Some(path);
        }
        self.tunneling = false;
        self.release_info(goal);
        self.clean_open_and_closed_lists();
        None
    }

    /// findHierarchicalPath's bridge hop: a bridge with an end in the parent's block
    /// and zone links straight to the ground cell past its other end. True when the
    /// bridge layer itself is in the goal's block zone.
    fn hierarchical_bridges(
        &mut self,
        surfaces: u32,
        crusher: bool,
        parent: usize,
        goal: usize,
        parent_zone: u16,
        goal_block_zone: u16,
    ) -> bool {
        let block = [
            self.x_index(parent) / ZONE_BLOCK_SIZE,
            self.y_index(parent) / ZONE_BLOCK_SIZE,
        ];
        let in_block =
            |c: [i32; 2]| c[0] / ZONE_BLOCK_SIZE == block[0] && c[1] / ZONE_BLOCK_SIZE == block[1];
        let mut l = 0;
        while l < self.layers.len() {
            let layer = &self.layers[l];
            l += 1;
            if layer.destroyed {
                continue;
            }
            let (mut ndx, mut to) = (layer.start, layer.end);
            if !in_block(ndx) {
                (ndx, to) = (layer.end, layer.start);
            }
            if ndx[0] < 0 || ndx[1] < 0 || to[0] < 0 || to[1] < 0 || !in_block(ndx) {
                continue;
            }
            let layer_zone = layer.zone;
            let Some(start) = self.get_cell(ndx[0], ndx[1]) else {
                continue;
            };
            let bridge_zone =
                self.zones
                    .block_zone(surfaces, crusher, ndx[0], ndx[1], self.cells[start].zone);
            if bridge_zone != parent_zone {
                continue;
            }
            if layer_zone == goal_block_zone {
                return true;
            }
            let Some(cell) = self.get_cell(to[0], to[1]) else {
                continue;
            };
            if self.on_list(cell) {
                continue;
            }
            if start != parent {
                self.allocate_info(start, ndx);
                self.set_parent(start, parent);
                if !self.closed(start) && !self.open(start) {
                    self.closed = self.put_on_closed_list(start, self.closed);
                }
            }
            self.allocate_info(cell, to);
            self.set_parent(cell, start);
            let cur = self.cost_to_hier_goal(cell, start);
            let rem = self.cost_to_hier_goal(cell, goal);
            let cost = self.cost_so_far_value(start) + cur;
            self.set_cost_so_far(cell, cost);
            let total = self.cost_so_far_value(cell) + rem;
            self.set_total_cost(cell, total);
            self.open = self.put_on_sorted_open_list(cell, self.open);
        }
        false
    }

    fn build_hierarchical_path(&mut self, from: [f32; 3], goal: usize) -> Path {
        let mut path = Path::default();
        self.prepend_cells(&mut path, from, goal, true);
        let pos = path.nodes[0].pos;
        let span = ZONE_BLOCK_SIZE as f32 * CELL_SIZE;
        let (min, _) = self.world_to_cell([pos[0] - span, pos[1] - span, pos[2]]);
        let (max, _) = self.world_to_cell([pos[0] + span, pos[1] + span, pos[2]]);
        for i in min[0]..=max[0] {
            for j in min[1]..=max[1] {
                self.zones.set_passable(i, j, true);
            }
        }
        path
    }
}

const DELTA: [[i32; 2]; 8] = [
    [1, 0],
    [0, 1],
    [-1, 0],
    [0, -1],
    [1, 1],
    [-1, 1],
    [-1, -1],
    [1, -1],
];
const ADJACENT: [usize; 5] = [0, 1, 2, 3, 0];
/// Original `ClipLine2D` (Cohen-Sutherland style, integer arithmetic).
fn clip_line_2d(p1: [i32; 2], p2: [i32; 2], region: [[i32; 2]; 2]) -> Option<([i32; 2], [i32; 2])> {
    const LEFT: i32 = 1;
    const RIGHT: i32 = 2;
    const BOTTOM: i32 = 4;
    const TOP: i32 = 8;
    let (left, right, top, bottom) = (region[0][0], region[1][0], region[0][1], region[1][1]);
    let code = |x: i32, y: i32| {
        let mut c = if x < left {
            LEFT
        } else if x > right {
            RIGHT
        } else {
            0
        };
        if y < top {
            c |= TOP;
        } else if y > bottom {
            c |= BOTTOM;
        }
        c
    };
    let (mut x1, mut y1, mut x2, mut y2) = (p1[0], p1[1], p2[0], p2[1]);
    let (c1, c2) = (code(x1, y1), code(x2, y2));
    if c1 | c2 == 0 {
        return Some((p1, p2));
    }
    if c1 & c2 != 0 {
        return None;
    }
    let step = |num: i32, mul: i32, diff: i32| num.wrapping_mul(mul) / diff;
    if c1 != 0 {
        if c1 & TOP != 0 {
            let diff = y2 - y1;
            if diff == 0 {
                return None;
            }
            x1 += step(x2 - x1, top - y1, diff);
            y1 = top;
        } else if c1 & BOTTOM != 0 {
            let diff = y2 - y1;
            if diff == 0 {
                return None;
            }
            x1 += step(x2 - x1, bottom - y1, diff);
            y1 = bottom;
        }
        if x1 > right {
            let diff = x2 - x1;
            if diff == 0 {
                return None;
            }
            y1 += step(y2 - y1, right - x1, diff);
            x1 = right;
        } else if x1 < left {
            let diff = x2 - x1;
            if diff == 0 {
                return None;
            }
            y1 += step(y2 - y1, left - x1, diff);
            x1 = left;
        }
    }
    if c2 != 0 {
        if c2 & TOP != 0 {
            let diff = y2 - y1;
            if diff == 0 {
                return None;
            }
            x2 += step(x2 - x1, top - y2, diff);
            y2 = top;
        } else if c2 & BOTTOM != 0 {
            let diff = y2 - y1;
            if diff == 0 {
                return None;
            }
            x2 += step(x2 - x1, bottom - y2, diff);
            y2 = bottom;
        }
        if x2 > right {
            let diff = x2 - x1;
            if diff == 0 {
                return None;
            }
            y2 += step(y2 - y1, right - x2, diff);
            x2 = right;
        } else if x2 < left {
            let diff = x2 - x1;
            if diff == 0 {
                return None;
            }
            y2 += step(y2 - y1, left - x2, diff);
            x2 = left;
        }
    }
    let visible = x1 >= left
        && x1 <= right
        && y1 >= top
        && y1 <= bottom
        && x2 >= left
        && x2 <= right
        && y2 >= top
        && y2 <= bottom;
    visible.then_some(([x1, y1], [x2, y2]))
}
