//! Original ground Pathfinder search: zone equivalencies, the hierarchical block
//! pass, A* `findPath`, `buildActualPath` and `Path::optimize`.
//!
//! Scope: one ground layer over the static classified grid. Unit goal/position
//! occupancy, obstacles, bridges, walls and attack/closest/patch searches are not
//! ported; their cell state stays empty, so those original branches cannot trigger.
use crate::pathfinding::*;
use crate::terrain::Terrain;
use std::sync::Arc;

const NONE: u32 = u32::MAX;
const CELL_INFOS_TO_ALLOCATE: usize = 30000;
const COST_ORTHOGONAL: i32 = 10;
const COST_DIAGONAL: i32 = 14;
const ZONE_BLOCK_SIZE: i32 = 10;
const MAX_ZONES: usize = 24000;
const LAYER_COUNT: usize = 16; // LAYER_INVALID..=LAYER_LAST, all unused here.
pub const LAYER_INVALID: u8 = 0;
pub const LAYER_GROUND: u8 = 1;
const NO_UNITS: u8 = 0;

/// REAL_TO_INT_FLOOR, as approximated by the shared terrain oracle (floorf).
fn floor_int(x: f32) -> i32 {
    x.floor() as i32
}

#[derive(Debug, Clone, Copy)]
struct Info {
    next_open: u32,
    prev_open: u32,
    path_parent: u32, // also the free-list link, as in the original pool
    cell: u32,
    total_cost: u16,
    cost_so_far: u16,
    pos: [i32; 2],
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
    blocked_by_ally: false,
    open: false,
    closed: false,
};

#[derive(Debug, Clone, Copy)]
struct Cell {
    info: u32,
    zone: u16, // 14-bit field
    pinched: bool,
    kind: u8,
    flags: u8, // goal/position occupancy is unported; always NO_UNITS
}
impl Cell {
    fn set_zone(&mut self, zone: i32) {
        self.zone = (zone as u16) & 0x3fff;
    }
}

