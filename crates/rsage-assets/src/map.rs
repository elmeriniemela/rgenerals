//! Bounded stock CkMp map/height reader. Translated format/RefPack behavior derives
//! from EA DataChunk.cpp, CompressionManager.cpp, EAC/refdecode.cpp and
//! WorldHeightMap.cpp. See docs/NOTICE.md and docs/TERRAIN.md for the exact scope.
use crate::{
    Error, Result, normalize_path,
    vfs::{Source, VirtualFileSystem},
};
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;

pub mod objects;
pub mod polygons;
pub mod scripts;
pub mod tiles;

pub const MAX_MAP_BYTES: usize = 64 * 1024 * 1024;
pub const MAX_SAMPLES: usize = 4 * 1024 * 1024;
pub const XY_SCALE: f32 = 10.0;
pub const HEIGHT_SCALE: f32 = XY_SCALE / 16.0;

#[derive(Debug)]
pub struct HeightMap {
    pub width: u32,
    pub height: u32,
    pub border: u32,
    pub boundaries: Vec<[i32; 2]>,
    pub samples: Vec<u8>,
    pub blend: Option<tiles::Blend>,
    pub polygons: Option<polygons::Polygons>,
    pub world: objects::World,
}
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct ChunkSummary {
    pub name: String,
    pub version: u16,
    pub bytes: u32,
}
#[derive(Debug, Serialize)]
pub struct MapSummary {
    pub compression: String,
    pub stored_bytes: usize,
    pub decoded_bytes: usize,
    pub stored_sha256: String,
    pub decoded_sha256: String,
    pub heights_sha256: String,
    pub width: u32,
    pub height: u32,
    pub border: u32,
    pub boundaries: Vec<[i32; 2]>,
    pub min_height_sample: u8,
    pub max_height_sample: u8,
    pub xy_scale: f32,
    pub height_scale: f32,
    pub chunks: Vec<ChunkSummary>,
    pub blend: Option<serde_json::Value>,
    pub polygons: Option<polygons::Summary>,
    pub world: objects::Summary,
}
#[derive(Debug, Serialize)]
pub struct LoadedMap {
    pub path: String,
    pub content_fingerprint: String,
    pub source: Source,
    pub summary: MapSummary,
    pub terrain_texture: Option<tiles::Atlas>,
    #[serde(skip)]
    pub terrain: HeightMap,
}
pub fn load(vfs: &VirtualFileSystem, path: &str) -> Result<LoadedMap> {
    let path = normalize_path(path)?;
    let source = vfs.source(&path)?.clone();
    if source.size > MAX_MAP_BYTES as u64 {
        return Err(Error("map exceeds stored size limit".into()));
    }
    let (terrain, summary) = decode(&vfs.read(&path)?)?;
    let terrain_texture = terrain
        .blend
        .as_ref()
        .map(|blend| tiles::load(vfs, &terrain, blend))
        .transpose()?;
    Ok(LoadedMap {
        path,
        content_fingerprint: vfs.fingerprint.clone(),
        source,
        summary,
        terrain,
        terrain_texture,
    })
}
fn hash(data: &[u8]) -> String {
    Sha256::digest(data)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}
struct Reader<'a> {
    data: &'a [u8],
    pos: usize,
}
impl<'a> Reader<'a> {
    fn new(data: &'a [u8]) -> Self {
        Self { data, pos: 0 }
    }
    fn take(&mut self, len: usize) -> Result<&'a [u8]> {
        let end = self
            .pos
            .checked_add(len)
            .ok_or_else(|| Error("map offset overflow".into()))?;
        let bytes = self
            .data
            .get(self.pos..end)
            .ok_or_else(|| Error("truncated map data".into()))?;
        self.pos = end;
        Ok(bytes)
    }
    fn byte(&mut self) -> Result<u8> {
        Ok(self.take(1)?[0])
    }
    fn u16(&mut self) -> Result<u16> {
        Ok(u16::from_le_bytes(self.take(2)?.try_into().unwrap()))
    }
    fn u32(&mut self) -> Result<u32> {
        Ok(u32::from_le_bytes(self.take(4)?.try_into().unwrap()))
    }
    fn i32(&mut self) -> Result<i32> {
        Ok(self.u32()? as i32)
    }
    fn be(&mut self, len: usize) -> Result<usize> {
        Ok(self
            .take(len)?
            .iter()
            .fold(0, |acc, b| (acc << 8) | usize::from(*b)))
    }
    fn done(&self) -> bool {
        self.pos == self.data.len()
    }
}

