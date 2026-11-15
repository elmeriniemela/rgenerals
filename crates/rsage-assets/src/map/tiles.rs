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
    if !(7..=8).contains(&version) {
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
    let stride = if version == 7 {
        (map.width as usize + 1) / 8
    } else {
        (map.width as usize).div_ceil(8)
    };
    let saved_cliff = r.take(stride * map.height as usize)?;
    let cliff_stride = (map.width as usize).div_ceil(8);
    let mut cliff_state = vec![0; cliff_stride * map.height as usize];
    for y in 0..map.height as usize {
        cliff_state[y * cliff_stride..y * cliff_stride + stride]
            .copy_from_slice(&saved_cliff[y * stride..(y + 1) * stride]);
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
    for _ in 1..cliff_records {
        r.i32()?;
        for _ in 0..8 {
            if !f32::from_bits(r.u32()?).is_finite() {
                return Err(Error("nonfinite cliff UV".into()));
            }
        }
        r.take(2)?;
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
/// Original getUVForNdx + base getUVForTileIndex corner order (no cliff stretch).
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
/// getAlphaUVData with the stock base getUVForTileIndex branch. Cliff stretch
/// stays false because AdjustCliffTextures is off. Flag tests are separate ifs.
pub fn primary_blend(blend: &Blend, sample: usize, full: bool) -> Overlay {
    let base = blend.indices[sample];
    let mut blend_index = blend.blend_indices[sample];
    if full {
        blend_index = 0;
    }
    let corners = |index: i16| {
        uv(
            index,
            blend.positions[index as usize >> 2],
            blend.atlas_height,
            full,
        )
    };
    if blend_index == 0 {
        return Overlay {
            uv: corners(base),
            alpha: [0; 4],
            flip: false,
            custom_edge: false,
        };
    }
    record_overlay(blend, blend_index, full)
}
/// getExtraAlphaUVData uses independent references and the same corner-alpha
/// rules as getAlphaUVData. A zero reference omits the third-layer draw entirely.
pub fn extra_blend(blend: &Blend, sample: usize) -> Option<Overlay> {
    let index = blend.extra_blend_indices[sample];
    (index != 0).then(|| record_overlay(blend, index, false))
}
fn record_overlay(blend: &Blend, blend_index: i16, full: bool) -> Overlay {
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
        uv: uv(
            record.tile as i16,
            blend.positions[record.tile as usize >> 2],
            blend.atlas_height,
            full,
        ),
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
        let name = names
            .get(&class.name)
            .ok_or_else(|| Error(format!("missing Terrain {}", class.name)))?;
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
            let overlay = primary_blend(blend, sample, false);
            if overlay.flip {
                flipped_cells += 1;
            }
            if overlay.custom_edge {
                custom_edge_cells += 1;
            }
            cell_uvs.push(uv(index, position, blend.atlas_height, false));
            cell_blend_uvs.push(overlay.uv);
            cell_blend_alpha.push(overlay.alpha.map(|a| f32::from(a) / 255.0));
            cell_flips.push(overlay.flip);
            if let Some(overlay) = extra_blend(blend, sample) {
                extra_blends.push(ExtraBlend {
                    cell: (y * (map.width - 1) + x) as usize,
                    overlay,
                });
            }
        }
    }
    let noise = super::noise::load(vfs, map.world.lighting.as_ref().map(|l| l.time_of_day))?;
    Ok(Atlas {
        width: ATLAS_WIDTH,
        height: blend.atlas_height,
        flipped_cells,
        custom_edge_cells,
        extra_blend_cells: extra_blends.len(),
        textures,
        macro_noise: noise.macro_noise,
        clouds: noise.clouds,
        filtering: noise.filtering,
        coverage: "primary and extra blend overlays on base tiles; custom edges and cliff UV/stretch excluded; three A1R5G5B5 box-filtered atlas levels in viewer",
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

    /// Synthetic BlendTileData v8: independent primary/extra references, with
    /// corner expectations from getAlphaUVData and getExtraAlphaUVData.
    #[test]
    fn extra_blend_keeps_independent_references_and_corner_rules() {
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
        let mut blend = decode(&bytes, 8, &map).unwrap();
        assert_eq!(blend.extra_blend_indices, [2, 0, 0, 0]);
        assert_eq!(blend.extra_blended_cells, 1);
        let primary = primary_blend(&blend, 0, false);
        let extra = extra_blend(&blend, 0).unwrap();
        assert_eq!(primary.alpha, [0, 255, 255, 0]);
        assert!(!primary.flip);
        assert_eq!(extra.alpha, [0, 0, 255, 0]);
        assert!(extra.flip);
        assert_ne!(extra.uv, primary.uv);
        assert!(extra_blend(&blend, 1).is_none());
        assert_eq!(primary_blend(&blend, 0, true).alpha, [0; 4]);
        assert_eq!(extra_blend(&blend, 0), Some(extra));

        // Inverted long diagonals and forced horizontal flips are independent
        // of the primary layer; custom edges suppress their alpha and flip.
        blend.records[2].long_diagonal = 1;
        blend.records[2].inverted = 1;
        let extra = extra_blend(&blend, 0).unwrap();
        assert_eq!(extra.alpha, [255, 255, 255, 0]);
        assert!(!extra.flip);
        blend.records[2].right_diagonal = 0;
        blend.records[2].left_diagonal = 1;
        let extra = extra_blend(&blend, 0).unwrap();
        assert_eq!(extra.alpha, [255, 255, 0, 255]);
        assert!(extra.flip);
        blend.records[2].left_diagonal = 0;
        blend.records[2].horiz = 1;
        blend.records[2].inverted = 3;
        let extra = extra_blend(&blend, 0).unwrap();
        assert_eq!(extra.alpha, [255, 0, 0, 255]);
        assert!(extra.flip);
        blend.records[2].custom_edge = 0;
        let extra = extra_blend(&blend, 0).unwrap();
        assert_eq!(extra.alpha, [0; 4]);
        assert!(!extra.flip);

        bytes[20..22].copy_from_slice(&3i16.to_le_bytes());
        assert!(decode(&bytes, 8, &map).is_err());
    }
}
