//! Source-derived PartitionManager position/coverage lifecycle and broad phase.
//! Narrow-phase collision, onCollide, fog/ghosts and shroud are explicit boundaries.
use rgenerals_compat::checksum::Crc;
use rgenerals_compat::numeric::{real_to_int_ceil, real_to_int_floor};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// `HUGE_DIST` (PartitionManager.h).
pub const HUGE_DIST: f32 = 1_000_000.0;
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
pub enum Shape {
    Sphere,
    Cylinder,
    Box,
}
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Geometry {
    pub shape: Shape,
    pub small: bool,
    pub major: f32,
    pub minor: f32,
}
impl Geometry {
    /// GeometryInfo takes any radius; a negative one (a mod's detection dummy) covers
    /// its center cell only.
    fn valid(self) -> bool {
        [self.major, self.minor]
            .iter()
            .all(|v| v.is_finite() && *v <= 10_000.0)
    }
}
#[derive(Debug, Clone, Serialize, PartialEq, serde::Deserialize)]
pub struct Config {
    pub lo: [f32; 2],
    pub hi: [f32; 2],
    pub cell_size: f32,
    pub counts: [i32; 2],
}
#[derive(Debug, Clone, Serialize, PartialEq, serde::Deserialize)]
pub struct Entry {
    pub id: u32,
    pub position: [f32; 3],
    pub angle: f32,
    pub geometry: Geometry,
    pub immobile: bool,
    /// COI allocation order, never sorted by cell coordinates.
    pub cells: Vec<[i32; 2]>,
    pub center_cell: Option<[i32; 2]>,
    /// Original DirtyStatus: 0 clean, 1 collision only, 2 cells and collision.
    pub dirty: u8,
}
#[derive(Debug, Clone, Serialize, PartialEq, serde::Deserialize)]
pub struct CellChange {
    pub id: u32,
    pub from: Option<[i32; 2]>,
    pub to: Option<[i32; 2]>,
}
#[derive(Debug, Clone, Default, Serialize, PartialEq, serde::Deserialize)]
pub struct Update {
    pub processed: Vec<u32>,
    pub cell_changes: Vec<CellChange>,
    /// Deduplicated unordered pairs, retaining first encounter orientation and
    /// reverse insertion order (PartitionContactList's prepend).
    pub possible_contacts: Vec<[u32; 2]>,
}
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Cell {
    pub at: [i32; 2],
    /// Cell COI linked-list order, newest coverage first.
    pub objects: Vec<u32>,
}
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Report {
    pub config: Config,
    pub objects: Vec<Entry>,
    pub cells: Vec<Cell>,
    pub dirty_order: Vec<u32>,
    pub last_update: Update,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct Partition {
    config: Config,
    inv: f32,
    entries: BTreeMap<u32, Entry>,
    master: Vec<u32>,
    dirty: Vec<u32>,
    // Sparse storage preserves row-major cell identity and per-cell list order.
    #[serde(with = "crate::pairs")]
    cells: BTreeMap<[i32; 2], Vec<u32>>,
    /// Which grid cells (row-major) hold any object, so range scans skip empty cells
    /// without searching `cells`; empty (after loading) means unknown.
    #[serde(skip)]
    occupied: Vec<bool>,
    last_update: Update,
    /// FASTER_GCO m_radiusVec: cell offsets by minimum possible distance in cells.
    radius_vec: std::sync::Arc<Vec<Vec<[i32; 2]>>>,
    /// PM_CACHE_TERRAIN_HEIGHT: per cell `[lowest, highest]` ground height, row-major.
    terrain: Option<std::sync::Arc<Vec<[f32; 2]>>>,
}
impl Partition {
    pub fn new(lo: [f32; 2], mut hi: [f32; 2], cell_size: f32) -> Result<Self, String> {
        if !lo
            .into_iter()
            .chain(hi)
            .chain([cell_size])
            .all(f32::is_finite)
            || lo.into_iter().chain(hi).any(|v| v.abs() > 100_000.0)
        {
            return Err("invalid partition extents/cell size".into());
        }
        let cell_size = cell_size.max(1.0);
        // Original init uses double division followed by Real assignment.
        let inv = (1.0_f64 / cell_size as f64) as f32;
        for i in 0..2 {
            if hi[i] - lo[i] < 1.0 {
                hi[i] = lo[i] + 1.0;
            }
        }
        let counts = std::array::from_fn(|i| real_to_int_ceil((hi[i] - lo[i]) * inv));
        if i64::from(counts[0]) * i64::from(counts[1]) > 4_000_000 {
            return Err("partition grid exceeds host limit".into());
        }
        Ok(Self {
            radius_vec: std::sync::Arc::new(radius_vec(cell_size, counts)),
            config: Config {
                lo,
                hi,
                cell_size,
                counts,
            },
            inv,
            entries: BTreeMap::new(),
            master: vec![],
            dirty: vec![],
            cells: BTreeMap::new(),
            occupied: vec![false; (counts[0] * counts[1]) as usize],
            last_update: Update::default(),
            terrain: None,
        })
    }
    /// `calcHeights` for every cell, as `PartitionManager::init` caches them.
    pub fn cache_terrain(&mut self, ground: impl Fn(f32, f32) -> f32) {
        let size = self.config.cell_size;
        let [cols, rows] = self.config.counts;
        let steps = (size / 10.0).ceil();
        let step = size / steps;
        let mut heights = Vec::with_capacity((cols * rows) as usize);
        for y in 0..rows {
            for x in 0..cols {
                let xbase = self.config.lo[0] + (x as f32 * size);
                let ybase = self.config.lo[1] + (y as f32 * size);
                let (mut lo, mut hi) = (HUGE_DIST, -HUGE_DIST);
                let mut yy = 0.0f32;
                while yy <= size {
                    let mut xx = 0.0f32;
                    while xx <= size {
                        let h = ground(xbase + xx, ybase + yy);
                        lo = lo.min(h);
                        hi = hi.max(h);
                        xx += step;
                    }
                    yy += step;
                }
                heights.push([lo, hi]);
            }
        }
        self.terrain = Some(std::sync::Arc::new(heights));
    }
    /// `iterateCellsAlongLine` (Bresenham): the cells inside the grid, in walk order.
    pub fn cells_along_line(&self, a: [f32; 2], b: [f32; 2]) -> Vec<[i32; 2]> {
        let start = self.world_to_cell(a);
        let end = self.world_to_cell(b);
        let delta = [(end[0] - start[0]).abs(), (end[1] - start[1]).abs()];
        let (mut x, mut y) = (start[0], start[1]);
        let step = |d: i32| if d >= 0 { 1 } else { -1 };
        let (mut xinc1, mut xinc2) = (step(end[0] - start[0]), step(end[0] - start[0]));
        let (mut yinc1, mut yinc2) = (step(end[1] - start[1]), step(end[1] - start[1]));
        let (den, mut num, numadd, pixels);
        if delta[0] >= delta[1] {
            xinc1 = 0;
            yinc2 = 0;
            den = delta[0];
            num = delta[0] / 2;
            numadd = delta[1];
            pixels = delta[0];
        } else {
            xinc2 = 0;
            yinc1 = 0;
            den = delta[1];
            num = delta[1] / 2;
            numadd = delta[0];
            pixels = delta[1];
        }
        let mut cells = vec![];
        for _ in 0..=pixels {
            if self.valid_cell([x, y]) {
                cells.push([x, y]);
            }
            num += numadd;
            if num >= den {
                num -= den;
                x += xinc1;
                y += yinc1;
            }
            x += xinc2;
            y += yinc2;
        }
        cells
    }
    /// `estimateTerrainExtremesAlongLine`: `[lowest, highest]` cached ground height
    /// over the cells the line crosses, or `None` when none are on the map.
    pub fn terrain_extremes_along_line(&self, a: [f32; 2], b: [f32; 2]) -> Option<[f32; 2]> {
        let heights = self.terrain.as_ref()?;
        let cols = self.config.counts[0];
        let mut extremes = [HUGE_DIST, -HUGE_DIST];
        let mut valid = false;
        for [x, y] in self.cells_along_line(a, b) {
            let [lo, hi] = heights[(y * cols + x) as usize];
            valid = true;
            extremes[0] = extremes[0].min(lo);
            extremes[1] = extremes[1].max(hi);
        }
        valid.then_some(extremes)
    }
    /// worldToCellDist (REAL_TO_INT_CEIL).
    /// The cell grid: counts, low corner and 1 / cell size.
    pub fn grid(&self) -> ([i32; 2], [f32; 2], f32) {
        (self.config.counts, self.config.lo, self.inv)
    }
    /// A fresh per-player shroud over these cells.
    pub fn shroud(&self, persist: u32) -> crate::shroud::Shroud {
        crate::shroud::Shroud::new(self.config.counts, self.config.lo, self.inv, persist)
    }
    pub fn world_to_cell_dist(&self, w: f32) -> i32 {
        real_to_int_ceil(w * self.inv)
    }
    pub fn world_to_cell(&self, p: [f32; 2]) -> [i32; 2] {
        std::array::from_fn(|i| real_to_int_floor((p[i] - self.config.lo[i]) * self.inv))
    }
    fn valid_cell(&self, c: [i32; 2]) -> bool {
        (0..self.config.counts[0]).contains(&c[0]) && (0..self.config.counts[1]).contains(&c[1])
    }
    pub fn cell_objects(&self, c: [i32; 2]) -> &[u32] {
        if let Some(i) = self.occupancy(c)
            && !self.occupied[i]
        {
            return &[];
        }
        self.cells.get(&c).map_or(&[], Vec::as_slice)
    }
    /// The cell's index in `occupied`, while it is known.
    fn occupancy(&self, c: [i32; 2]) -> Option<usize> {
        let index = (c[1] * self.config.counts[0] + c[0]) as usize;
        (!self.occupied.is_empty() && self.valid_cell(c)).then_some(index)
    }
    /// FASTER_GCO getClosestObjects, single-result FROM_BOUNDINGSPHERE_2D.
    /// Narrow distance/filter services read live objects; COIs can still be dirty.
    /// Stop after the first successful radius, retain first encounter on ties.
    pub fn closest(
        &self,
        id: u32,
        position: [f32; 3],
        range: f32,
        mut distance: impl FnMut(u32) -> Option<f32>,
        mut allow: impl FnMut(u32) -> bool,
    ) -> Option<u32> {
        let center = self.world_to_cell([position[0], position[1]]);
        let max = self
            .world_to_cell_dist(range)
            .min(self.radius_vec.len() as i32 - 1);
        let mut seen = BTreeSet::new();
        let mut closest = None;
        let mut best = range * range;
        for radius in 0..=max {
            for offset in &self.radius_vec[radius as usize] {
                for &other in self.cell_objects([center[0] + offset[0], center[1] + offset[1]]) {
                    if other == id || !seen.insert(other) {
                        continue;
                    }
                    let Some(d) = distance(other) else {
                        continue;
                    };
                    if d < best && allow(other) {
                        closest = Some(other);
                        best = d;
                    }
                }
            }
            if closest.is_some() {
                break;
            }
        }
        closest
    }
    /// FASTER_GCO `getClosestObjects` with an iterator: every object whose
    /// `distance` (squared) is below `range`², in encounter order. The iterator the
    /// original returns lists the last encountered first.
    pub fn in_range(
        &self,
        position: [f32; 3],
        range: f32,
        mut distance: impl FnMut(u32) -> Option<f32>,
    ) -> Vec<(u32, f32)> {
        let center = self.world_to_cell([position[0], position[1]]);
        let max = self
            .world_to_cell_dist(range)
            .min(self.radius_vec.len() as i32 - 1);
        let mut seen = BTreeSet::new();
        let mut found = vec![];
        for radius in 0..=max {
            for offset in &self.radius_vec[radius as usize] {
                for &other in self.cell_objects([center[0] + offset[0], center[1] + offset[1]]) {
                    if !seen.insert(other) {
                        continue;
                    }
                    if let Some(d) = distance(other)
                        && d < range * range
                    {
                        found.push((other, d));
                    }
                }
            }
        }
        found
    }
    pub fn entry(&self, id: u32) -> Option<&Entry> {
        self.entries.get(&id)
    }
    pub fn register(
        &mut self,
        id: u32,
        position: [f32; 3],
        angle: f32,
        geometry: Geometry,
        immobile: bool,
    ) -> Result<(), String> {
        if self.entries.contains_key(&id) {
            return Ok(());
        }
        if !geometry.valid() || !valid_transform(position, angle) {
            return Err("invalid partition geometry/transform".into());
        }
        // Bound work for malformed host data, not a stock geometry restriction.
        if self.capacity(geometry) > 1_000_000 {
            return Err("partition coverage exceeds host limit".into());
        }
        self.entries.insert(
            id,
            Entry {
                id,
                position,
                angle,
                geometry,
                immobile,
                cells: vec![],
                center_cell: None,
                dirty: 0,
            },
        );
        self.master.insert(0, id);
        self.make_dirty(id, true)?;
        Ok(())
    }
    /// Literal Object::reactToTransformChange thresholds: compare with the
    /// previous transform, including Z; tiny successive changes do not accumulate.
    pub fn set_transform(&mut self, id: u32, position: [f32; 3], angle: f32) -> Result<(), String> {
        if !valid_transform(position, angle) {
            return Err("invalid partition transform".into());
        }
        let e = self
            .entries
            .get_mut(&id)
            .ok_or("missing partition object")?;
        let changed = transform_changed(e.position, e.angle, position, angle);
        e.position = position;
        e.angle = angle;
        if changed {
            self.make_dirty(id, true)?;
        }
        Ok(())
    }
    pub fn make_dirty(&mut self, id: u32, cells: bool) -> Result<(), String> {
        let e = self
            .entries
            .get_mut(&id)
            .ok_or("missing partition object")?;
        if e.dirty == 0 {
            self.dirty.insert(0, id);
        }
        if cells {
            e.dirty = 2;
        } else if e.dirty == 0 {
            e.dirty = 1;
        }
        Ok(())
    }
    fn remove_coverage(&mut self, id: u32) {
        for c in std::mem::take(&mut self.entries.get_mut(&id).unwrap().cells) {
            let list = self.cells.get_mut(&c).unwrap();
            list.retain(|&other| other != id);
            if list.is_empty() {
                self.cells.remove(&c);
                if let Some(i) = self.occupancy(c) {
                    self.occupied[i] = false;
                }
            }
        }
    }
    /// `Object::setGeometryInfo` with a new minor radius: unregister, then register
    /// again (to the front of the master list).
    pub fn set_minor_radius(&mut self, id: u32, minor: f32) {
        let Some(e) = self.entries.get(&id) else {
            return;
        };
        let (position, angle, immobile) = (e.position, e.angle, e.immobile);
        let geometry = Geometry {
            minor,
            ..e.geometry
        };
        self.unregister(id);
        let _ = self.register(id, position, angle, geometry, immobile);
    }
    pub fn unregister(&mut self, id: u32) {
        if !self.entries.contains_key(&id) {
            return;
        }
        self.remove_coverage(id);
        self.entries.remove(&id);
        self.master.retain(|&other| other != id);
        self.dirty.retain(|&other| other != id);
    }
    /// Position broad phase only. The caller must eventually run original narrow
    /// collision tests/callbacks; candidates are never treated as collisions here.
    pub fn update(&mut self) -> &Update {
        let mut out = Update::default();
        let mut seen = BTreeSet::new();
        for id in std::mem::take(&mut self.dirty) {
            let status = self.entries[&id].dirty;
            self.entries.get_mut(&id).unwrap().dirty = 0;
            out.processed.push(id);
            if status == 2 {
                self.remove_coverage(id);
                let e = &self.entries[&id];
                let coverage = self.coverage(e.position, e.angle, e.geometry);
                for c in &coverage {
                    self.cells.entry(*c).or_default().insert(0, id);
                    if let Some(i) = self.occupancy(*c) {
                        self.occupied[i] = true;
                    }
                }
                let c = self.world_to_cell([e.position[0], e.position[1]]);
                let center = self.valid_cell(c).then_some(c);
                let e = self.entries.get_mut(&id).unwrap();
                if center != e.center_cell {
                    out.cell_changes.push(CellChange {
                        id,
                        from: e.center_cell,
                        to: center,
                    });
                }
                e.center_cell = center;
                e.cells = coverage;
            }
            let e = &self.entries[&id];
            if status != 0 && !e.immobile {
                for c in &e.cells {
                    for &other in self.cell_objects(*c) {
                        if other != id && seen.insert([id.min(other), id.max(other)]) {
                            out.possible_contacts.push([id, other]);
                        }
                    }
                }
            }
        }
        // The original adds each contact at the list's front.
        out.possible_contacts.reverse();
        self.last_update = out;
        &self.last_update
    }
    /// calcMaxCoiForShape's sphere/cylinder branch intentionally falls through
    /// into BOX. isSmall does not reduce the allocation to four in this source.
    pub fn capacity(&self, g: Geometry) -> i32 {
        let diagonal = (g.major * g.major + g.minor * g.minor).sqrt();
        let cells = self.world_to_cell_dist(diagonal * 2.0) + 1;
        (cells * cells).max(4)
    }
    pub fn coverage(&self, p: [f32; 3], angle: f32, g: Geometry) -> Vec<[i32; 2]> {
        let mut cells = vec![];
        let capacity = self.capacity(g) as usize;
        let mut add = |c| {
            if self.valid_cell(c) && !cells.contains(&c) && cells.len() < capacity {
                cells.push(c);
            }
        };
        if g.small {
            let r = g.major.min(self.config.cell_size * 0.5);
            let a = self.world_to_cell([p[0] - r, p[1] - r]);
            let b = self.world_to_cell([p[0] + r, p[1] + r]);
            for x in a[0]..=b[0] {
                for y in a[1]..=b[1] {
                    add([x, y]);
                }
            }
        } else if g.shape != Shape::Box {
            let center = self.world_to_cell([p[0], p[1]]);
            let r = self.world_to_cell_dist(g.major).max(1);
            let mut y = r - 1;
            let mut dec = 3 - 2 * r;
            for x in 0..r {
                for (lo, hi, row) in [(-x, x, y), (-x, x, -y), (-y, y, x), (-y, y, -x)] {
                    for col in lo..=hi {
                        add([center[0].saturating_add(col), center[1].saturating_add(row)]);
                    }
                }
                if dec >= 0 {
                    dec += (1 - y) * 4;
                    y -= 1;
                }
                dec += x * 4 + 6;
            }
        } else {
            let c = rgenerals_compat::numeric::cos(angle);
            let s = rgenerals_compat::numeric::sin(angle);
            let step = self.config.cell_size * 0.5;
            let ydx = s * step;
            let ydy = -c * step;
            let xdx = c * step;
            let xdy = s * step;
            let inv2 = 2.0 * (1.0 / step);
            let nx = real_to_int_ceil(g.major * inv2);
            let ny = real_to_int_ceil(g.minor * inv2);
            let mut tlx = p[0] - g.major * c - g.minor * s;
            let mut tly = p[1] + g.minor * c - g.major * s;
            for _ in 0..ny {
                let mut x = tlx;
                let mut y = tly;
                for _ in 0..nx {
                    add(self.world_to_cell([x, y]));
                    x += xdx;
                    y += xdy;
                }
                tlx += ydx;
                tly += ydy;
            }
        }
        cells
    }
    pub fn report(&self) -> Report {
        Report {
            config: self.config.clone(),
            objects: self
                .master
                .iter()
                .map(|id| self.entries[id].clone())
                .collect(),
            cells: self
                .cells
                .iter()
                .map(|(at, ids)| Cell {
                    at: *at,
                    objects: ids.clone(),
                })
                .collect(),
            dirty_order: self.dirty.clone(),
            last_update: self.last_update.clone(),
        }
    }
    /// Hash future-affecting coverage/list state. Last-update reports are diagnostic.
    pub fn hash_state(&self, crc: &mut Crc) {
        let mut word = |v: u32| crc.update(&v.to_le_bytes());
        for v in self
            .config
            .lo
            .into_iter()
            .chain(self.config.hi)
            .chain([self.config.cell_size])
        {
            word(v.to_bits());
        }
        for c in self.config.counts {
            word(c as u32);
        }
        word(self.master.len() as u32);
        for &id in &self.master {
            let e = &self.entries[&id];
            word(id);
            for v in e.position {
                word(v.to_bits());
            }
            word(match e.geometry.shape {
                Shape::Sphere => 0,
                Shape::Cylinder => 1,
                Shape::Box => 2,
            });
            word(u32::from(e.geometry.small));
            word(e.geometry.major.to_bits());
            word(e.geometry.minor.to_bits());
            word(u32::from(e.immobile));
            word(e.angle.to_bits());
            word(e.dirty as u32);
            word(e.cells.len() as u32);
            for c in &e.cells {
                word(c[0] as u32);
                word(c[1] as u32);
            }
            for c in e.center_cell.unwrap_or([-1, -1]) {
                word(c as u32);
            }
        }
        word(self.dirty.len() as u32);
        for &id in &self.dirty {
            word(id);
        }
        word(self.cells.len() as u32);
        for (c, ids) in &self.cells {
            word(c[0] as u32);
            word(c[1] as u32);
            word(ids.len() as u32);
            for &id in ids {
                word(id);
            }
        }
    }
}
fn valid_transform(p: [f32; 3], angle: f32) -> bool {
    p.into_iter().chain([angle]).all(|v| v.is_finite())
}
/// PartitionManager::calcMinRadius: the smallest distance, in whole cells, between
/// any points of cell (0, 0) and cell `cur`. Double arithmetic runs at PC_24.
fn calc_min_radius(cell_size: f32, cur: [i32; 2]) -> i32 {
    let half = cell_size * 0.5;
    let center = [[-half, -half], [half, -half], [-half, half], [half, half]];
    let (x, y) = (cur[0] as f32 * cell_size, cur[1] as f32 * cell_size);
    let other = [
        [x - half, y - half],
        [x + half, y - half],
        [x - half, y + half],
        [x + half, y + half],
    ];
    let mut min = 1e12_f32;
    for c in center {
        for o in other {
            let (dx, dy) = (c[0] - o[0], c[1] - o[1]);
            let d = dx * dx + dy * dy;
            if min > d {
                min = d;
            }
        }
    }
    real_to_int_ceil(min.sqrt() / cell_size)
}
/// PartitionManager::calcRadiusVec (FASTER_GCO), offsets in row-major order.
fn radius_vec(cell_size: f32, counts: [i32; 2]) -> Vec<Vec<[i32; 2]>> {
    let [cx, cy] = counts;
    let (dx, dy) = (cx as f32 * cell_size, cy as f32 * cell_size);
    let max = real_to_int_ceil((dx * dx + dy * dy).sqrt() / cell_size);
    let mut buckets = vec![vec![]; (max + 1).max(0) as usize];
    for y in -cy + 1..cy {
        for x in -cx + 1..cx {
            let r = calc_min_radius(cell_size, [x, y]);
            if r <= max {
                buckets[r as usize].push([x, y]);
            }
        }
    }
    buckets
}
pub fn transform_changed(a: [f32; 3], aa: f32, b: [f32; 3], ba: f32) -> bool {
    (0..3).any(|i| (a[i] - b[i]).abs() > 0.01) || (aa - ba).abs() > 0.01
}