/// Original REF_decode forms and overlapping byte-copy order, with bounds checks.
/// Returns output and consumed input, including the end marker/literal tail.
pub fn refpack(data: &[u8], expected: usize) -> Result<(Vec<u8>, usize)> {
    if expected == 0 || expected > MAX_MAP_BYTES {
        return Err(Error("invalid RefPack output size".into()));
    }
    let mut r = Reader::new(data);
    let kind = r.be(2)?;
    if !matches!(kind, 0x10fb | 0x11fb | 0x90fb | 0x91fb) {
        return Err(Error("unsupported RefPack header".into()));
    }
    let size_bytes = if kind & 0x8000 != 0 { 4 } else { 3 };
    if kind & 0x100 != 0 {
        r.take(size_bytes)?;
    }
    if r.be(size_bytes)? != expected {
        return Err(Error("RefPack size headers disagree".into()));
    }
    let mut out = Vec::with_capacity(expected);
    loop {
        let first = usize::from(r.byte()?);
        let (literals, length, distance, end) = if first & 0x80 == 0 {
            let second = usize::from(r.byte()?);
            (
                first & 3,
                ((first & 0x1c) >> 2) + 3,
                ((first & 0x60) << 3) + second + 1,
                false,
            )
        } else if first & 0x40 == 0 {
            let second = usize::from(r.byte()?);
            let third = usize::from(r.byte()?);
            (
                second >> 6,
                (first & 0x3f) + 4,
                ((second & 0x3f) << 8) + third + 1,
                false,
            )
        } else if first & 0x20 == 0 {
            let second = usize::from(r.byte()?);
            let third = usize::from(r.byte()?);
            let fourth = usize::from(r.byte()?);
            (
                first & 3,
                ((first & 0x0c) >> 2 << 8) + fourth + 5,
                ((first & 0x10) >> 4 << 16) + (second << 8) + third + 1,
                false,
            )
        } else {
            let run = ((first & 0x1f) << 2) + 4;
            if run <= 112 {
                (run, 0, 0, false)
            } else {
                (first & 3, 0, 0, true)
            }
        };
        if literals + length > expected - out.len() {
            return Err(Error("RefPack output exceeds declared size".into()));
        }
        out.extend_from_slice(r.take(literals)?);
        if length > 0 {
            if distance > out.len() {
                return Err(Error("RefPack back-reference precedes output".into()));
            }
            for _ in 0..length {
                let byte = out[out.len() - distance];
                out.push(byte);
            }
        }
        if end {
            break;
        }
    }
    if out.len() != expected {
        return Err(Error("RefPack output size mismatch".into()));
    }
    Ok((out, r.pos))
}

/// DataChunkInput's CkMp table of contents: symbol ID -> name.
fn symbol_table(r: &mut Reader<'_>) -> Result<BTreeMap<u32, String>> {
    if r.take(4)? != b"CkMp" {
        return Err(Error("missing CkMp table".into()));
    }
    let count = r.i32()?;
    if !(1..=4096).contains(&count) {
        return Err(Error("invalid map symbol count".into()));
    }
    let mut symbols = BTreeMap::new();
    for _ in 0..count {
        let len = usize::from(r.byte()?);
        let name = r
            .take(len)?
            .iter()
            .map(|b| char::from(*b))
            .collect::<String>();
        let id = r.u32()?;
        // Original prepends mappings and resolves the last matching ID first.
        symbols.insert(id, name);
    }
    Ok(symbols)
}

