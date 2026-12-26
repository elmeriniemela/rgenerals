//! Original ground Pathfinder terrain classification and surface predicates.
//! Static polygons with the water grid disabled; no routes or object occupancy.
use crate::terrain::Terrain;
use rgenerals_compat::checksum::Crc;
use rgenerals_compat::numeric::real_to_int_floor;
use serde::{Deserialize, Serialize};
use std::sync::Arc;
#[rustfmt::skip]
#[path = "pathfinding_constants.rs"]
mod constants;
pub use constants::*;
pub const PINCHED: u8 = 0x10;
pub const CELL_SIZE: f32 = 10.0;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WaterPolygon {
    pub id: i32,
    pub points: Vec<[i32; 3]>,
    /// The trigger's name (`getWaterHandleByName`).
    #[serde(default)]
    pub name: String,
}
impl WaterPolygon {
    fn contains(&self, point: [i32; 2]) -> bool {
        point_in_trigger(&self.points, point)
    }
}
/// PolygonTrigger::updateBounds's integer bounds (lo, hi).
pub(crate) fn trigger_bounds(points: &[[i32; 3]]) -> ([i32; 2], [i32; 2]) {
    let mut lo = [0x7ffff0; 2];
    let mut hi = [-0x7ffff0; 2];
    for p in points {
        for i in 0..2 {
            lo[i] = lo[i].min(p[i]);
            hi[i] = hi[i].max(p[i]);
        }
    }
    (lo, hi)
}
/// PolygonTrigger::pointInTrigger: bounds test, then a ray crossing count.
pub(crate) fn point_in_trigger(points: &[[i32; 3]], point: [i32; 2]) -> bool {
    let (lo, hi) = trigger_bounds(points);
    if (0..2).any(|i| point[i] < lo[i] || point[i] > hi[i]) {
        return false;
    }
    let mut inside = false;
    for i in 0..points.len() {
        let p = points[i];
        let q = points[(i + 1) % points.len()];
        if p[1] == q[1]
            || (p[1] < point[1] && q[1] < point[1])
            || (p[1] >= point[1] && q[1] >= point[1])
            || (p[0] < point[0] && q[0] < point[0])
        {
            continue;
        }
        let dy = q[1].wrapping_sub(p[1]);
        let dx = q[0].wrapping_sub(p[0]);
        let numerator = dx.wrapping_mul(point[1].wrapping_sub(p[1]));
        let intersection = p[0] as f32 + numerator as f32 / dy as f32;
        if intersection >= point[0] as f32 {
            inside = !inside;
        }
    }
    inside
}
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Water {
    polygons: Arc<[WaterPolygon]>,
}
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct WaterSample {
    pub polygon: Option<i32>,
    pub water_height: Option<f32>,
    pub terrain_height: f32,
    pub underwater: bool,
}
impl Water {
    pub fn new(polygons: Vec<WaterPolygon>) -> Result<Self, String> {
        if polygons.len() > 65536
            || polygons
                .iter()
                .any(|p| !(2..=65536).contains(&p.points.len()))
            || polygons.iter().map(|p| p.points.len()).sum::<usize>() > 4 * 1024 * 1024
        {
            return Err("invalid water polygons".into());
        }
        Ok(Self {
            polygons: polygons.into(),
        })
    }
    pub fn polygons(&self) -> &[WaterPolygon] {
        &self.polygons
    }
    /// `TerrainLogic::setWaterHeight` on a polygon water handle: every point takes
    /// the height (stored as an integer, as ICoord3D does); returns the new height.
    pub fn set_height(&mut self, polygon: usize, height: f32) -> f32 {
        let mut polygons = self.polygons.to_vec();
        for p in &mut polygons[polygon].points {
            p[2] = height as i32;
        }
        let height = polygons[polygon].points[0][2] as f32;
        self.polygons = polygons.into();
        height
    }
    pub fn sample(&self, terrain: &Terrain, x: f32, y: f32) -> Result<WaterSample, String> {
        let terrain_height = terrain.sample(x, y)?.height;
        let selected = self.at(x, y);
        Ok(WaterSample {
            polygon: selected.map(|(id, _)| id),
            water_height: selected.map(|(_, height)| height),
            terrain_height,
            underwater: selected.is_some_and(|(_, height)| terrain_height < height),
        })
    }
    /// PolygonTrigger water height used by both terrain classification and shorelines.
    pub fn height(&self, x: f32, y: f32) -> Option<f32> {
        self.at(x, y).map(|(_, height)| height)
    }
    fn at(&self, x: f32, y: f32) -> Option<(i32, f32)> {
        let point = [real_to_int_floor(x + 0.5), real_to_int_floor(y + 0.5)];
        let mut height = 0.0;
        let mut selected = None;
        for p in self.polygons.iter() {
            if p.contains(point) && p.points[0][2] as f32 >= height {
                height = p.points[0][2] as f32;
                selected = Some(p.id);
            }
        }
        selected.map(|id| (id, height))
    }
    pub fn hash_state(&self, crc: &mut Crc) {
        crc.update(&(self.polygons.len() as u32).to_le_bytes());
        for p in self.polygons.iter() {
            crc.update(&p.id.to_le_bytes());
            crc.update(&(p.points.len() as u32).to_le_bytes());
            for pt in &p.points {
                for v in pt {
                    crc.update(&v.to_le_bytes());
                }
            }
        }
    }
}
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Summary {
    pub bounds: [[i32; 2]; 2],
    pub width: usize,
    pub height: usize,
    pub clear: usize,
    pub cliff: usize,
    pub water: usize,
    pub pinched: usize,
    pub identity: u32,
    pub cells_crc: u32,
    pub water_polygons: usize,
    pub scope: &'static str,
}
#[derive(Debug, Clone)]
pub struct GroundGrid {
    terrain: Arc<Terrain>,
    water: Water,
    cells: Arc<[u8]>, // source allocation is x-major, y contiguous
    bounds: [[i32; 2]; 2],
    width: usize,
    height: usize,
    identity: u32,
}
impl GroundGrid {
    pub fn new(terrain: Arc<Terrain>, water: Water) -> Result<Self, String> {
        let extent = terrain.info().maximum_pathfind_extent;
        let lo = [
            real_to_int_floor(extent.lo[0] / CELL_SIZE),
            real_to_int_floor(extent.lo[1] / CELL_SIZE),
        ];
        let hi = [
            real_to_int_floor(extent.hi[0] / CELL_SIZE) - 1,
            real_to_int_floor(extent.hi[1] / CELL_SIZE) - 1,
        ];
        if lo != [0, 0] || hi[0] < 0 || hi[1] < 0 || hi[0] > 4095 || hi[1] > 4095 {
            return Err("unsupported ground pathfind extent".into());
        }
        let width = (hi[0] + 1) as usize;
        let height = (hi[1] + 1) as usize;
        if width * height > 4 * 1024 * 1024 {
            return Err("pathfind grid too large".into());
        }
        let cells = Self::classify(&terrain, &water, [width, height], |_| false)?;
        let mut crc = Crc::default();
        crc.update(b"ground-pathfind-terrain-v1");
        crc.update(&terrain.identity().to_le_bytes());
        water.hash_state(&mut crc);
        crc.update(&cells);
        Ok(Self {
            terrain,
            water,
            cells: cells.into(),
            bounds: [lo, hi],
            width,
            height,
            identity: crc.value(),
        })
    }
    /// `Pathfinder::classifyMap` over the ground cells (x-major): each cell's
    /// classifyMapCell, then the two pinch passes. A cell `obstacle` keeps
    /// CELL_OBSTACLE, unpinched.
    pub(crate) fn classify(
        terrain: &Terrain,
        water: &Water,
        [width, height]: [usize; 2],
        obstacle: impl Fn(usize) -> bool,
    ) -> Result<Vec<u8>, String> {
        let mut cells = vec![CELL_CLEAR; width * height];
        for y in 0..height {
            for x in 0..width {
                let px = x as f32 * CELL_SIZE;
                let py = y as f32 * CELL_SIZE;
                let mut t = if terrain.sample(px, py)?.cliff {
                    CELL_CLIFF
                } else {
                    CELL_CLEAR
                };
                // Keep all four calls and their original order, even after WATER.
                for (cx, cy) in [
                    (px, py),
                    (px, py + CELL_SIZE),
                    (px + CELL_SIZE, py + CELL_SIZE),
                    (px + CELL_SIZE, py),
                ] {
                    if water.sample(terrain, cx, cy)?.underwater {
                        t = CELL_WATER;
                    }
                }
                let i = x * height + y;
                cells[i] = if obstacle(i) { CELL_OBSTACLE } else { t };
            }
        }
        // First mark clear neighbors, then convert; no cascading expansion.
        Self::mark_cliff_neighbors(&mut cells, width, height);
        for c in &mut cells {
            if *c & PINCHED != 0 && *c & 0xf == CELL_CLEAR {
                *c = CELL_CLIFF | PINCHED;
            }
        }
        Self::mark_cliff_neighbors(&mut cells, width, height);
        Ok(cells)
    }
    fn mark_cliff_neighbors(cells: &mut [u8], width: usize, height: usize) {
        for y in 0..height {
            for x in 0..width {
                if cells[x * height + y] & 0xf & CELL_CLIFF == 0 {
                    continue;
                }
                for nx in x.saturating_sub(1)..=(x + 1).min(width - 1) {
                    for ny in y.saturating_sub(1)..=(y + 1).min(height - 1) {
                        let c = &mut cells[nx * height + ny];
                        if *c & 0xf == CELL_CLEAR {
                            *c |= PINCHED;
                        }
                    }
                }
            }
        }
    }
    pub fn cell(&self, x: i32, y: i32) -> Option<u8> {
        if x < self.bounds[0][0]
            || y < self.bounds[0][1]
            || x > self.bounds[1][0]
            || y > self.bounds[1][1]
        {
            return None;
        }
        Some(self.cells[x as usize * self.height + y as usize])
    }
    pub fn cell_at(&self, x: f32, y: f32) -> Result<Option<u8>, String> {
        self.terrain.sample(x, y)?; // common finite/range precondition
        Ok(self.cell(
            real_to_int_floor(x / CELL_SIZE),
            real_to_int_floor(y / CELL_SIZE),
        ))
    }
    pub fn terrain(&self) -> &Arc<Terrain> {
        &self.terrain
    }
    pub fn cells(&self) -> &[u8] {
        &self.cells
    }
    pub fn water(&self) -> &Water {
        &self.water
    }
    pub fn water_sample(&self, x: f32, y: f32) -> Result<WaterSample, String> {
        self.water.sample(&self.terrain, x, y)
    }
    pub fn summary(&self) -> Summary {
        let mut crc = Crc::default();
        crc.update(&self.cells);
        Summary {
            bounds: self.bounds,
            width: self.width,
            height: self.height,
            clear: self
                .cells
                .iter()
                .filter(|c| **c & 0xf == CELL_CLEAR)
                .count(),
            cliff: self
                .cells
                .iter()
                .filter(|c| **c & 0xf == CELL_CLIFF)
                .count(),
            water: self
                .cells
                .iter()
                .filter(|c| **c & 0xf == CELL_WATER)
                .count(),
            pinched: self.cells.iter().filter(|c| **c & PINCHED != 0).count(),
            identity: self.identity,
            cells_crc: crc.value(),
            water_polygons: self.water.polygons().len(),
            scope: "static ground classification; polygon water with grid disabled; no objects/layers/zones/routes",
        }
    }
}
pub fn surfaces(cell_type: u8) -> u32 {
    match cell_type {
        CELL_CLEAR => LOCOMOTORSURFACE_GROUND | LOCOMOTORSURFACE_AIR,
        CELL_WATER => LOCOMOTORSURFACE_WATER | LOCOMOTORSURFACE_AIR,
        CELL_CLIFF => LOCOMOTORSURFACE_CLIFF | LOCOMOTORSURFACE_AIR,
        CELL_RUBBLE => LOCOMOTORSURFACE_RUBBLE | LOCOMOTORSURFACE_AIR,
        CELL_OBSTACLE | CELL_IMPASSABLE | CELL_BRIDGE_IMPASSABLE => LOCOMOTORSURFACE_AIR,
        _ => 0,
    }
}
/// Source terrain-only predicate permits obstacle/impassable cells; position
/// legality is stricter. Pinched cells remain terrain-legal (search handles them).
pub fn valid_terrain(cell: Option<u8>, acceptable: u32) -> bool {
    cell.is_some_and(|c| {
        matches!(c & 0xf, CELL_OBSTACLE | CELL_IMPASSABLE) || surfaces(c & 0xf) & acceptable != 0
    })
}
pub fn valid_position(
    cell: Option<u8>,
    acceptable: u32,
    ignored_obstacle: bool,
    crusher_fence: bool,
) -> bool {
    cell.is_some_and(|c| ignored_obstacle || crusher_fence || surfaces(c & 0xf) & acceptable != 0)
}
