//! Logical ground-height/normal, cliff, extent and terrain LOS queries translated
//! from BaseHeightMap.cpp / W3DTerrainLogic.cpp. EA original source; see docs/NOTICE.md.
//! Immutable simulation data only; loading and presentation belong to hosts.
use crate::bridge::{Bridge, LAYER_Z_CLOSE_ENOUGH};
use rsage_compat::checksum::Crc;
use rsage_compat::numeric::{fast_float_floor, real_to_int_floor};
use serde::Serialize;
use std::sync::Arc;

pub const XY_SCALE: f32 = 10.0;
pub const HEIGHT_SCALE: f32 = XY_SCALE / 16.0;

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct Terrain {
    width: i32,
    height: i32,
    border: i32,
    samples: Arc<[u8]>,
    cliff: Arc<[u8]>,
    boundaries: Arc<[[i32; 2]]>,
    active_boundary: usize,
    min_height: f32,
    max_height: f32,
    identity: u32,
    /// TerrainLogic's bridge list in creation order (the list head is the last).
    bridges: Arc<[Bridge]>,
}
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Extent {
    pub lo: [f32; 3],
    pub hi: [f32; 3],
}
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Info {
    pub width: i32,
    pub height: i32,
    pub border: i32,
    pub active_boundary: usize,
    pub extent: Extent,
    pub maximum_pathfind_extent: Extent,
    /// Original getExtentIncludingBorder sets XY only.
    pub extent_including_border: [[f32; 2]; 2],
    pub identity: u32,
}
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Sample {
    pub height: f32,
    pub normal: [f32; 3],
    pub max_cell_height: f32,
    pub cliff: bool,
}

