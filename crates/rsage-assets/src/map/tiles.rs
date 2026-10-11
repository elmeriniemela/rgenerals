//! Stock BlendTileData/base atlas subset; see docs/TERRAIN.md for excluded layers.
use super::{HeightMap, Reader, hash};
use crate::{
    Error, Result, ini, normalize_path,
    vfs::{Source, VirtualFileSystem},
};
use serde::Serialize;
use sha2::{Digest, Sha256};

pub const ATLAS_WIDTH: usize = 2048;
const TILE: usize = 64;
const OFFSET: usize = 8;
#[derive(Debug, Clone, Serialize)]
pub struct Class {
    pub first_tile: usize,
    pub num_tiles: usize,
    pub width: usize,
    pub name: String,
    pub origin: [usize; 2],
}
#[derive(Debug, Serialize)]
pub struct Blend {
    pub version: u16,
    pub bitmap_tiles: usize,
    pub blended_tiles: usize,
    pub cliff_records: usize,
    pub classes: Vec<Class>,
    pub edge_classes: usize,
    pub blended_cells: usize,
    pub extra_blended_cells: usize,
    pub cliff_cells: usize,
    pub tile_indices_sha256: String,
    #[serde(skip)]
    pub indices: Vec<i16>,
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
    r.take(stride * map.height as usize)?;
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
    for _ in 1..blended_tiles {
        r.i32()?;
        r.take(6)?;
        r.i32()?;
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
        version,
        bitmap_tiles,
        blended_tiles,
        cliff_records,
        classes,
        edge_classes,
        blended_cells: blend.iter().filter(|&&i| i != 0).count(),
        extra_blended_cells: extra.iter().filter(|&&i| i != 0).count(),
        cliff_cells: cliff.iter().filter(|&&i| i != 0).count(),
        tile_indices_sha256: hash(index_bytes),
        indices,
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
#[derive(Debug, Serialize)]
pub struct TerrainTexture {
    pub class: String,
    pub path: String,
    pub source: Source,
    pub sha256: String,
    pub width: usize,
    pub height: usize,
}
#[derive(Debug, Serialize)]
pub struct Atlas {
    pub width: usize,
    pub height: usize,
    pub packed_a1r5g5b5_sha256: String,
    pub rgba_sha256: String,
    pub cell_uv_sha256: String,
    pub textures: Vec<TerrainTexture>,
    pub coverage: &'static str,
    #[serde(skip)]
    pub rgba: Vec<u8>,
    #[serde(skip)]
    pub cell_uvs: Vec<[[f32; 2]; 4]>,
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
    let mut cell_uvs = vec![];
    for y in 0..map.height - 1 {
        for x in 0..map.width - 1 {
            let index = blend.indices[(y * map.width + x) as usize];
            let position = blend.positions[index as usize >> 2];
            if position == [0, 0] {
                return Err(Error("terrain cell references missing base tile".into()));
            }
            cell_uvs.push(uv(index, position, blend.atlas_height, false));
        }
    }
    Ok(Atlas {
        width: ATLAS_WIDTH,
        height: blend.atlas_height,
        packed_a1r5g5b5_sha256: hash(
            &packed
                .iter()
                .flat_map(|v| v.to_le_bytes())
                .collect::<Vec<_>>(),
        ),
        rgba_sha256: hash(&rgba),
        cell_uv_sha256: hash(
            &cell_uvs
                .iter()
                .flatten()
                .flatten()
                .flat_map(|v| v.to_le_bytes())
                .collect::<Vec<_>>(),
        ),
        textures,
        coverage: "base tiles only; blend overlays, cliff UV adjustments/diagonals and mipmaps excluded",
        rgba,
        cell_uvs,
    })
}

/// Identity of actual upload coordinates, in original cell/corner/f32-bit order.
pub fn uv_sha256(coords: impl Iterator<Item = [f32; 2]>) -> String {
    let mut hash = Sha256::new();
    for uv in coords {
        for v in uv {
            hash.update(v.to_le_bytes());
        }
    }
    hash.finalize().iter().map(|b| format!("{b:02x}")).collect()
}