pub fn decode(stored: &[u8]) -> Result<(HeightMap, MapSummary)> {
    if stored.len() > MAX_MAP_BYTES {
        return Err(Error("map exceeds stored size limit".into()));
    }
    let (compression, data) = if stored.starts_with(b"EAR\0") {
        let mut r = Reader::new(stored);
        r.take(4)?;
        let len = r.u32()? as usize;
        let (out, consumed) = refpack(&stored[8..], len)?;
        if consumed != stored.len() - 8 {
            return Err(Error("trailing RefPack data".into()));
        }
        ("EAR/RefPack".to_owned(), out)
    } else if stored.len() >= 4
        && &stored[..2] == b"ZL"
        && (b'1'..=b'9').contains(&stored[2])
        && stored[3] == 0
    {
        let mut r = Reader::new(stored);
        r.take(4)?;
        let len = r.u32()? as usize;
        if len == 0 || len > MAX_MAP_BYTES {
            return Err(Error("invalid zlib map size".into()));
        }
        let mut out = vec![0; len];
        let mut decoder = flate2::Decompress::new(true);
        let status = decoder
            .decompress(&stored[8..], &mut out, flate2::FlushDecompress::Finish)
            .map_err(|e| Error(format!("invalid zlib map: {e}")))?;
        if status != flate2::Status::StreamEnd
            || decoder.total_out() != len as u64
            || decoder.total_in() != stored.len() as u64 - 8
        {
            return Err(Error("zlib map size/stream mismatch".into()));
        }
        (String::from_utf8_lossy(&stored[..3]).into_owned(), out)
    } else if stored.starts_with(b"CkMp") {
        ("uncompressed".to_owned(), stored.to_vec())
    } else {
        return Err(Error("unsupported map compression/container".into()));
    };
    let mut r = Reader::new(&data);
    let symbols = symbol_table(&mut r)?;
    let mut chunks = vec![];
    let mut height = None;
    let mut blend = None;
    let mut polygons = None;
    let mut world = objects::World::default();
    while !r.done() {
        if chunks.len() >= 4096 {
            return Err(Error("too many map chunks".into()));
        }
        let id = r.u32()?;
        let version = r.u16()?;
        let size = r.i32()?;
        if size < 0 {
            return Err(Error("negative map chunk size".into()));
        }
        let payload = r.take(size as usize)?;
        let name = symbols
            .get(&id)
            .ok_or_else(|| Error("unknown map chunk symbol".into()))?
            .clone();
        if name == "HeightMapData" {
            if height.is_some() {
                return Err(Error("duplicate HeightMapData unsupported".into()));
            }
            height = Some(read_heights(payload, version)?);
        }
        if name == "BlendTileData" {
            if blend.is_some() {
                return Err(Error("duplicate BlendTileData".into()));
            }
            blend = Some((payload, version));
        }
        if name == "PolygonTriggers" {
            if polygons.is_some() {
                return Err(Error("duplicate PolygonTriggers".into()));
            }
            polygons = Some(polygons::decode(payload, version)?);
        }
        match name.as_str() {
            "ObjectsList" => world
                .objects
                .extend(objects::objects(payload, version, &symbols)?),
            "SidesList" => world.sides = Some(objects::sides(payload, version, &symbols)?),
            "WaypointsList" => world.waypoint_links = objects::waypoint_links(payload, version)?,
            "WorldInfo" => world.info = Some(objects::world_info(payload, &symbols)?),
            "GlobalLighting" => world.lighting = Some(objects::lighting(payload, version)?),
            _ => {}
        }
        chunks.push(ChunkSummary {
            name,
            version,
            bytes: size as u32,
        });
    }
    let mut terrain = height.ok_or_else(|| Error("map has no HeightMapData".into()))?;
    terrain.blend = blend
        .map(|(data, version)| tiles::decode(data, version, &terrain))
        .transpose()?;
    terrain.polygons = polygons;
    terrain.world = world;
    let summary = MapSummary {
        polygons: terrain.polygons.as_ref().map(polygons::Polygons::summary),
        world: terrain.world.summary(),
        blend: terrain
            .blend
            .as_ref()
            .map(serde_json::to_value)
            .transpose()?,
        compression,
        stored_bytes: stored.len(),
        decoded_bytes: data.len(),
        stored_sha256: hash(stored),
        decoded_sha256: hash(&data),
        heights_sha256: hash(&terrain.samples),
        width: terrain.width,
        height: terrain.height,
        border: terrain.border,
        boundaries: terrain.boundaries.clone(),
        min_height_sample: *terrain.samples.iter().min().unwrap(),
        max_height_sample: *terrain.samples.iter().max().unwrap(),
        xy_scale: XY_SCALE,
        height_scale: HEIGHT_SCALE,
        chunks,
    };
    Ok((terrain, summary))
}
fn read_heights(data: &[u8], version: u16) -> Result<HeightMap> {
    if !(2..=4).contains(&version) {
        return Err(Error(format!(
            "unsupported HeightMapData version {version}"
        )));
    }
    let mut r = Reader::new(data);
    let width = r.i32()?;
    let height = r.i32()?;
    if !(2..=4096).contains(&width)
        || !(2..=4096).contains(&height)
        || width as usize * height as usize > MAX_SAMPLES
    {
        return Err(Error("invalid/unsupported heightmap dimensions".into()));
    }
    let border = if version >= 3 { r.i32()? } else { 0 };
    if border < 0 || border > (width - 1) / 2 || border > (height - 1) / 2 {
        return Err(Error("invalid heightmap border".into()));
    }
    let boundaries = if version >= 4 {
        let count = r.i32()?;
        if !(0..=256).contains(&count) {
            return Err(Error("invalid heightmap boundary count".into()));
        }
        let mut boundaries = Vec::with_capacity(count as usize);
        for _ in 0..count {
            boundaries.push([r.i32()?, r.i32()?]);
        }
        boundaries
    } else {
        vec![[width - 2 * border, height - 2 * border]]
    };
    let size = r.i32()?;
    if size != width * height {
        return Err(Error("heightmap sample count mismatch".into()));
    }
    let samples = r.take(size as usize)?.to_vec();
    if !r.done() {
        return Err(Error("trailing heightmap data".into()));
    }
    Ok(HeightMap {
        width: width as u32,
        height: height as u32,
        border: border as u32,
        boundaries,
        samples,
        blend: None,
        polygons: None,
        world: Default::default(),
    })
}