impl Terrain {
    /// Packed cliff bits are map BlendTileData flags, not the texture cliff indices.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        width: u32,
        height: u32,
        border: u32,
        samples: Vec<u8>,
        cliff: Vec<u8>,
        boundaries: Vec<[i32; 2]>,
        active_boundary: usize,
    ) -> Result<Self, String> {
        if !(2..=4096).contains(&width)
            || !(2..=4096).contains(&height)
            || width as usize * height as usize > 4 * 1024 * 1024
            || samples.len() != width as usize * height as usize
            || cliff.len() != (width as usize).div_ceil(8) * height as usize
            || border > (width - 1) / 2
            || border > (height - 1) / 2
            || boundaries.len() > 256
            || (boundaries.is_empty() && active_boundary != 0)
            || (!boundaries.is_empty() && active_boundary >= boundaries.len())
            || boundaries
                .iter()
                .any(|b| b[0] < 0 || b[1] < 0 || b[0] > width as i32 || b[1] > height as i32)
        {
            return Err("invalid logical terrain dimensions/data/boundary".into());
        }
        let min_height = f32::from(*samples.iter().min().unwrap()) * HEIGHT_SCALE;
        let max_height = f32::from(*samples.iter().max().unwrap()) * HEIGHT_SCALE;
        let mut crc = Crc::default();
        for v in [
            width,
            height,
            border,
            active_boundary as u32,
            boundaries.len() as u32,
        ] {
            crc.update(&v.to_le_bytes());
        }
        for b in &boundaries {
            for v in b {
                crc.update(&v.to_le_bytes());
            }
        }
        crc.update(&samples);
        crc.update(&cliff);
        Ok(Self {
            width: width as i32,
            height: height as i32,
            border: border as i32,
            samples: samples.into(),
            cliff: cliff.into(),
            boundaries: boundaries.into(),
            active_boundary,
            min_height,
            max_height,
            identity: crc.value(),
            bridges: Arc::new([]),
        })
    }
    pub fn identity(&self) -> u32 {
        self.identity
    }
    /// The raw height samples, `width` per row.
    pub fn samples(&self) -> &[u8] {
        &self.samples
    }
    pub fn info(&self) -> Info {
        let active = self
            .boundaries
            .get(self.active_boundary)
            .copied()
            .unwrap_or([0; 2]);
        let mut maximum = [0; 2];
        for b in self.boundaries.iter() {
            maximum[0] = maximum[0].max(b[0]);
            maximum[1] = maximum[1].max(b[1]);
        }
        let extent = |b: [i32; 2]| Extent {
            lo: [0.0, 0.0, self.min_height],
            hi: [
                b[0] as f32 * XY_SCALE,
                b[1] as f32 * XY_SCALE,
                self.max_height,
            ],
        };
        let border = self.border as f32 * XY_SCALE;
        Info {
            width: self.width,
            height: self.height,
            border: self.border,
            active_boundary: self.active_boundary,
            extent: extent(active),
            maximum_pathfind_extent: extent(maximum),
            extent_including_border: [
                [0.0 - border, 0.0 - border],
                [
                    self.width as f32 * XY_SCALE - border,
                    self.height as f32 * XY_SCALE - border,
                ],
            ],
            identity: self.identity,
        }
    }
    fn at(&self, x: i32, y: i32) -> f32 {
        f32::from(self.samples[(x + y * self.width) as usize])
    }
    fn clipped_height(&self, x: i32, y: i32) -> f32 {
        self.at(x.clamp(0, self.width - 1), y.clamp(0, self.height - 1)) * HEIGHT_SCALE
    }
    fn cell(&self, x: f32, y: f32) -> [i32; 2] {
        // isCliffCell/getMaxCellHeight truncate x/10, unlike ground height's floor(x*0.1).
        [
            ((x / XY_SCALE) as i32)
                .saturating_add(self.border)
                .clamp(0, self.width - 2),
            ((y / XY_SCALE) as i32)
                .saturating_add(self.border)
                .clamp(0, self.height - 2),
        ]
    }
    pub fn sample(&self, x: f32, y: f32) -> Result<Sample, String> {
        if !x.is_finite() || !y.is_finite() {
            return Err("invalid terrain coordinates".into());
        }
        let [cx, cy] = self.cell(x, y);
        let max_cell_height = self
            .at(cx, cy)
            .max(self.at(cx + 1, cy))
            .max(self.at(cx + 1, cy + 1))
            .max(self.at(cx, cy + 1))
            * HEIGHT_SCALE;
        let stride = (self.width as usize).div_ceil(8);
        let cliff = self.cliff[cy as usize * stride + (cx as usize >> 3)] & (1 << (cx & 7)) != 0;
        let xd = x * (1.0 / XY_SCALE);
        let yd = y * (1.0 / XY_SCALE);
        let xf = fast_float_floor(xd);
        let yf = fast_float_floor(yd);
        let fx = xd - xf;
        let fy = yd - yf;
        let ix = (xf as i32).saturating_add(self.border);
        let iy = (yf as i32).saturating_add(self.border);
        let (height, normal) = if ix > self.width - 3 || iy > self.height - 3 || iy < 1 || ix < 1 {
            (self.clipped_height(ix, iy), [0.0, 0.0, 1.0])
        } else {
            let p0 = self.at(ix, iy);
            let p2 = self.at(ix + 1, iy + 1);
            let height = if fy > fx {
                let p3 = self.at(ix, iy + 1);
                (p3 + (1.0 - fy) * (p0 - p3) + fx * (p2 - p3)) * HEIGHT_SCALE
            } else {
                let p1 = self.at(ix + 1, iy);
                (p1 + fy * (p2 - p1) + (1.0 - fx) * (p0 - p1)) * HEIGHT_SCALE
            };
            let d0 = p0;
            let d1 = self.at(ix + 1, iy);
            let d2 = p2;
            let d3 = self.at(ix, iy + 1);
            let d4 = self.at(ix, iy - 1);
            let d5 = self.at(ix + 1, iy - 1);
            let d6 = self.at(ix + 2, iy);
            let d7 = self.at(ix + 2, iy + 1);
            let d8 = self.at(ix + 1, iy + 2);
            let d9 = self.at(ix, iy + 2);
            let d11 = self.at(ix - 1, iy);
            // Original X3 repeats X1 (d6-d0), despite reading d10. Preserve it.
            let xl = (d1 - d11) * (1.0 - fx) + fx * (d6 - d0);
            let xr = (d6 - d0) * (1.0 - fx) + fx * (d7 - d3);
            let dx = xl * (1.0 - fy) + fy * xr;
            let yl = (d3 - d4) * (1.0 - fx) + fx * (d9 - d0);
            let yr = (d2 - d5) * (1.0 - fx) + fx * (d8 - d1);
            let dy = yl * (1.0 - fy) + fy * yr;
            let scale = 2.0 * XY_SCALE / HEIGHT_SCALE;
            // Keep every cross-product multiply: signed zero affects normal bits.
            let mut n = [
                0.0 * dy - dx * scale,
                dx * 0.0 - scale * dy,
                scale * scale - 0.0 * 0.0,
            ];
            let length2 = n[0] * n[0] + n[1] * n[1] + n[2] * n[2];
            let inv = inv_sqrt(length2);
            for v in &mut n {
                *v *= inv;
            }
            (height, n)
        };
        Ok(Sample {
            height,
            normal,
            max_cell_height,
            cliff,
        })
    }
    /// Original enabled Bresenham branch: max corner heights, start included,
    /// endpoint excluded, zero-cell rays and rays starting off-map return true.
    pub fn clear_line_of_sight(&self, from: [f32; 3], to: [f32; 3]) -> Result<bool, String> {
        validate(&from)?;
        validate(&to)?;
        let grid = |p: [f32; 3]| {
            [
                real_to_int_floor(p[0] * (1.0 / XY_SCALE)) + self.border,
                real_to_int_floor(p[1] * (1.0 / XY_SCALE)) + self.border,
            ]
        };
        let [mut x, mut y] = grid(from);
        let [end_x, end_y] = grid(to);
        let dx = (end_x - x).abs();
        let dy = (end_y - y).abs();
        let sx = if end_x >= x { 1 } else { -1 };
        let sy = if end_y >= y { 1 } else { -1 };
        let (x1, x2, y1, y2, den, mut num, add, pixels) = if dx >= dy {
            (0, sx, sy, 0, dx, dx / 2, dy, dx)
        } else {
            (sx, 0, 0, sy, dy, dy / 2, dx, dy)
        };
        let inv = 1.0 / pixels as f32;
        let mut z = from[2];
        let zinc = (to[2] - z) * inv;
        for _ in 0..pixels {
            if x < 0 || y < 0 || x >= self.width - 1 || y >= self.height - 1 {
                break;
            }
            let height = self
                .at(x, y)
                .max(self.at(x + 1, y))
                .max(self.at(x, y + 1))
                .max(self.at(x + 1, y + 1))
                * HEIGHT_SCALE;
            if height > z + 0.5 {
                return Ok(false);
            }
            if z >= self.max_height && zinc > 0.0 {
                break;
            }
            z += zinc;
            num += add;
            if num >= den {
                num -= den;
                x += x1;
                y += y1;
            }
            x += x2;
            y += y2;
        }
        Ok(true)
    }
}
fn validate(values: &[f32]) -> Result<(), String> {
    if values.iter().any(|v| !v.is_finite() || v.abs() > 100_000.0) {
        Err("terrain query coordinates must be finite and within +/-100000".into())
    } else {
        Ok(())
    }
}
/// Literal Win32/x86 WWMath::Inv_Sqrt assembly arithmetic under 24-bit x87.
pub(crate) fn inv_sqrt(value: f32) -> f32 {
    let bits = value.to_bits();
    let mut r = f32::from_bits(0xbe6eb508_u32.wrapping_sub(bits) >> 1);
    let half = f32::from_bits(bits.wrapping_sub(0x800000));
    let mut y = (r * r) * half;
    let c = 1.5 - y;
    y = (y * c) * c;
    r *= c;
    let c = 1.5 - y;
    y = (y * c) * c;
    r *= c;
    r * (1.5 - y)
}