#[derive(Debug, Clone, Default)]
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
/// crusherGround needs fence obstacles; obstacles are not classified here.
fn crusher_ground(_target: u8, _source: u8) -> bool {
    false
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
    fn calculate(&mut self, cells: &[Cell], height: usize, lo: [i32; 2], hi: [i32; 2]) {
        let at = |x: i32, y: i32| &cells[x as usize * height + y as usize];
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
                    if crusher_ground(t.kind, s.kind) {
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

#[derive(Debug, Clone, Default)]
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
    fn calculate(&mut self, cells: &mut [Cell], height: usize, hi: [i32; 2]) -> Result<(), String> {
        let idx = |x: i32, y: i32| x as usize * height + y as usize;
        self.max_zone = 1;
        let mut equiv: Vec<u16> = (0..MAX_ZONES as u32).map(|i| i as u16).collect();
        let mut layer_zones = [0i32; LAYER_COUNT];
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
        for c in cells.iter_mut() {
            let z = collapsed[c.zone as usize];
            c.set_zone(z);
        }
        // Every unused layer still takes a fresh zone (collapsed[0] == 0).
        for z in &mut layer_zones {
            *z = self.max_zone as i32;
            self.max_zone += 1;
        }
        self.allocate_zones();
        for bx in 0..count[0] {
            for by in 0..count[1] {
                let (lo, bhi) = bounds(bx, by);
                self.blocks[(bx * self.extent[1] + by) as usize]
                    .calculate(&*cells, height, lo, bhi);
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
                    if crusher_ground(t, s) {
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
        Ok(())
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
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Mover {
    pub bounding_radius: f32,
    pub crusher: bool,
    /// Controlling player is not PLAYER_COMPUTER.
    pub human: bool,
    pub surfaces: u32,
    pub downhill_only: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PathNode {
    pub pos: [f32; 3],
    pub layer: u8,
    pub can_optimize: bool,
    pub next_optimized: Option<usize>,
    pub next_optimized_dist: f32,
    pub next_optimized_dir: [f32; 2],
}
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Path {
    pub nodes: Vec<PathNode>,
    pub optimized: bool,
    pub blocked_by_ally: bool,
}
impl Path {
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
        let n = &mut self.nodes[node];
        n.next_optimized = next;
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
}

pub struct Pathfinder {
    terrain: Arc<Terrain>,
    cells: Vec<Cell>,
    height: usize,
    extent: [[i32; 2]; 2],
    logical_extent: [[i32; 2]; 2],
    infos: Vec<Info>,
    first_free: u32,
    open: u32,
    closed: u32,
    tunneling: bool,
    cumulative_cells: i32,
    zones: ZoneManager,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ZoneReport {
    pub max_zone: u16,
    pub cell_zones: Vec<u16>,
    /// ground-cliff, ground-water, ground-rubble, terrain, crusher, hierarchical
    pub zones: Vec<[u16; 6]>,
    /// first zone, zone count, then per-zone [cliff, water, rubble, crusher]
    pub blocks: Vec<(u16, u16, Vec<[u16; 4]>)>,
}

impl Pathfinder {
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
            })
            .collect();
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
        zones.calculate(&mut cells, height, hi)?;
        let terrain = grid.terrain().clone();
        // processPathfindQueue's per-frame logical extent from TerrainLogic::getExtent.
        let e = terrain.info().extent;
        let logical_extent = [
            [
                floor_int(e.lo[0] / CELL_SIZE),
                floor_int(e.lo[1] / CELL_SIZE),
            ],
            [
                floor_int(e.hi[0] / CELL_SIZE) - 1,
                floor_int(e.hi[1] / CELL_SIZE) - 1,
            ],
        ];
        Ok(Self {
            terrain,
            cells,
            height,
            extent: summary.bounds,
            logical_extent,
            infos,
            first_free: 0,
            open: NONE,
            closed: NONE,
            tunneling: false,
            cumulative_cells: 0,
            zones,
        })
    }

    pub fn zone_report(&self) -> ZoneReport {
        let z = &self.zones;
        ZoneReport {
            max_zone: z.max_zone,
            cell_zones: self.cells.iter().map(|c| c.zone).collect(),
            zones: (0..z.max_zone as usize)
                .map(|i| {
                    [
                        z.ground_cliff[i],
                        z.ground_water[i],
                        z.ground_rubble[i],
                        z.terrain[i],
                        z.crusher[i],
                        z.hierarchical[i],
                    ]
                })
                .collect(),
            blocks: z
                .blocks
                .iter()
                .map(|b| {
                    let n = if b.num_zones > 1 {
                        b.num_zones as usize
                    } else {
                        0
                    };
                    (
                        b.first_zone,
                        b.num_zones,
                        (0..n)
                            .map(|i| {
                                [
                                    b.ground_cliff[i],
                                    b.ground_water[i],
                                    b.ground_rubble[i],
                                    b.crusher[i],
                                ]
                            })
                            .collect(),
                    )
                })
                .collect(),
        }
    }
    /// Zone-block passable flags left by the last search (x-major).
    pub fn passable_blocks(&self) -> Vec<bool> {
        self.zones
            .blocks
            .iter()
            .map(|b| b.marked_passable)
            .collect()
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
    pub fn cumulative_cells(&self) -> i32 {
        self.cumulative_cells
    }

    // ---- cell access -------------------------------------------------------
    fn get_cell(&self, x: i32, y: i32) -> Option<usize> {
        let [lo, hi] = self.extent;
        (x >= lo[0] && x <= hi[0] && y >= lo[1] && y <= hi[1])
            .then(|| x as usize * self.height + y as usize)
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
    fn get_clipped_cell(&self, pos: [f32; 3]) -> usize {
        let (c, _) = self.world_to_cell(pos);
        self.get_cell(c[0], c[1]).unwrap()
    }
    fn ground_height(&self, x: f32, y: f32) -> f32 {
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
        let total = self.cost_to_goal(cell, goal);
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
            let mut c = list;
            let mut last = NONE;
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
        self.infos[me].open = false;
        self.infos[me].next_open = NONE;
        self.infos[me].prev_open = NONE;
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
        // Obstacle presence/fences need object footprints, which are unported.
        let _ = crusher;
        cell.is_some_and(|c| surfaces(self.cells[c].kind) & acceptable != 0)
    }
    /// validMovementPosition(pos): REAL_TO_INT truncation, unlike worldToCell.
    pub fn valid_movement_position(&self, crusher: bool, surfaces: u32, pos: [f32; 3]) -> bool {
        let (x, y) = ((pos[0] / CELL_SIZE) as i32, (pos[1] / CELL_SIZE) as i32);
        self.valid_movement_cell(crusher, surfaces, self.get_cell(x, y))
    }
    fn radius_and_center(mover: &Mover) -> (i32, bool) {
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
    /// checkForMovement with empty occupancy: only off-map cells refuse movement.
    fn check_for_movement(&self, cell: [i32; 2], radius: i32, center: bool) -> bool {
        let above = radius + center as i32;
        for i in cell[0] - radius..cell[0] + above {
            for j in cell[1] - radius..cell[1] + above {
                match self.get_cell(i, j) {
                    None => return false,
                    Some(c) => debug_assert_eq!(self.cells[c].flags, NO_UNITS),
                }
            }
        }
        true
    }
    /// checkDestination for a ground unit with empty occupancy.
    fn check_destination(&self, cell: [i32; 2], radius: i32, center: bool) -> bool {
        let above = radius + center as i32;
        for i in cell[0] - radius..cell[0] + above {
            for j in cell[1] - radius..cell[1] + above {
                let Some(c) = self.get_cell(i, j) else {
                    return false;
                };
                if matches!(
                    self.cells[c].kind,
                    CELL_IMPASSABLE | CELL_OBSTACLE | CELL_BRIDGE_IMPASSABLE
                ) {
                    return false;
                }
            }
        }
        true
    }

    // ---- line iteration ---------------------------------------------------
    fn iterate_cells_along_line(
        &mut self,
        start: [i32; 2],
        end: [i32; 2],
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
            let Some(mut to) = self.get_cell(x, y) else {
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
                let Some(t) = self.get_cell(x, y) else {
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
    fn is_line_passable(
        &mut self,
        mover: &Mover,
        start: [f32; 3],
        end: [f32; 3],
        allow_pinched: bool,
    ) -> bool {
        let (radius, center) = Self::radius_and_center(mover);
        let (s, _) = self.world_to_cell(start);
        let (e, _) = self.world_to_cell(end);
        let surfaces = mover.surfaces;
        self.iterate_cells_along_line(s, e, |pf, from, to, x, y| {
            if !pf.check_for_movement([x, y], radius, center) {
                return 1;
            }
            if !allow_pinched && pf.cells[to].pinched {
                return 1;
            }
            let _ = from; // ground layer only: no same-layer bridge shortcut
            if !pf.valid_movement_cell(mover.crusher, surfaces, Some(to)) {
                return 1;
            }
            0
        }) == 0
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

    // ---- searches ---------------------------------------------------------
    /// `clientSafeQuickDoesPathExist`: zone-equivalence screen.
    pub fn quick_does_path_exist(&self, surfaces: u32, from: [f32; 3], to: [f32; 3]) -> bool {
        if !self.valid_movement_position(false, surfaces, to) {
            return false;
        }
        let parent = self.get_clipped_cell(from);
        let goal = self.get_clipped_cell(to);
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
    pub fn find_path(&mut self, mover: &Mover, from: [f32; 3], to: [f32; 3]) -> Option<Path> {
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
        self.internal_find_path(mover, from, to)
    }

    fn internal_find_path(
        &mut self,
        mover: &Mover,
        from: [f32; 3],
        raw_to: [f32; 3],
    ) -> Option<Path> {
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
        let goal = self.get_cell_at(to)?;
        let (cell, _) = self.world_to_cell(to);
        if !self.check_destination(cell, radius, center) {
            return None;
        }
        let (start_ndx, _) = self.world_to_cell(clip_from);
        let mut parent = self.get_clipped_cell(clip_from);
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
        // Goal obstacles and tunneling re-zone through terrain zones; obstacles are
        // not classified, so tunneling can only come from an invalid start below.
        if z1 != z2 {
            self.release_info(goal);
            self.release_info(parent);
            return None;
        }
        if !self.valid_movement_position(crusher, mover.surfaces, to) {
            self.tunneling = false;
            self.release_info(goal);
            self.release_info(parent);
            return None;
        }
        if !self.valid_movement_position(crusher, mover.surfaces, from) {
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
                let path = self.build_actual_path(mover, from, goal, center);
                self.release_info(parent);
                self.clean_open_and_closed_lists();
                return Some(path);
            }
            self.closed = self.put_on_closed_list(parent, self.closed);
            // checkChangeLayers: ground cells connect to no layer.
            self.examine_neighboring_cells(parent, goal, mover, center, radius, start_ndx);
        }
        self.tunneling = false;
        self.release_info(goal);
        self.clean_open_and_closed_lists();
        None
    }

    fn examine_neighboring_cells(
        &mut self,
        parent: usize,
        goal: usize,
        mover: &Mover,
        center: bool,
        radius: i32,
        start: [i32; 2],
    ) -> i32 {
        let crusher = mover.crusher;
        let surfaces = mover.surfaces;
        if !self.tunneling && !mover.downhill_only {
            let s = [self.x_index(parent), self.y_index(parent)];
            let e = [self.x_index(goal), self.y_index(goal)];
            let human = mover.human;
            self.iterate_cells_along_line(s, e, |pf, from, to, x, y| {
                if pf.tunneling {
                    return 1;
                }
                let Some(from) = from else { return 0 };
                if !pf.valid_movement_cell(crusher, surfaces, Some(to)) {
                    return 1;
                }
                if !pf.zones.is_passable(x, y) {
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
                if !pf.check_for_movement([x, y], radius, center) {
                    return 1;
                }
                let new_cost =
                    (pf.cost_so_far_value(from) as f32 + 0.5 * COST_ORTHOGONAL as f32) as u32;
                if pf.cells[to].kind == CELL_CLIFF {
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
        let mut flags = [false; 8];
        let mut count = 0;
        let px = self.x_index(parent);
        let py = self.y_index(parent);
        for i in 0..8 {
            flags[i] = false;
            let coord = [px + DELTA[i][0], py + DELTA[i][1]];
            let Some(new) = self.get_cell(coord[0], coord[1]) else {
                continue;
            };
            let not_zone_passable = !self.zones.is_passable(coord[0], coord[1]);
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
            if !self.valid_movement_cell(crusher, surfaces, Some(new)) {
                movement_valid = false;
                // Dozer obstacle allowance needs obstacles, which are unported.
                if !self.tunneling {
                    continue;
                }
            }
            flags[i] = true;
            let dx = (coord[0] - start[0]).abs();
            let dy = (coord[1] - start[1]).abs();
            if !self.check_for_movement(coord, radius, center) {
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
            let _ = (dx, dy); // ally-moving cost needs occupancy
            let mut new_cost = self.cost_so_far(new, parent);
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
            let mut remaining = self.cost_to_goal(new, goal);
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
        count
    }

    fn adjust_coord_to_cell(&self, x: i32, y: i32, center: bool) -> [f32; 3] {
        let (px, py) = if center {
            ((x as f32 + 0.5) * CELL_SIZE, (y as f32 + 0.5) * CELL_SIZE)
        } else {
            // (Real)x + 0.05 is a double expression; verified equal under x87 single precision.
            (
                ((x as f32 as f64 + 0.05) as f32) * CELL_SIZE,
                ((y as f32 as f64 + 0.05) as f32) * CELL_SIZE,
            )
        };
        [px, py, self.ground_height(px, py)]
    }

    fn prepend_cells(&mut self, path: &mut Path, from: [f32; 3], goal: usize, center: bool) {
        let goal_null = self.parent_cell(goal).is_none();
        let mut cell = goal;
        let mut prev: Option<usize> = None;
        while let Some(parent) = self.parent_cell(cell) {
            let (x, y) = (self.x_index(cell), self.y_index(cell));
            self.zones.set_passable(x, y, true);
            let pos = self.adjust_coord_to_cell(x, y, center);
            if let Some(p) = prev
                && x == self.x_index(p)
                && y == self.y_index(p)
            {
                path.nodes[0].layer = LAYER_GROUND;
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
            path.prepend(pos, LAYER_GROUND);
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
        if goal_null {
            let pos = self.adjust_coord_to_cell(x, y, center);
            path.prepend(pos, LAYER_GROUND);
        }
        if from[0] != path.nodes[0].pos[0] || from[1] != path.nodes[0].pos[1] {
            path.prepend(from, LAYER_GROUND);
        }
    }

    fn build_actual_path(
        &mut self,
        mover: &Mover,
        from: [f32; 3],
        goal: usize,
        center: bool,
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
        self.optimize(&mut path, mover);
        path
    }

    /// `Path::optimize` for a ground-layer path.
    fn optimize(&mut self, path: &mut Path, mover: &Mover) {
        let last = path.nodes.len() - 1;
        let mut anchor = 0;
        while anchor != last {
            let mut optimized = false;
            let mut node = anchor + 1;
            // All nodes share the ground layer, so only canOptimize stops the scan.
            while node < last {
                if !path.nodes[node].can_optimize {
                    break;
                }
                node += 1;
            }
            while node != anchor {
                let (a, n) = (path.nodes[anchor].pos, path.nodes[node].pos);
                let mut passable = self.is_line_passable(mover, a, n, false);
                if let Some(c) = self.get_cell_at(n)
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
                    let steps = |pf: &Path, f: &dyn Fn([f32; 3], [f32; 3]) -> bool| {
                        (anchor + 1..node).all(|t| f(pf.nodes[t].pos, pf.nodes[t + 1].pos))
                    };
                    if dx == 0 {
                        might = steps(path, &|p, q| (q[0] - p[0]) as i32 == 0);
                        if node - 1 > anchor {
                            dx = (path.nodes[anchor + 2].pos[0] - path.nodes[anchor + 1].pos[0])
                                as i32;
                        }
                    }
                    if dy == 0 {
                        might = steps(path, &|p, q| (q[1] - p[1]) as i32 == 0);
                        if node - 1 > anchor {
                            dy = (path.nodes[anchor + 2].pos[1] - path.nodes[anchor + 1].pos[1])
                                as i32;
                        }
                    }
                    if dx == dy {
                        might = steps(path, &|p, q| (q[1] - p[1]) as i32 == (q[0] - p[0]) as i32);
                        if node - 1 > anchor {
                            dx = (path.nodes[anchor + 2].pos[0] - path.nodes[anchor + 1].pos[0])
                                as i32;
                            dy = (path.nodes[anchor + 2].pos[1] - path.nodes[anchor + 1].pos[1])
                                as i32;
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
        let (cell, _) = self.world_to_cell(to);
        let goal = self.get_cell(cell[0], cell[1])?;
        if !self.allocate_info(goal, cell) {
            return None;
        }
        let mut parent = self.get_clipped_cell(clip_from);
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
        let goal_block_zone =
            self.zones
                .block_zone(surfaces, crusher, gx, gy, self.cells[goal].zone);
        let goal_block = [gx / ZONE_BLOCK_SIZE, gy / ZONE_BLOCK_SIZE];
        self.open = parent as u32;
        let mut closest = None;
        let mut closest_dist = 1000000.0f32 * 1000000.0;
        while self.open != NONE {
            parent = self.open as usize;
            self.open = self.remove_from_open_list(parent, self.open);
            let (px, py) = (self.x_index(parent), self.y_index(parent));
            let parent_zone =
                self.zones
                    .block_zone(surfaces, crusher, px, py, self.cells[parent].zone);
            let block = [px / ZONE_BLOCK_SIZE, py / ZONE_BLOCK_SIZE];
            let reached = parent_zone == goal_block_zone && block == goal_block;
            // interactsWithBridge is always false: no bridge layers exist.
            debug_assert!(!self.zones.interacts_with_bridge(px, py));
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
