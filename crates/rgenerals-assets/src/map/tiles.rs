//! Stock BlendTileData/base atlas subset; see docs/TERRAIN.md for excluded layers.
use super::{HeightMap, Reader, hash};
use crate::{
    Error, Result, ini, normalize_path,
    vfs::{Source, VirtualFileSystem},
};
use serde::Serialize;

pub const ATLAS_WIDTH: usize = 2048;
const TILE: usize = 64;
const OFFSET: usize = 8;
/// TileData.h masks. Stock Use3WayTerrainBlends is 1, so FLIPPED_MASK is kept.
const INVERTED_MASK: u8 = 0x1;
const FLIPPED_MASK: u8 = 0x2;
#[derive(Debug, Clone, Serialize)]
pub struct Class {
    pub first_tile: usize,
    pub num_tiles: usize,
    pub width: usize,
    pub name: String,
    pub origin: [usize; 2],
}
#[derive(Debug, Clone, Serialize)]
pub struct BlendTile {
    pub tile: i32,
    pub horiz: u8,
    pub vert: u8,
    pub right_diagonal: u8,
    pub left_diagonal: u8,
    pub inverted: u8,
    pub long_diagonal: u8,
    pub custom_edge: i32,
}
/// TCliffInfo: saved per-cell UVs, relative to the tile's texture class.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CliffInfo {
    pub tile: i32,
    pub uv: [[f32; 2]; 4],
    pub flip: bool,
}
#[derive(Debug, Serialize)]
pub struct Blend {
    /// Original packed gameplay cliff bits, expanded to the corrected row stride.
    #[serde(skip)]
    pub cliff_state: Vec<u8>,
    pub version: u16,
    pub bitmap_tiles: usize,
    pub blended_tiles: usize,
    pub cliff_records: usize,
    pub classes: Vec<Class>,
    pub edge_classes: usize,
    pub blended_cells: usize,
    pub extra_blended_cells: usize,
    pub cliff_cells: usize,
    #[serde(skip)]
    pub indices: Vec<i16>,
    #[serde(skip)]
    pub blend_indices: Vec<i16>,
    #[serde(skip)]
    pub extra_blend_indices: Vec<i16>,
    #[serde(skip)]
    pub records: Vec<BlendTile>,
    /// `m_cliffInfoNdxes`: per sample, 0 or an index into `cliff_info`.
    #[serde(skip)]
    pub cliff_indices: Vec<i16>,
    /// `m_cliffInfo`; record 0 is the unused default.
    #[serde(skip)]
    pub cliff_info: Vec<CliffInfo>,
    #[serde(skip)]
    pub positions: Vec<[usize; 2]>,
    pub atlas_height: usize,
}
fn count(r: &mut Reader<'_>, max: usize) -> Result<usize> {
    let n = r.i32()?;
    if n < 0 || n as usize > max {
        return Err(Error("terrain count limit".into()));
    }
    Ok(n as usize)
}
fn shorts(r: &mut Reader<'_>, n: usize) -> Result<Vec<i16>> {
    Ok(r.take(n * 2)?
        .as_chunks::<2>()
        .0
        .iter()
        .map(|b| i16::from_le_bytes([b[0], b[1]]))
        .collect())
}
fn classes(r: &mut Reader<'_>, n: usize, legacy: bool, tiles: usize) -> Result<Vec<Class>> {
    let mut out = vec![];
    for _ in 0..n {
        let first_tile = count(r, 2047)?;
        let num_tiles = count(r, 100)?;
        let width = count(r, 10)?;
        if legacy {
            r.i32()?;
        }
        let len = usize::from(r.u16()?);
        if len == 0 || len > 256 {
            return Err(Error("terrain class name limit".into()));
        }
        let name = r.take(len)?.iter().map(|b| char::from(*b)).collect();
        if width == 0 || width * width != num_tiles || first_tile + num_tiles > tiles {
            return Err(Error("unsupported terrain class dimensions".into()));
        }
        out.push(Class {
            first_tile,
            num_tiles,
            width,
            name,
            origin: [0; 2],
        });
    }
    Ok(out)
}
pub fn decode(data: &[u8], version: u16, map: &HeightMap) -> Result<Blend> {
    if !(6..=8).contains(&version) {
        return Err(Error(format!(
            "unsupported BlendTileData version {version}"
        )));
    }
    let mut r = Reader::new(data);
    let n = count(&mut r, super::MAX_SAMPLES)?;
    if n != map.samples.len() {
        return Err(Error("blend/height sample counts differ".into()));
    }
    let index_bytes = r.take(n * 2)?;
    let indices = index_bytes
        .as_chunks::<2>()
        .0
        .iter()
        .map(|b| i16::from_le_bytes([b[0], b[1]]))
        .collect::<Vec<_>>();
    let blend = shorts(&mut r, n)?;
    let extra = shorts(&mut r, n)?;
    let cliff = shorts(&mut r, n)?;
    let (w, h) = (map.width as usize, map.height as usize);
    let cliff_stride = w.div_ceil(8);
    let mut cliff_state = vec![0; cliff_stride * h];
    if version == 6 {
        // initCliffFlagsFromHeights: cells spanning more than
        // PATHFIND_CLIFF_SLOPE_LIMIT_F (9.8) are cliffs.
        for y in 0..h.saturating_sub(1) {
            for x in 0..w.saturating_sub(1) {
                let z = [(0, 0), (1, 0), (0, 1), (1, 1)].map(|(dx, dy)| {
                    f32::from(map.samples[(y + dy) * w + x + dx]) * super::HEIGHT_SCALE
                });
                let max = z.iter().copied().fold(f32::MIN, f32::max);
                let min = z.iter().copied().fold(f32::MAX, f32::min);
                if max - min > 9.8 {
                    cliff_state[y * cliff_stride + (x >> 3)] |= 1 << (x & 7);
                }
            }
        }
    } else {
        let stride = if version == 7 {
            (w + 1) / 8
        } else {
            cliff_stride
        };
        let saved_cliff = r.take(stride * h)?;
        for y in 0..h {
            cliff_state[y * cliff_stride..y * cliff_stride + stride]
                .copy_from_slice(&saved_cliff[y * stride..(y + 1) * stride]);
        }
    }
    let bitmap_tiles = count(&mut r, 2047)?;
    let blended_tiles = count(&mut r, 65536)?;
    let cliff_records = count(&mut r, 65536)?;
    let num = count(&mut r, 199)?;
    if bitmap_tiles == 0 || num == 0 || blended_tiles == 0 {
        return Err(Error("empty terrain tile catalog".into()));
    }
    let mut classes = classes(&mut r, num, true, bitmap_tiles)?;
    let edge_tiles = count(&mut r, 2047)?;
    let edge_classes = count(&mut r, 199)?;
    classes_fn_edge(&mut r, edge_classes, edge_tiles)?;
    let mut records = vec![
        BlendTile {
            tile: 0,
            horiz: 0,
            vert: 0,
            right_diagonal: 0,
            left_diagonal: 0,
            inverted: 0,
            long_diagonal: 0,
            custom_edge: -1,
        };
        blended_tiles
    ];
    for record in records.iter_mut().skip(1) {
        let tile = r.i32()?;
        if tile < 0 || (tile as usize >> 2) >= bitmap_tiles {
            return Err(Error("terrain blend tile outside catalog".into()));
        }
        *record = BlendTile {
            tile,
            horiz: r.byte()?,
            vert: r.byte()?,
            right_diagonal: r.byte()?,
            left_diagonal: r.byte()?,
            inverted: r.byte()?,
            long_diagonal: r.byte()?,
            custom_edge: r.i32()?,
        };
        if r.u32()? != 0x7ada0000 {
            return Err(Error("invalid terrain blend record sentinel".into()));
        }
    }
    let mut cliff_info = vec![
        CliffInfo {
            tile: 0,
            uv: [[0.0; 2]; 4],
            flip: false,
        };
        cliff_records.max(1)
    ];
    for info in cliff_info.iter_mut().skip(1) {
        info.tile = r.i32()?;
        for corner in &mut info.uv {
            for value in corner {
                *value = f32::from_bits(r.u32()?);
                if !value.is_finite() {
                    return Err(Error("nonfinite cliff UV".into()));
                }
            }
        }
        info.flip = r.byte()? != 0;
        r.byte()?; // mutant
    }
    if !r.done() {
        return Err(Error("trailing BlendTileData".into()));
    }
    for (&i, (&b, (&e, &c))) in indices
        .iter()
        .zip(blend.iter().zip(extra.iter().zip(&cliff)))
    {
        if i < 0
            || (i as usize >> 2) >= bitmap_tiles
            || b < 0
            || b as usize >= blended_tiles
            || e < 0
            || e as usize >= blended_tiles
            || c < 0
            || (c != 0 && c as usize >= cliff_records)
        {
            return Err(Error("terrain tile reference outside catalog".into()));
        }
    }
    let (positions, atlas_height) = pack(&mut classes, bitmap_tiles)?;
    Ok(Blend {
        cliff_state,
        version,
        bitmap_tiles,
        blended_tiles,
        cliff_records,
        classes,
        edge_classes,
        blended_cells: blend.iter().filter(|&&i| i != 0).count(),
        extra_blended_cells: extra.iter().filter(|&&i| i != 0).count(),
        cliff_cells: cliff.iter().filter(|&&i| i != 0).count(),
        cliff_indices: cliff,
        cliff_info,
        indices,
        blend_indices: blend,
        extra_blend_indices: extra,
        records,
        positions,
        atlas_height,
    })
}
fn classes_fn_edge(r: &mut Reader<'_>, n: usize, tiles: usize) -> Result<()> {
    classes(r, n, false, tiles)?;
    Ok(())
}
/// Literal normal-class branch of updateTileTexturePositions, including its
/// inner-loop break when an occupied candidate cannot fit the whole class.
pub fn pack(classes: &mut [Class], tiles: usize) -> Result<(Vec<[usize; 2]>, usize)> {
    const ROW: usize = ATLAS_WIDTH / (TILE + OFFSET);
    let mut available = [[true; ROW]; ROW];
    let mut positions = vec![[0; 2]; tiles];
    let mut height = 0;
    for tile_width in (1..=ROW).rev() {
        for class in classes.iter_mut().filter(|c| c.width == tile_width) {
            let w = class.width;
            let mut found = None;
            for (row, line) in available.iter().enumerate().take(ROW - w + 1) {
                for (column, &free) in line.iter().enumerate().take(ROW - w + 1) {
                    if free {
                        if (0..w).all(|i| (0..w).all(|j| available[row + j][column + i])) {
                            found = Some((row, column));
                        }
                        break;
                    }
                }
                if found.is_some() {
                    break;
                }
            }
            let Some((row, column)) = found else {
                return Err(Error(format!("terrain atlas cannot place {}", class.name)));
            };
            let x = OFFSET / 2 + column * (TILE + OFFSET);
            let y = OFFSET / 2 + row * (TILE + OFFSET);
            class.origin = [x, y];
            height = height.max(y + w * TILE + OFFSET / 2);
            for i in 0..w {
                for j in 0..w {
                    available[row + j][column + i] = false;
                    let index = class.first_tile + i + j * w;
                    let position = positions
                        .get_mut(index)
                        .ok_or_else(|| Error("terrain atlas tile overflow".into()))?;
                    if *position != [0, 0] {
                        return Err(Error("overlapping terrain class indices".into()));
                    }
                    *position = [x + i * TILE, y + (w - j - 1) * TILE];
                }
            }
        }
    }
    Ok((positions, height.next_power_of_two()))
}
/// Original getUVForNdx + base getUVForTileIndex corner order, before cliff fixes.
pub fn uv(index: i16, position: [usize; 2], height: usize, full: bool) -> [[f32; 2]; 4] {
    let [x, y] = position;
    let mut lo = [x as f32 / ATLAS_WIDTH as f32, y as f32 / height as f32];
    let mut hi = [
        (x + TILE) as f32 / ATLAS_WIDTH as f32,
        (y + TILE) as f32 / height as f32,
    ];
    if !full {
        let mid = [(lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0];
        if index & 2 != 0 {
            hi[1] = mid[1]
        } else {
            lo[1] = mid[1]
        }
        if index & 1 != 0 {
            lo[0] = mid[0]
        } else {
            hi[0] = mid[0]
        }
    }
    [
        [lo[0], hi[1]],
        [hi[0], hi[1]],
        [hi[0], lo[1]],
        [lo[0], lo[1]],
    ]
}
/// HeightMap.cpp rotates v0<-v1<-v2<-v3<-v0 when FLIP_TRIANGLES requests a flip.
pub fn rotate<T: Copy>(values: [T; 4]) -> [T; 4] {
    let [a, b, c, d] = values;
    [b, c, d, a]
}
pub fn upload_order(flip: bool) -> [usize; 4] {
    if flip { [1, 2, 3, 0] } else { [0, 1, 2, 3] }
}
#[derive(Debug, Clone, PartialEq)]
pub struct Overlay {
    pub uv: [[f32; 2]; 4],
    pub alpha: [u8; 4],
    pub flip: bool,
    pub custom_edge: bool,
}
/// The heights and GameData switch that getUVForTileIndex's cliff branch reads.
#[derive(Debug, Clone, Copy)]
pub struct Relief<'a> {
    pub samples: &'a [u8],
    pub width: usize,
    /// GlobalData `AdjustCliffTextures` (stock GameData.ini enables it).
    pub adjust_cliffs: bool,
}
impl Relief<'_> {
    /// The cell's corner heights in getUVForTileIndex order: (x, y), (x+1, y),
    /// (x+1, y+1), (x, y+1).
    fn corners(&self, sample: usize) -> [i32; 4] {
        let w = self.width;
        [sample, sample + 1, sample + w + 1, sample + w].map(|i| i32::from(self.samples[i]))
    }
}
/// getUVForTileIndex: the tile's quarter, then with AdjustCliffTextures the cell's
/// saved cliff UVs or the height-derived stretch fix (`DO_OLD_UV`). Returns the
/// corners and whether the cell counts as stretched for a cliff.
pub fn tile_uv(
    blend: &Blend,
    relief: Relief<'_>,
    sample: usize,
    tile: i16,
    full: bool,
) -> ([[f32; 2]; 4], bool) {
    let mut c = uv(
        tile,
        blend.positions[tile as usize >> 2],
        blend.atlas_height,
        full,
    );
    if !relief.adjust_cliffs || c[0][0] == 0.0 || full {
        return (c, false);
    }
    let class_of = |tile: i32| {
        let base = tile as usize >> 2;
        blend
            .classes
            .iter()
            .position(|k| (k.first_tile..k.first_tile + k.num_tiles).contains(&base))
    };
    let atlas_width = ATLAS_WIDTH as f32;
    let atlas_height = blend.atlas_height as f32;
    let info = blend.cliff_info[blend.cliff_indices[sample] as usize];
    if blend.cliff_indices[sample] != 0
        && let Some(class) = class_of(i32::from(tile))
        && class_of(info.tile) == Some(class)
    {
        let k = &blend.classes[class];
        let min_u = k.origin[0] as f32 / atlas_width;
        let max_v = (k.origin[1] + k.width * TILE) as f32 / atlas_height;
        // Integer division in the original.
        let v_factor = (ATLAS_WIDTH / blend.atlas_height) as f32;
        let uv = info.uv.map(|[u, v]| [u + min_u, v * v_factor + max_v]);
        return (uv, info.flip);
    }
    const STRETCH_LIMIT: f32 = 1.5;
    const TILE_LIMIT: f32 = 4.0;
    const TALL_STRETCH_LIMIT: f32 = 2.0;
    const DIAMOND_STRETCH_LIMIT: f32 = 2.4;
    const HEIGHT_SCALE: f32 = 0.625 / 10.0;
    if sample >= relief.samples.len() - relief.width - 1 {
        return (c, true);
    }
    let h = relief.corners(sample);
    let (min, max) = (*h.iter().min().unwrap(), *h.iter().max().unwrap());
    let delta = max - min;
    let below_limit = min + (2 * delta + 1) / 3;
    let above_limit = min + (delta + 1) / 3;
    let below = h.iter().filter(|&&x| x < below_limit).count();
    let above = h.iter().filter(|&&x| x > above_limit).count();
    let stretch = delta as f32 * HEIGHT_SCALE;
    if stretch < STRETCH_LIMIT {
        return (c, false);
    }
    let Some(class) = class_of(i32::from(tile)) else {
        return (c, false);
    };
    let k = &blend.classes[class];
    let span = (k.width * TILE) as f32;
    let (left, top) = (k.origin[0] as f32, k.origin[1] as f32);
    let (lo_vb, hi_ub, hi_vb) = (
        top / atlas_height,
        (left + span) / atlas_width,
        (top + span) / atlas_height,
    );
    let divisor = (TILE_LIMIT / stretch).clamp(1.0, TILE_LIMIT);
    let delta_v = hi_vb - lo_vb;
    let (nu, xu, nv, xv) = (c[0][0], c[1][0], c[2][1], c[0][1]);
    if above != 1 && below != 1 && (above != 2 || below != 2) && stretch < DIAMOND_STRETCH_LIMIT {
        // Diamond shaped: the fix is not much better unless badly stretched.
        return (c, false);
    }
    // One low (or high) corner moves its V toward the far edge.
    let lift = |c: &mut [[f32; 2]; 4], target: i32| {
        if h[0] == target {
            c[0][1] = nv + delta_v / divisor;
        } else if h[1] == target {
            c[1][1] = nv + delta_v / divisor;
        } else if h[2] == target {
            c[2][1] = xv - delta_v / divisor;
        } else if h[3] == target {
            c[3][1] = xv - delta_v / divisor;
        }
    };
    if below == 1 || above > below {
        lift(&mut c, min);
    } else if above == 1 || below > above {
        lift(&mut c, max);
    } else {
        // Two up and two down.
        if stretch < TALL_STRETCH_LIMIT {
            return (c, false);
        }
        let side = |a: i32, b: i32| {
            let d = (a - b) as f32 * HEIGHT_SCALE;
            let d = (1.0 + d * d).sqrt();
            // No seam unless greatly stretched; never past the texture edge.
            let d = if d < STRETCH_LIMIT { 1.0 } else { d };
            d.min(TILE_LIMIT)
        };
        let dx = side(h[3], h[2]) * (xu - nu);
        let dy = side(h[3], h[0]) * (xv - nv);
        c = [[nu, nv + dy], [nu + dx, nv + dy], [nu + dx, nv], [nu, nv]];
        // Recalculated for corner 1.
        let dx = side(h[1], h[0]) * (xu - nu);
        let dy = side(h[2], h[1]) * (xv - nv);
        c[1][0] = c[0][0] + dx;
        c[1][1] = c[3][1] + dy;
    }
    // Keep the corners inside the texture class.
    let adj_v = c.iter().fold(0.0f32, |a, p| a.max(lo_vb - p[1]));
    for p in &mut c {
        p[1] += adj_v;
    }
    let adj_u = c.iter().fold(0.0f32, |a, p| a.max(p[0] - hi_ub));
    let adj_v = c.iter().fold(0.0f32, |a, p| a.max(p[1] - hi_vb));
    for p in &mut c {
        p[0] -= adj_u;
        p[1] -= adj_v;
    }
    (c, true)
}
/// Stretched cells split on the shorter height diagonal: getAlphaUVData's
/// `dz1 > dz2` override and renderExtraBlendTiles's forced flip.
fn cliff_flip(relief: Relief<'_>, sample: usize) -> bool {
    let h = relief.corners(sample);
    (h[0] - h[2]).abs() > (h[1] - h[3]).abs()
}
/// getAlphaUVData. Flag tests are separate ifs; a cliff stretch then chooses the
/// diagonal from the heights, even over a custom edge.
pub fn primary_blend(blend: &Blend, relief: Relief<'_>, sample: usize, full: bool) -> Overlay {
    let base = blend.indices[sample];
    let mut blend_index = blend.blend_indices[sample];
    if full {
        blend_index = 0;
    }
    let mut overlay = if blend_index == 0 {
        Overlay {
            uv: [[0.0; 2]; 4],
            alpha: [0; 4],
            flip: false,
            custom_edge: false,
        }
    } else {
        record_overlay(blend, blend_index)
    };
    let tile = if blend_index == 0 {
        base
    } else {
        blend.records[blend_index as usize].tile as i16
    };
    let (uv, stretched) = tile_uv(blend, relief, sample, tile, full);
    overlay.uv = uv;
    if stretched {
        overlay.flip = cliff_flip(relief, sample);
    }
    overlay
}
/// getExtraAlphaUVData uses independent references and the same corner-alpha
/// rules as getAlphaUVData. A zero reference omits the third-layer draw entirely.
/// A cliff stretch can only force the flip on.
pub fn extra_blend(blend: &Blend, relief: Relief<'_>, sample: usize) -> Option<Overlay> {
    let index = blend.extra_blend_indices[sample];
    (index != 0).then(|| {
        let mut overlay = record_overlay(blend, index);
        let tile = blend.records[index as usize].tile as i16;
        let (uv, stretched) = tile_uv(blend, relief, sample, tile, false);
        overlay.uv = uv;
        overlay.flip |= stretched && cliff_flip(relief, sample);
        overlay
    })
}
/// Corner alpha and flip of a blend record; UVs come from `tile_uv`.
fn record_overlay(blend: &Blend, blend_index: i16) -> Overlay {
    let record = &blend.records[blend_index as usize];
    let mut alpha = [0; 4];
    let mut flip = false;
    let inverted = record.inverted;
    if record.horiz != 0 {
        flip = inverted & FLIPPED_MASK != 0;
        if inverted & INVERTED_MASK != 0 {
            alpha[0] = 255;
            alpha[3] = 255;
        } else {
            alpha[1] = 255;
            alpha[2] = 255;
        }
    }
    if record.vert != 0 {
        flip = inverted & FLIPPED_MASK != 0;
        if inverted & INVERTED_MASK != 0 {
            alpha[0] = 255;
            alpha[1] = 255;
        } else {
            alpha[2] = 255;
            alpha[3] = 255;
        }
    }
    if record.right_diagonal != 0 {
        if inverted & INVERTED_MASK != 0 {
            alpha[1] = 255;
            if record.long_diagonal != 0 {
                alpha[0] = 255;
                alpha[2] = 255;
            }
        } else {
            flip = true;
            alpha[2] = 255;
            if record.long_diagonal != 0 {
                alpha[1] = 255;
                alpha[3] = 255;
            }
        }
    }
    if record.left_diagonal != 0 {
        if inverted & INVERTED_MASK != 0 {
            flip = true;
            alpha[0] = 255;
            if record.long_diagonal != 0 {
                alpha[1] = 255;
                alpha[3] = 255;
            }
        } else {
            alpha[3] = 255;
            if record.long_diagonal != 0 {
                alpha[0] = 255;
                alpha[2] = 255;
            }
        }
    }
    let custom_edge = record.custom_edge >= 0;
    if custom_edge {
        alpha = [0; 4];
        flip = false;
    }
    Overlay {
        uv: [[0.0; 2]; 4],
        alpha,
        flip,
        custom_edge,
    }
}
#[derive(Debug)]
pub struct ExtraBlend {
    /// Index in the rendered cell grid, whose row is one shorter than the samples.
    pub cell: usize,
    pub overlay: Overlay,
}
#[derive(Debug, Serialize)]
pub struct TerrainTexture {
    pub class: String,
    pub path: String,
    pub source: Source,
    pub sha256: String,
    pub width: usize,
    pub height: usize,
}
/// GlobalData's terrain filtering switches, before host graphics preferences.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Filtering {
    pub bilinear: bool,
    pub trilinear: bool,
}
#[derive(Debug, Serialize)]
pub struct Atlas {
    pub width: usize,
    pub height: usize,
    pub flipped_cells: usize,
    pub custom_edge_cells: usize,
    /// GlobalData `AdjustCliffTextures`, applied by `tile_uv`.
    pub adjust_cliffs: bool,
    /// Cells whose base tile UVs the cliff fix replaced or stretched.
    pub stretched_cells: usize,
    pub extra_blend_cells: usize,
    pub textures: Vec<TerrainTexture>,
    /// HeightMapRenderObjClass's optional static ground-lighting modulation.
    pub macro_noise: Option<crate::texture::Texture>,
    /// UseCloudMap's scrolling layer, suppressed for the map's night lighting.
    pub clouds: Option<crate::texture::Texture>,
    pub filtering: Filtering,
    pub coverage: &'static str,
    #[serde(skip)]
    pub rgba: Vec<u8>,
    /// One-pixel mip of each source tile (`blend.positions` order), for the radar.
    #[serde(skip)]
    pub tile_colors: Vec<[u8; 3]>,
    #[serde(skip)]
    pub cell_uvs: Vec<[[f32; 2]; 4]>,
    #[serde(skip)]
    pub cell_blend_uvs: Vec<[[f32; 2]; 4]>,
    #[serde(skip)]
    pub cell_blend_alpha: Vec<[f32; 4]>,
    #[serde(skip)]
    pub cell_flips: Vec<bool>,
    #[serde(skip)]
    pub extra_blends: Vec<ExtraBlend>,
}
/// readTiles reads stored rows verbatim, unlike the model TGA loader. No DDS
/// replacement, descriptor-driven flips or image-ID offsets occur on this path.
pub fn read_tga(data: &[u8]) -> Result<(usize, usize, Vec<[u8; 4]>)> {
    if data.len() < 18
        || data.len() > 32 * 1024 * 1024
        || data[0] != 0
        || data[1] != 0
        || !matches!(data[2], 2 | 10)
        || !matches!(data[16], 24 | 32)
    {
        return Err(Error("unsupported terrain TGA header".into()));
    }
    let w = usize::from(u16::from_le_bytes([data[12], data[13]]));
    let h = usize::from(u16::from_le_bytes([data[14], data[15]]));
    if w == 0 || h == 0 || w > 640 || h > 640 {
        return Err(Error("terrain TGA dimensions limit".into()));
    }
    let bpp = usize::from(data[16] / 8);
    let mut r = Reader::new(&data[18..]);
    let mut pixels = Vec::with_capacity(w * h);
    while pixels.len() < w * h {
        let (n, repeat) = if data[2] == 10 {
            let flag = r.byte()?;
            (usize::from(flag & 127) + 1, flag & 128 != 0)
        } else {
            (1, false)
        };
        if n > w * h - pixels.len() {
            return Err(Error("terrain TGA packet overflow".into()));
        }
        // Original asserts that RLE packets end at a row boundary.
        if data[2] == 10 && pixels.len() % w + n > w {
            return Err(Error("terrain TGA packet crosses row".into()));
        }
        let mut pixel = [0; 4];
        for i in 0..n {
            if i == 0 || !repeat {
                let p = r.take(bpp)?;
                pixel = [p[2], p[1], p[0], if bpp == 4 { p[3] } else { 255 }];
            }
            pixels.push(pixel);
        }
    }
    Ok((w, h, pixels))
}
fn terrain_names(vfs: &VirtualFileSystem) -> Result<std::collections::BTreeMap<String, String>> {
    let mut names = std::collections::BTreeMap::new();
    let mut current = None;
    for line in ini::lines(&vfs.read("data/ini/terrain.ini")?, "data/ini/terrain.ini")? {
        let tokens = ini::Tokens::new(&line.text).collect::<Vec<_>>();
        match tokens.as_slice() {
            ["Terrain", name] => current = Some((*name).to_owned()),
            ["Texture", name] => {
                if let Some(class) = &current {
                    // INI::parseTerrainDefinition reuses an existing named terrain.
                    names.insert(class.clone(), (*name).to_owned());
                }
            }
            ["End"] => current = None,
            _ => {}
        }
    }
    Ok(names)
}
pub fn load(vfs: &VirtualFileSystem, map: &HeightMap, blend: &Blend) -> Result<Atlas> {
    let names = terrain_names(vfs)?;
    let mut packed = vec![0u16; ATLAS_WIDTH * blend.atlas_height];
    // TileData keeps the 8-bit source pixels the radar mips (`getRGBDataForWidth(1)`).
    let mut source = vec![[0u8; 3]; ATLAS_WIDTH * blend.atlas_height];
    let mut textures = vec![];
    for class in &blend.classes {
        // readTexClass: an unknown Terrain opens no file and leaves its tiles unset.
        let Some(name) = names.get(&class.name) else {
            continue;
        };
        if name.contains(['/', '\\']) {
            return Err(Error("terrain texture must be a filename".into()));
        }
        let path = normalize_path(&format!("art/terrain/{name}"))?;
        let bytes = vfs.read(&path)?;
        let (w, h, pixels) = read_tga(&bytes)?;
        // countTiles/readTexClass: supported class must have its entire square.
        if w / TILE > 10 || h / TILE > 10 || w / TILE < class.width || h / TILE < class.width {
            return Err(Error(format!(
                "terrain texture too small for {}",
                class.name
            )));
        }
        let side = class.width * TILE;
        let [ox, oy] = class.origin;
        // readTiles + atlas tile-order reversal + per-tile scanline reversal.
        for y in 0..side {
            for x in 0..side {
                let [r, g, b, _] = pixels[(side - 1 - y) * w + x];
                source[(oy + y) * ATLAS_WIDTH + ox + x] = [r, g, b];
                packed[(oy + y) * ATLAS_WIDTH + ox + x] = 0x8000
                    + ((u16::from(r >> 3)) << 10)
                    + ((u16::from(g >> 3)) << 5)
                    + u16::from(b >> 3);
            }
        }
        // Original wrapped four-column and four-row class borders.
        for y in 0..side {
            for j in 0..4 {
                packed[(oy + y) * ATLAS_WIDTH + ox - 4 + j] =
                    packed[(oy + y) * ATLAS_WIDTH + ox + side - 4 + j];
                packed[(oy + y) * ATLAS_WIDTH + ox + side + j] =
                    packed[(oy + y) * ATLAS_WIDTH + ox + j];
            }
        }
        for j in 0..4 {
            for x in ox - 4..ox + side + 4 {
                packed[(oy - j - 1) * ATLAS_WIDTH + x] =
                    packed[(oy - j - 1 + side) * ATLAS_WIDTH + x];
                packed[(oy + j + side) * ATLAS_WIDTH + x] = packed[(oy + j) * ATLAS_WIDTH + x];
            }
        }
        textures.push(TerrainTexture {
            class: class.name.clone(),
            source: vfs.source(&path)?.clone(),
            path,
            sha256: hash(&bytes),
            width: w,
            height: h,
        });
    }
    let mut rgba = Vec::with_capacity(packed.len() * 4);
    for &p in &packed {
        let expand = |s: u32| {
            let v = ((p >> s) & 31u16) as u8;
            (v << 3) | (v >> 2)
        };
        rgba.extend([
            expand(10),
            expand(5),
            expand(0),
            if p & 0x8000 != 0 { 255 } else { 0 },
        ]);
    }
    let tile_colors = blend
        .positions
        .iter()
        .map(|&[x, y]| {
            if [x, y] == [0, 0] {
                return [0; 3];
            }
            let mut level: Vec<[u8; 3]> = (0..TILE * TILE)
                .map(|i| source[(y + i / TILE) * ATLAS_WIDTH + x + i % TILE])
                .collect();
            // TileData::doMip: rounded 2x2 averages down to one pixel.
            let mut row = TILE;
            while row > 1 {
                let half = row / 2;
                level = (0..half * half)
                    .map(|i| {
                        let (hx, hy) = (i % half * 2, i / half * 2);
                        let at = |dx, dy| level[(hy + dy) * row + hx + dx];
                        std::array::from_fn(|c| {
                            let sum: u32 = [at(0, 0), at(1, 0), at(0, 1), at(1, 1)]
                                .iter()
                                .map(|p| u32::from(p[c]))
                                .sum();
                            ((sum + 2) / 4) as u8
                        })
                    })
                    .collect();
                row = half;
            }
            level[0]
        })
        .collect();
    let noise = super::noise::load(vfs, map.world.lighting.as_ref().map(|l| l.time_of_day))?;
    let relief = Relief {
        samples: &map.samples,
        width: map.width as usize,
        adjust_cliffs: noise.adjust_cliffs,
    };
    let mut stretched_cells = 0;
    let mut cell_uvs = vec![];
    let mut cell_blend_uvs = vec![];
    let mut cell_blend_alpha = vec![];
    let mut cell_flips = vec![];
    let mut extra_blends = vec![];
    let mut flipped_cells = 0;
    let mut custom_edge_cells = 0;
    for y in 0..map.height - 1 {
        for x in 0..map.width - 1 {
            let sample = (y * map.width + x) as usize;
            let index = blend.indices[sample];
            let position = blend.positions[index as usize >> 2];
            if position == [0, 0] {
                return Err(Error("terrain cell references missing base tile".into()));
            }
            for blend_index in [
                blend.blend_indices[sample],
                blend.extra_blend_indices[sample],
            ] {
                if blend_index == 0 {
                    continue;
                }
                let tile = blend.records[blend_index as usize].tile as usize;
                if blend.positions[tile >> 2] == [0, 0] {
                    return Err(Error("terrain cell references missing blend tile".into()));
                }
            }
            let overlay = primary_blend(blend, relief, sample, false);
            if overlay.flip {
                flipped_cells += 1;
            }
            if overlay.custom_edge {
                custom_edge_cells += 1;
            }
            let (base_uv, stretched) = tile_uv(blend, relief, sample, index, false);
            stretched_cells += usize::from(stretched);
            cell_uvs.push(base_uv);
            cell_blend_uvs.push(overlay.uv);
            cell_blend_alpha.push(overlay.alpha.map(|a| f32::from(a) / 255.0));
            cell_flips.push(overlay.flip);
            if let Some(overlay) = extra_blend(blend, relief, sample) {
                extra_blends.push(ExtraBlend {
                    cell: (y * (map.width - 1) + x) as usize,
                    overlay,
                });
            }
        }
    }
    Ok(Atlas {
        width: ATLAS_WIDTH,
        height: blend.atlas_height,
        flipped_cells,
        custom_edge_cells,
        adjust_cliffs: noise.adjust_cliffs,
        stretched_cells,
        extra_blend_cells: extra_blends.len(),
        textures,
        macro_noise: noise.macro_noise,
        clouds: noise.clouds,
        filtering: noise.filtering,
        coverage: "primary and extra blend overlays on base tiles with cliff UV adjustment; custom edges excluded; three A1R5G5B5 box-filtered atlas levels in game client",
        rgba,
        tile_colors,
        cell_uvs,
        cell_blend_uvs,
        cell_blend_alpha,
        cell_flips,
        extra_blends,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    const FLAT: Relief<'static> = Relief {
        samples: &[0; 4],
        width: 2,
        adjust_cliffs: true,
    };

    /// BlendTileData v8 with one 1x1 class (tile 0 at atlas [4, 4], height 128),
    /// primary reference 1 and extra reference 2.
    fn one_cell() -> (HeightMap, Vec<u8>) {
        let map = HeightMap {
            width: 2,
            height: 2,
            border: 0,
            boundaries: vec![],
            samples: vec![0; 4],
            blend: None,
            polygons: None,
            world: Default::default(),
        };
        let mut bytes = 4i32.to_le_bytes().to_vec();
        for values in [[0i16; 4], [1, 0, 0, 0], [2, 0, 0, 0], [0; 4]] {
            for value in values {
                bytes.extend(value.to_le_bytes());
            }
        }
        bytes.extend([0; 2]); // packed cliff bits
        for value in [1i32, 3, 1, 1, 0, 1, 1, 0] {
            bytes.extend(value.to_le_bytes());
        }
        bytes.extend(4u16.to_le_bytes());
        bytes.extend(b"Sand");
        bytes.extend([0; 8]); // no edge tiles/classes
        for (tile, flags) in [(0i32, [1, 0, 0, 0, 0, 0]), (3, [0, 0, 1, 0, 0, 0])] {
            bytes.extend(tile.to_le_bytes());
            bytes.extend(flags);
            bytes.extend((-1i32).to_le_bytes());
            bytes.extend(0x7ada0000u32.to_le_bytes());
        }
        (map, bytes)
    }

    /// Source-derived synthetic getUVForTileIndex/getAlphaUVData cases on tile 0's
    /// quarter (U 4..36/2048, V 36..68/128) in its class (V 4..68/128). Expected
    /// corners are worked by hand from the original arithmetic.
    #[test]
    fn cliff_uvs_follow_the_original_stretch_rules() {
        let (map, bytes) = one_cell();
        let mut blend = decode(&bytes, 8, &map).unwrap();
        let at = |samples: &'static [u8; 4], adjust_cliffs| Relief {
            samples,
            width: 2,
            adjust_cliffs,
        };
        let px = |u: f32, v: f32| [u / 2048.0, v / 128.0];
        let quarter = [px(4.0, 68.0), px(36.0, 68.0), px(36.0, 36.0), px(4.0, 36.0)];
        // Below STRETCH_LIMIT (20 * 0.0625 < 1.5), or AdjustCliffTextures off.
        let gentle = at(&[0, 0, 20, 0], true);
        assert_eq!(tile_uv(&blend, gentle, 0, 0, false), (quarter, false));
        let low_corner = at(&[0, 64, 64, 64], true);
        assert_eq!(
            tile_uv(&blend, at(&[0, 64, 64, 64], false), 0, 0, false),
            (quarter, false)
        );
        // A small diamond under DIAMOND_STRETCH_LIMIT keeps its UVs.
        let diamond = at(&[0, 20, 36, 20], true);
        assert_eq!(tile_uv(&blend, diamond, 0, 0, false), (quarter, false));
        // One low corner: V0 moves a whole class span (divisor 1), then every V
        // shifts back inside the class.
        let one_low = [px(4.0, 68.0), px(36.0, 36.0), px(36.0, 4.0), px(4.0, 4.0)];
        assert_eq!(tile_uv(&blend, low_corner, 0, 0, false), (one_low, true));
        // Two up, two down: the left edge stretches by min(sqrt(1 + 4^2), 4).
        let wall = at(&[0, 0, 64, 64], true);
        let tall = [
            px(4.0, 68.0),
            px(36.0, 68.0),
            px(36.0, -60.0),
            px(4.0, -60.0),
        ];
        assert_eq!(tile_uv(&blend, wall, 0, 0, false), (tall, true));

        // A stretched cell takes the shorter height diagonal, even over the
        // record's own flip or a custom edge; extra layers can only gain a flip.
        let primary = primary_blend(&blend, low_corner, 0, false);
        assert_eq!(primary.uv, one_low);
        assert!(primary.flip, "|h0 - h2| = 64 > |h1 - h3| = 0");
        blend.records[1].custom_edge = 0;
        assert!(primary_blend(&blend, low_corner, 0, false).flip);
        assert!(
            !primary_blend(&blend, wall, 0, false).flip,
            "64 is not > 64"
        );
        assert!(extra_blend(&blend, wall, 0).unwrap().flip);
        blend.records[2].right_diagonal = 0;
        assert!(!extra_blend(&blend, wall, 0).unwrap().flip);
        assert!(extra_blend(&blend, low_corner, 0).unwrap().flip);

        // Saved TCliffInfo UVs replace the quarter when both tiles share a
        // class: U + class U, V * (2048 / 128) + class top; the record's flip
        // byte decides whether the heights choose the diagonal.
        blend.cliff_indices[0] = 1;
        blend.cliff_info.push(CliffInfo {
            tile: 2,
            uv: [
                [0.0, 0.0],
                [0.015625, 0.0],
                [0.015625, -0.03125],
                [0.0, -0.03125],
            ],
            flip: false,
        });
        let saved = [px(4.0, 68.0), px(36.0, 68.0), px(36.0, 4.0), px(4.0, 4.0)];
        assert_eq!(tile_uv(&blend, gentle, 0, 0, false), (saved, false));
        blend.cliff_info[1].flip = true;
        assert_eq!(tile_uv(&blend, gentle, 0, 0, false), (saved, true));
        // Samples are row-major, so corner 3 is sample 2: |0 - 0| is not > |0 - 20|.
        assert!(!primary_blend(&blend, gentle, 0, false).flip);
        // Another class's record falls back to the height rules.
        blend.cliff_info[1].tile = 4;
        assert_eq!(tile_uv(&blend, low_corner, 0, 0, false), (one_low, true));
        assert!(!tile_uv(&blend, gentle, 0, 0, true).1);
    }

    /// Synthetic BlendTileData v8: independent primary/extra references, with
    /// corner expectations from getAlphaUVData and getExtraAlphaUVData.
    #[test]
    fn extra_blend_keeps_independent_references_and_corner_rules() {
        let (map, mut bytes) = one_cell();
        let mut blend = decode(&bytes, 8, &map).unwrap();
        assert_eq!(blend.extra_blend_indices, [2, 0, 0, 0]);
        assert_eq!(blend.extra_blended_cells, 1);
        let primary = primary_blend(&blend, FLAT, 0, false);
        let extra = extra_blend(&blend, FLAT, 0).unwrap();
        assert_eq!(primary.alpha, [0, 255, 255, 0]);
        assert!(!primary.flip);
        assert_eq!(extra.alpha, [0, 0, 255, 0]);
        assert!(extra.flip);
        assert_ne!(extra.uv, primary.uv);
        assert!(extra_blend(&blend, FLAT, 1).is_none());
        assert_eq!(primary_blend(&blend, FLAT, 0, true).alpha, [0; 4]);
        assert_eq!(extra_blend(&blend, FLAT, 0), Some(extra));

        // Inverted long diagonals and forced horizontal flips are independent
        // of the primary layer; custom edges suppress their alpha and flip.
        blend.records[2].long_diagonal = 1;
        blend.records[2].inverted = 1;
        let extra = extra_blend(&blend, FLAT, 0).unwrap();
        assert_eq!(extra.alpha, [255, 255, 255, 0]);
        assert!(!extra.flip);
        blend.records[2].right_diagonal = 0;
        blend.records[2].left_diagonal = 1;
        let extra = extra_blend(&blend, FLAT, 0).unwrap();
        assert_eq!(extra.alpha, [255, 255, 0, 255]);
        assert!(extra.flip);
        blend.records[2].left_diagonal = 0;
        blend.records[2].horiz = 1;
        blend.records[2].inverted = 3;
        let extra = extra_blend(&blend, FLAT, 0).unwrap();
        assert_eq!(extra.alpha, [255, 0, 0, 255]);
        assert!(extra.flip);
        blend.records[2].custom_edge = 0;
        let extra = extra_blend(&blend, FLAT, 0).unwrap();
        assert_eq!(extra.alpha, [0; 4]);
        assert!(!extra.flip);

        bytes[20..22].copy_from_slice(&3i16.to_le_bytes());
        assert!(decode(&bytes, 8, &map).is_err());
    }
}