impl Terrain {
    /// TerrainLogic::flattenTerrain and W3DTerrainVisual::setRawMapHeight. Preserve the
    /// j=0 scan, average rounding, the BOX branch's center cap and lower-only 3x3
    /// writes. Spheres and cylinders sample grid points strictly inside the major radius.
    pub fn flatten(
        &mut self,
        p: [f32; 3],
        angle: f32,
        g: crate::partition::Geometry,
    ) -> Result<(), String> {
        use rsage_compat::numeric::real_to_int_floor;
        if g.small {
            return Ok(());
        }
        let mut points = vec![];
        let mut total = 0.0;
        let boxed = g.shape == crate::partition::Shape::Box;
        if boxed {
            let q = crate::construction::corners(p, angle, g);
            let minx = q.iter().map(|p| p[0]).fold(f32::INFINITY, f32::min);
            let maxx = q.iter().map(|p| p[0]).fold(f32::NEG_INFINITY, f32::max);
            let maxy = q.iter().map(|p| p[1]).fold(f32::NEG_INFINITY, f32::max);
            let triangle = |a: [f32; 2], b: [f32; 2], c: [f32; 2], p: [f32; 2]| {
                let perp = |a: [f32; 2], b: [f32; 2]| a[0] * b[1] - a[1] * b[0];
                let sub = |a: [f32; 2], b: [f32; 2]| [a[0] - b[0], a[1] - b[1]];
                let side = perp(sub(b, a), sub(c, a));
                if side == 0.0 {
                    return false;
                }
                let factor = if side > 0.0 { 1.0 } else { -1.0 };
                [(a, b), (b, c), (c, a)]
                    .into_iter()
                    .all(|(a, b)| perp(sub(b, a), sub(p, a)) * factor >= 0.0)
            };
            for i in real_to_int_floor(minx / XY_SCALE)..=real_to_int_floor(maxx / XY_SCALE) {
                for j in 0..=real_to_int_floor(maxy / XY_SCALE) {
                    let pt = [i as f32 * XY_SCALE, j as f32 * XY_SCALE];
                    if triangle(q[0], q[1], q[2], pt) || triangle(q[1], q[3], q[2], pt) {
                        total += self.sample(pt[0], pt[1])?.height;
                        points.push([i, j]);
                    }
                }
            }
        } else {
            let radius = g.major;
            let minx = real_to_int_floor((p[0] - radius) / XY_SCALE);
            let maxx = real_to_int_floor((p[0] + radius) / XY_SCALE);
            let maxy = real_to_int_floor((p[1] + radius) / XY_SCALE);
            for i in minx..=maxx {
                for j in 0..=maxy {
                    let pt = [i as f32 * XY_SCALE, j as f32 * XY_SCALE];
                    let (dx, dy) = (pt[0] - p[0], pt[1] - p[1]);
                    if dx * dx + dy * dy < radius * radius {
                        total += self.sample(pt[0], pt[1])?.height;
                        points.push([i, j]);
                    }
                }
            }
        }
        if points.is_empty() {
            return Ok(());
        }
        let average = total / points.len() as f32;
        let mut height = real_to_int_floor(0.5 + average / HEIGHT_SCALE);
        if boxed {
            height = height.min(real_to_int_floor(
                self.sample(p[0], p[1])?.height / HEIGHT_SCALE,
            ));
        }
        let height = height as u8;
        let samples = Arc::make_mut(&mut self.samples);
        for [i, j] in points {
            for [dx, dy] in [
                [0, 0],
                [-1, 0],
                [1, 0],
                [0, -1],
                [0, 1],
                [-1, -1],
                [1, 1],
                [1, -1],
                [-1, 1],
            ] {
                let x = i + dx + self.border;
                let y = j + dy + self.border;
                if x >= 0 && y >= 0 && x < self.width && y < self.height {
                    let h = &mut samples[(y * self.width + x) as usize];
                    if *h > height {
                        *h = height;
                    }
                }
            }
        }
        let mut crc = Crc::default();
        for v in [
            self.width,
            self.height,
            self.border,
            self.active_boundary as i32,
            self.boundaries.len() as i32,
        ] {
            crc.update(&v.to_le_bytes());
        }
        for b in self.boundaries.iter() {
            for v in b {
                crc.update(&v.to_le_bytes());
            }
        }
        crc.update(&self.samples);
        crc.update(&self.cliff);
        self.identity = crc.value();
        Ok(())
    }
}

/// PathfindLayerEnum LAYER_GROUND and LAYER_WALL: bridges take the layers between.
const LAYER_GROUND: u8 = 1;
const LAYER_WALL: u8 = 15;

impl Terrain {
    /// TerrainLogic::addBridgeToLogic / addLandmarkBridgeToLogic in creation order:
    /// `Pathfinder::addBridge` hands out layers LAYER_GROUND + 1 ..= LAYER_WALL (no
    /// stock map has wall pieces); a bridge past the last layer stays on the ground.
    pub fn set_bridges(&mut self, bridges: Vec<Bridge>) {
        if bridges.is_empty() && self.bridges.is_empty() {
            return;
        }
        let mut crc = Crc::default();
        crc.update(&self.identity.to_le_bytes());
        let bridges: Vec<Bridge> = bridges
            .into_iter()
            .enumerate()
            .map(|(i, mut b)| {
                let layer = LAYER_GROUND as usize + 1 + i;
                b.layer = if layer <= LAYER_WALL as usize {
                    layer as u8
                } else {
                    LAYER_GROUND
                };
                crc.update(&serde_json::to_vec(&b).expect("bridge serializes"));
                b
            })
            .collect();
        self.bridges = bridges.into();
        self.identity = crc.value();
    }
    pub fn bridges(&self) -> &[Bridge] {
        &self.bridges
    }
    /// The bridge list as TerrainLogic walks it, from the head (last added).
    fn bridge_list(&self) -> impl Iterator<Item = &Bridge> {
        self.bridges.iter().rev()
    }
    /// The bridge owning `layer` (findBridgeLayerAt without clipping).
    pub fn bridge_on_layer(&self, layer: u8) -> Option<&Bridge> {
        if layer == LAYER_GROUND {
            return None;
        }
        self.bridge_list().find(|b| b.layer == layer)
    }
    /// W3DTerrainLogic::getLayerHeight (clip = true): the bridge deck when the point
    /// is on the layer's bridge and above the ground, otherwise the ground.
    pub fn layer_height(&self, x: f32, y: f32, layer: u8) -> f32 {
        let ground = self.sample(x, y).map_or(0.0, |s| s.height);
        if layer == LAYER_GROUND {
            return ground;
        }
        match self
            .bridge_list()
            .find(|b| b.layer == layer && b.contains([x, y]))
        {
            Some(b) => {
                let h = b.height([x, y]).0;
                if h > ground { h } else { ground }
            }
            None => ground,
        }
    }
    /// TerrainLogic::getLayerForDestination: the layer closest to `pos.z` among the
    /// ground and the bridges under the point.
    pub fn layer_for_destination(&self, pos: [f32; 3]) -> u8 {
        let mut best = LAYER_GROUND;
        let ground = self.sample(pos[0], pos[1]).map_or(0.0, |s| s.height);
        let mut best_distance = (pos[2] - ground).abs();
        for b in self.bridge_list() {
            if b.contains([pos[0], pos[1]]) {
                let delta = (pos[2] - b.height([pos[0], pos[1]]).0).abs();
                if delta < best_distance {
                    best = b.layer;
                    best_distance = delta;
                }
            }
        }
        best
    }
    /// TerrainLogic::getHighestLayerForDestination: the closest layer at or below
    /// `pos.z` (walls are not ported).
    pub fn highest_layer_for_destination(&self, pos: [f32; 3]) -> u8 {
        let mut best = LAYER_GROUND;
        let ground = self.sample(pos[0], pos[1]).map_or(0.0, |s| s.height);
        let mut best_distance = pos[2] - ground;
        for b in self.bridge_list() {
            if b.contains([pos[0], pos[1]]) {
                let delta = pos[2] - b.height([pos[0], pos[1]]).0;
                if delta >= 0.0 && delta.abs() < best_distance.abs() {
                    best = b.layer;
                    best_distance = delta;
                }
            }
        }
        best
    }
    /// TerrainLogic::objectInteractsWithBridgeLayer for an object at `pos` with
    /// geometry minor radius `minor`: on the deck or touching an end, within
    /// LAYER_Z_CLOSE_ENOUGH_F of the deck. Bridges here never reach BODY_RUBBLE.
    pub fn interacts_with_bridge_layer(&self, pos: [f32; 3], minor: f32, layer: u8) -> bool {
        let Some(b) = self.bridge_on_layer(layer) else {
            return false;
        };
        let r = minor + crate::pathfinding::CELL_SIZE / 2.0;
        let bounds = ([pos[0] - r, pos[1] - r], [pos[0] + r, pos[1] + r]);
        if !b.contains([pos[0], pos[1]]) && !b.cell_on_end(&bounds) {
            return false;
        }
        (pos[2] - b.height([pos[0], pos[1]]).0).abs() <= LAYER_Z_CLOSE_ENOUGH
    }
}
