//! Bounded stock texture loading and MissingTexture recovery. DXT1/5 colors
//! follow the original CPU fallback; DXT3 adds the hardware path's explicit alpha.
//! TGA rows follow TextureLoadTaskClass's DX8 flip.
use crate::{
    Error, Result, normalize_path,
    vfs::{Source, VirtualFileSystem},
};
use serde::Serialize;
use sha2::{Digest, Sha256};
const MAX_BYTES: usize = 32 * 1024 * 1024;
const MAX_PIXELS: usize = 4 * 1024 * 1024;
pub(crate) fn hash(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}
#[derive(Debug, Clone, Serialize)]
pub struct Image {
    pub format: &'static str,
    pub width: u32,
    pub height: u32,
    pub stored_mip_count: u32,
    pub decoded_mip_count: u32,
    #[serde(skip)]
    pub rgba: Vec<u8>,
    /// Stored or generated levels after `rgba`, populated by `load_mipmapped`.
    #[serde(skip)]
    pub lower_mips: Vec<Vec<u8>>,
}
#[derive(Debug, Serialize)]
pub struct Texture {
    pub requested_name: String,
    pub path: String,
    /// Generated MissingTexture surfaces have no installation file or digest.
    pub source: Option<Source>,
    pub bytes: usize,
    pub sha256: Option<String>,
    pub load_failures: Vec<LoadFailure>,
    pub image: Image,
}
#[derive(Debug, Serialize)]
pub struct LoadFailure {
    pub path: String,
    pub reason: String,
}
// Unsupported, valid formats remain visible boundaries. Invalid input can use
// the loader's recovery path without disguising an unported decoder as missing.
struct DecodeFailure {
    error: Error,
    unsupported: bool,
}
impl From<Error> for DecodeFailure {
    fn from(error: Error) -> Self {
        Self {
            error,
            unsupported: false,
        }
    }
}
fn invalid(message: &str) -> DecodeFailure {
    Error(message.into()).into()
}
fn unsupported(message: &str) -> DecodeFailure {
    DecodeFailure {
        error: Error(message.into()),
        unsupported: true,
    }
}
fn dimensions(w: u32, h: u32) -> Result<usize> {
    if w == 0 || h == 0 || w > 4096 || h > 4096 || u64::from(w) * u64::from(h) > MAX_PIXELS as u64 {
        return Err(Error("texture dimensions limit".into()));
    }
    Ok(w as usize * h as usize)
}
fn image(format: &'static str, width: u32, height: u32, mips: u32, rgba: Vec<u8>) -> Image {
    Image {
        format,
        width,
        height,
        stored_mip_count: mips,
        decoded_mip_count: 1,
        rgba,
        lower_mips: vec![],
    }
}
pub fn decode_tga(data: &[u8]) -> Result<Image> {
    tga(data).map_err(|e| e.error)
}
fn tga(data: &[u8]) -> std::result::Result<Image, DecodeFailure> {
    if data.len() < 18 || data.len() > MAX_BYTES {
        return Err(invalid("TGA size limit/truncation"));
    }
    let w = u16::from_le_bytes([data[12], data[13]]) as u32;
    let h = u16::from_le_bytes([data[14], data[15]]) as u32;
    let count = dimensions(w, h)?;
    let bits = data[16];
    let desc = data[17];
    if !matches!(data[2], 1 | 2 | 3 | 9 | 10 | 11) {
        return Err(invalid("invalid TGA image type"));
    }
    if data[1] != 0
        || !matches!(data[2], 2 | 10)
        || !matches!(bits, 24 | 32)
        || desc & 0xc0 != 0
        || !matches!(desc & 15, 0 | 8)
    {
        return Err(unsupported(
            "unsupported TGA: require truecolor 24/32-bit, no palette/interleave",
        ));
    }
    let bpp = (bits / 8) as usize;
    let start = 18 + data[0] as usize;
    let decoded;
    let pixels = if data[2] == 10 {
        decoded = tga_rle(data.get(start..).unwrap_or_default(), count, bpp)?;
        &decoded
    } else {
        data.get(start..start + count * bpp)
            .ok_or_else(|| invalid("truncated TGA pixels"))?
    };
    let mut rgba = Vec::with_capacity(count * 4);
    for y in 0..h as usize {
        for x in 0..w as usize {
            // Open returns early on the already-open file, preserving the loader's
            // XOR of YORIGIN before Load_Image normalizes to bottom-left.
            let sy = if desc & 0x20 == 0 {
                h as usize - 1 - y
            } else {
                y
            };
            let sx = if desc & 0x10 != 0 {
                w as usize - 1 - x
            } else {
                x
            };
            let p = &pixels[(sy * w as usize + sx) * bpp..];
            rgba.extend([p[2], p[1], p[0], if bpp == 4 { p[3] } else { 255 }]);
        }
    }
    Ok(image("tga_truecolor_dx8", w, h, 1, rgba))
}
/// Targa::DecodeImage packets can cross scanlines; normalize origins afterwards.
fn tga_rle(data: &[u8], count: usize, bpp: usize) -> std::result::Result<Vec<u8>, DecodeFailure> {
    let mut pixels = Vec::with_capacity(count * bpp);
    let mut offset = 0;
    while pixels.len() < count * bpp {
        let packet = *data
            .get(offset)
            .ok_or_else(|| invalid("truncated TGA RLE packet"))?;
        offset += 1;
        let run = usize::from(packet & 127) + 1;
        if pixels.len() / bpp + run > count {
            return Err(invalid("TGA RLE packet exceeds image"));
        }
        let bytes = if packet & 128 != 0 { bpp } else { run * bpp };
        let source = data
            .get(offset..offset + bytes)
            .ok_or_else(|| invalid("truncated TGA RLE pixels"))?;
        offset += bytes;
        if packet & 128 != 0 {
            for _ in 0..run {
                pixels.extend_from_slice(source);
            }
        } else {
            pixels.extend_from_slice(source);
        }
    }
    Ok(pixels)
}
fn word(data: &[u8], offset: usize) -> u32 {
    u32::from_le_bytes(data[offset..offset + 4].try_into().unwrap())
}
fn rgb565(v: u16) -> [u8; 4] {
    [
        ((v >> 11) as u8) * 8,
        (((v >> 5) & 63) as u8) * 4,
        ((v & 31) as u8) * 8,
        255,
    ]
}
fn combine(a: [u8; 4], b: [u8; 4], rel: u32) -> [u8; 4] {
    let mut out = [255; 4];
    for i in 0..3 {
        out[i] = ((u32::from(a[i]) * rel + u32::from(b[i]) * (255 - rel)) >> 8) as u8;
    }
    out
}
pub fn decode_dds(data: &[u8]) -> Result<Image> {
    dds(data).map_err(|e| e.error)
}
fn dds(data: &[u8]) -> std::result::Result<Image, DecodeFailure> {
    if data.len() < 128 || data.len() > MAX_BYTES {
        return Err(invalid("DDS size limit/truncation"));
    }
    if &data[..4] != b"DDS " || word(data, 4) != 124 || word(data, 76) != 32 {
        return Err(invalid("invalid DDS header"));
    }
    if word(data, 80) & 4 == 0
        || !matches!(&data[84..88], b"DXT1" | b"DXT3" | b"DXT5")
        || word(data, 112) != 0
        || word(data, 24) > 1
    {
        return Err(unsupported("unsupported DDS: require 2D DXT1/DXT3/DXT5"));
    }
    let format = data[87];
    let block_size = if format == b'1' { 8 } else { 16 };
    let w = word(data, 16);
    let h = word(data, 12);
    dimensions(w, h)?;
    // Original Get_Pixel's block stride divides width by four. Limit this path
    // to power-of-two textures with at least one complete block, as installed.
    if w < 4 || h < 4 || !w.is_power_of_two() || !h.is_power_of_two() {
        return Err(unsupported("unsupported DDS dimensions"));
    }
    let mips = word(data, 28).max(1);
    if mips > 1 + w.max(h).ilog2() {
        return Err(invalid("invalid DDS mip count"));
    }
    let mut expected = 128usize;
    for level in 0..mips {
        expected += ((w >> level).max(1).div_ceil(4) * (h >> level).max(1).div_ceil(4) * block_size)
            as usize;
    }
    if data.len() != expected {
        return Err(invalid("DDS mip payload size mismatch"));
    }
    let rgba = dds_pixels(&data[128..], w, h, format);
    Ok(image(
        match format {
            b'1' => "dds_dxt1_original_cpu",
            b'3' => "dds_dxt3",
            _ => "dds_dxt5_original_cpu",
        },
        w,
        h,
        mips,
        rgba,
    ))
}
/// The final 2x2 and 1x1 stored levels still occupy one complete BC block.
fn dds_pixels(data: &[u8], w: u32, h: u32, format: u8) -> Vec<u8> {
    let block_size = if format == b'1' { 8 } else { 16 };
    let mut rgba = Vec::with_capacity(w as usize * h as usize * 4);
    for y in 0..h {
        for x in 0..w {
            let offset = ((x / 4 + (y / 4) * w.div_ceil(4)) * block_size) as usize;
            let alpha = if format == b'3' {
                // Normal DX8 compressed-surface path: explicit four-bit alpha,
                // unlike DDSFileClass's unimplemented DXT3 software fallback.
                let i = (x % 4 + 4 * (y % 4)) as usize;
                ((data[offset + i / 2] >> ((i % 2) * 4)) & 15) * 17
            } else if format == b'5' {
                let block = &data[offset..offset + 8];
                let mut bits = 0u64;
                for (i, byte) in block[2..].iter().enumerate() {
                    bits |= u64::from(*byte) << (8 * i);
                }
                let index = ((bits >> (3 * (x % 4 + 4 * (y % 4)))) & 7) as u32;
                let a = u32::from(block[0]);
                let b = u32::from(block[1]);
                (match index {
                    0 => a,
                    1 => b,
                    _ if a > b => ((8 - index) * a + (index - 1) * b + 3) / 7,
                    6 => 0,
                    7 => 255,
                    _ => ((6 - index) * a + (index - 1) * b + 2) / 5,
                }) as u8
            } else {
                255
            };
            let color_offset = offset + if format == b'1' { 0 } else { 8 };
            let block = &data[color_offset..color_offset + 8];
            let a = rgb565(u16::from_le_bytes([block[0], block[1]]));
            let b = rgb565(u16::from_le_bytes([block[2], block[3]]));
            let selector = (block[4 + (y % 4) as usize] >> ((x % 4) * 2)) & 3;
            // Comparing expanded colors is equivalent to the original packed value.
            let four = format != b'1' || a[..3] > b[..3];
            let mut p = match selector {
                0 => a,
                1 => b,
                2 => combine(b, a, if four { 85 } else { 128 }),
                _ if four => combine(a, b, 85),
                _ => [0; 4],
            };
            if format != b'1' {
                p[3] = alpha;
            }
            rgba.extend(p);
        }
    }
    rgba
}
/// Original compressed loader tries the .dds replacement before the named TGA.
pub fn load(vfs: &VirtualFileSystem, name: &str) -> Result<Texture> {
    load_at(vfs, name, "art/textures", false)
}
/// Retain the original loader's usable DDS levels; generate TGA levels.
pub fn load_mipmapped(vfs: &VirtualFileSystem, name: &str) -> Result<Texture> {
    load_at(vfs, name, "art/textures", true)
}
/// English UI sheets override the common art, as in the stock language asset path.
pub fn load_ui(vfs: &VirtualFileSystem, name: &str) -> Result<Texture> {
    let localized = format!("data/english/art/textures/{name}");
    let dds = dds_name(&localized);
    if vfs.source(&localized).is_ok() || dds.as_ref().is_some_and(|p| vfs.source(p).is_ok()) {
        load_at(vfs, name, "data/english/art/textures", false)
    } else {
        load(vfs, name)
    }
}
fn load_at(
    vfs: &VirtualFileSystem,
    name: &str,
    directory: &str,
    mipmapped: bool,
) -> Result<Texture> {
    if name.is_empty()
        || name.len() > 128
        || name.contains(['/', '\\'])
        || matches!(name, "." | "..")
    {
        return Err(Error("unsupported texture asset name".into()));
    }
    let path = normalize_path(&format!("{directory}/{name}"))?;
    let mut load_failures = vec![];
    // DDSFileClass overwrites the last three filename bytes, regardless of the
    // suffix. AssetManager and the uncompressed Targa path do not filter suffixes.
    if let Some(dds_path) = dds_name(&path)
        && let Ok(source) = vfs.source(&dds_path)
    {
        let bytes = read_texture(vfs, &dds_path, &source)?;
        match dds(&bytes) {
            Ok(mut image) => {
                if mipmapped {
                    retain_dds_mips(&mut image, &bytes);
                }
                return Ok(Texture {
                    requested_name: name.into(),
                    path: dds_path,
                    source: Some(source.clone()),
                    bytes: bytes.len(),
                    sha256: Some(hash(&bytes)),
                    load_failures,
                    image,
                });
            }
            Err(error) if error.unsupported => {
                return Err(Error(format!("{dds_path}: {}", error.error)));
            }
            Err(error) => load_failures.push(LoadFailure {
                path: dds_path,
                reason: error.error.0,
            }),
        }
    }
    match vfs.source(&path) {
        Ok(source) => {
            let bytes = read_texture(vfs, &path, &source)?;
            match tga(&bytes) {
                Ok(mut image) => {
                    if mipmapped {
                        image.generate_mips();
                    }
                    return Ok(Texture {
                        requested_name: name.into(),
                        path,
                        source: Some(source.clone()),
                        bytes: bytes.len(),
                        sha256: Some(hash(&bytes)),
                        load_failures,
                        image,
                    });
                }
                Err(error) if error.unsupported => {
                    return Err(Error(format!("{path}: {}", error.error)));
                }
                Err(error) => load_failures.push(LoadFailure {
                    path: path.clone(),
                    reason: error.error.0,
                }),
            }
        }
        Err(error) => load_failures.push(LoadFailure {
            path: path.clone(),
            reason: error.0,
        }),
    }
    // MissingTexture::_Init creates a shared 128x128 ARGB 0x7fff00ff surface
    // and box-filtered mips. Do not copy its unused embedded bitmap or reproduce
    // the final uninitialized row from its pointer-reset bug.
    let mut image = image(
        "missing_texture",
        128,
        128,
        0,
        [255, 0, 255, 127].repeat(128 * 128),
    );
    image.generate_mips();
    Ok(Texture {
        requested_name: name.into(),
        path,
        source: None,
        bytes: 0,
        sha256: None,
        load_failures,
        image,
    })
}
fn read_texture(vfs: &VirtualFileSystem, path: &str, source: &Source) -> Result<Vec<u8>> {
    if source.size > MAX_BYTES as u64 {
        return Err(Error(format!("{path}: texture stored size limit")));
    }
    vfs.read(path)
}
fn dds_name(path: &str) -> Option<String> {
    if path.rsplit('/').next()?.len() < 3 {
        return None;
    }
    let prefix = path.get(..path.len().checked_sub(3)?)?;
    Some(format!("{prefix}dds"))
}

impl Image {
    /// Box filtering in the source's non-sRGB byte color space. Recoloring happens
    /// before this step, like TextureClass(SurfaceClass*, mip_count).
    pub fn generate_mips(&mut self) {
        self.lower_mips.clear();
        let (mut w, mut h) = (self.width, self.height);
        while w > 1 || h > 1 {
            let previous = self.lower_mips.last().unwrap_or(&self.rgba);
            let (nw, nh) = ((w / 2).max(1), (h / 2).max(1));
            let mut next = vec![0; (nw * nh * 4) as usize];
            for y in 0..nh {
                for x in 0..nw {
                    for c in 0..4 {
                        let mut sum = 0u32;
                        for dy in 0..2 {
                            for dx in 0..2 {
                                let sx = (x * 2 + dx).min(w - 1);
                                let sy = (y * 2 + dy).min(h - 1);
                                sum += u32::from(previous[((sy * w + sx) * 4 + c) as usize]);
                            }
                        }
                        next[((y * nw + x) * 4 + c) as usize] = (sum / 4) as u8;
                    }
                }
            }
            self.lower_mips.push(next);
            (w, h) = (nw, nh);
        }
        self.decoded_mip_count = 1 + self.lower_mips.len() as u32;
    }
    /// W3DAssetManager::Recolor_Texture_One_Time, 32-bit surface path.
    pub fn recolored(&self, name: &str, house: [f32; 3]) -> Self {
        let mut out = self.clone();
        let name = name.to_ascii_uppercase();
        if name.starts_with("ZHCA") {
            let target = rgb_to_hsv(house);
            for pixel in out.rgba.as_chunks_mut::<4>().0 {
                if pixel[3] != 255 {
                    let mut hsv =
                        rgb_to_hsv([pixel[0], pixel[1], pixel[2]].map(|v| f32::from(v) / 255.0));
                    hsv[0] = target[0];
                    hsv[1] *= target[1];
                    let rgb = hsv_to_rgb(hsv);
                    for i in 0..3 {
                        pixel[i] = (rgb[i] * 255.0) as u8;
                    }
                }
                pixel[3] = 255;
            }
        } else if name.starts_with("ZHCD") {
            // Generated from W3DAssetManager.cpp houseColorScale; only the palette
            // in the first sixteen pixels changes for the D convention.
            const SCALE: [u16; 16] = [
                255, 239, 223, 211, 195, 174, 167, 151, 135, 123, 107, 91, 79, 63, 47, 35,
            ];
            for (pixel, scale) in out.rgba.as_chunks_mut::<4>().0.iter_mut().zip(SCALE) {
                for i in 0..3 {
                    pixel[i] = (house[i] * f32::from(scale)) as u8;
                }
                pixel[3] = 255;
            }
        } else {
            return out;
        }
        out.generate_mips();
        out
    }
}
fn rgb_to_hsv(rgb: [f32; 3]) -> [f32; 3] {
    let [r, g, b] = rgb;
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let d = max - min;
    let hue = if d == 0.0 {
        0.0
    } else if max == r {
        ((g - b) / d).rem_euclid(6.0)
    } else if max == g {
        (b - r) / d + 2.0
    } else {
        (r - g) / d + 4.0
    };
    [hue, if max == 0.0 { 0.0 } else { d / max }, max]
}
fn hsv_to_rgb([h, s, v]: [f32; 3]) -> [f32; 3] {
    let c = v * s;
    let x = c * (1.0 - ((h % 2.0) - 1.0).abs());
    let m = v - c;
    let rgb = match h as u32 {
        0 => [c, x, 0.0],
        1 => [x, c, 0.0],
        2 => [0.0, c, x],
        3 => [0.0, x, c],
        4 => [x, 0.0, c],
        _ => [c, 0.0, x],
    };
    rgb.map(|v| v + m)
}

/// `decode_dds` has already validated every stored level's bounds.
fn retain_dds_mips(image: &mut Image, data: &[u8]) {
    let format = data[87];
    let block_size = if format == b'1' { 8 } else { 16 };
    // DDSFileClass drops two lowest levels even for a partial stored chain.
    // Begin_Compressed_Load also stops when either dimension reaches four.
    let count = image
        .stored_mip_count
        .saturating_sub(2)
        .max(1)
        .min(image.width.min(image.height).ilog2() - 1);
    let mut offset = 128;
    for level in 0..count {
        let w = (image.width >> level).max(1);
        let h = (image.height >> level).max(1);
        if level > 0 {
            image
                .lower_mips
                .push(dds_pixels(&data[offset..], w, h, format));
        }
        offset += (w.div_ceil(4) * h.div_ceil(4) * block_size) as usize;
    }
    image.decoded_mip_count = count;
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Source-derived ZHCA binary alpha mask: hue/saturation change, brightness
    /// stays, and every alpha becomes opaque before the new mip chain is built.
    #[test]
    fn house_texture_mask_recolors_before_rectangular_mips() {
        let source = image(
            "synthetic",
            4,
            1,
            1,
            vec![128, 0, 0, 0, 128, 0, 0, 254, 128, 0, 0, 255, 64, 64, 64, 0],
        );
        let colored = source.recolored("zhca_test.tga", [0.0, 1.0, 0.0]);
        assert_eq!(
            colored.rgba,
            [
                0, 128, 0, 255, 0, 128, 0, 255, 128, 0, 0, 255, 64, 64, 64, 255
            ]
        );
        assert_eq!(
            source.rgba[3], 0,
            "the source texture remains shared and unchanged"
        );
        assert_eq!(colored.decoded_mip_count, 3);
        assert_eq!(colored.lower_mips[0], [0, 128, 0, 255, 96, 32, 32, 255]);
        assert_eq!(colored.lower_mips[1], [48, 80, 16, 255]);
        let gray = source.recolored("ZHCA_test.tga", [0.5; 3]);
        assert_eq!(&gray.rgba[..4], &[128, 128, 128, 255]);
    }

    /// Source-derived Remap_Palette's palette-only mode changes sixteen pixels,
    /// retaining the rest of a ZHCD texture rather than tinting the entire surface.
    #[test]
    fn house_palette_changes_only_the_first_sixteen_pixels() {
        let source = image("synthetic", 32, 1, 1, [10, 20, 30, 40].repeat(32));
        let colored = source.recolored("ZHCD_test.tga", [1.0, 0.0, 0.0]);
        assert_eq!(&colored.rgba[..8], &[255, 0, 0, 255, 239, 0, 0, 255]);
        assert_eq!(&colored.rgba[60..64], &[35, 0, 0, 255]);
        assert_eq!(&colored.rgba[64..], &source.rgba[64..]);
        assert_eq!(colored.lower_mips.len(), 5);
        assert_eq!(source.recolored("ordinary.tga", [1.0; 3]).rgba, source.rgba);
    }

    /// Source-derived DDSFileClass mip reduction and Begin_Compressed_Load's
    /// minimum-dimension cap, using synthetic levels of different color/opacity.
    #[test]
    fn stored_dds_mips_follow_original_reduction_and_dimension_cap() {
        for (width, height, stored, retained) in [
            (16u32, 16u32, 5u32, 3u32),
            (32, 8, 6, 2),
            (16, 16, 3, 1),
            (4, 4, 1, 1),
        ] {
            for format in *b"135" {
                let mut data = vec![0; 128];
                data[..4].copy_from_slice(b"DDS ");
                for (offset, value) in [
                    (4, 124u32),
                    (12, height),
                    (16, width),
                    (28, stored),
                    (76, 32),
                    (80, 4),
                ] {
                    data[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
                }
                data[84..88].copy_from_slice(&[b'D', b'X', b'T', format]);
                let colors = [0xf800u16, 0x07e0, 0x001f, 0xffff];
                let expected = [[248, 0, 0], [0, 252, 0], [0, 0, 248], [248, 252, 248]];
                for level in 0..stored {
                    let color = colors[level as usize % 4];
                    for _ in 0..(width >> level).max(1).div_ceil(4)
                        * (height >> level).max(1).div_ceil(4)
                    {
                        if format == b'5' {
                            data.extend([64 + level as u8, 0, 0, 0, 0, 0, 0, 0]);
                        } else if format == b'3' {
                            data.extend([0x44 + level as u8 * 0x11; 8]);
                        }
                        data.extend(color.to_le_bytes());
                        data.extend([0; 6]);
                    }
                }
                let mut image = decode_dds(&data).unwrap();
                assert_eq!(image.decoded_mip_count, 1);
                assert!(image.lower_mips.is_empty());
                retain_dds_mips(&mut image, &data);
                assert_eq!(image.stored_mip_count, stored);
                assert_eq!(image.decoded_mip_count, retained);
                assert_eq!(image.lower_mips.len(), retained as usize - 1);
                for (level, pixels) in std::iter::once(&image.rgba)
                    .chain(&image.lower_mips)
                    .enumerate()
                {
                    assert_eq!(
                        pixels.len(),
                        (width as usize >> level) * (height as usize >> level) * 4
                    );
                    let [r, g, b] = expected[level];
                    let alpha = match format {
                        b'5' => 64 + level as u8,
                        b'3' => (4 + level as u8) * 17,
                        _ => 255,
                    };
                    assert!(
                        pixels
                            .as_chunks::<4>()
                            .0
                            .iter()
                            .all(|p| *p == [r, g, b, alpha])
                    );
                }
            }
        }
    }

    /// Synthetic explicit-alpha block exercises every nibble and the four-color
    /// mode even when the first endpoint is less than the second.
    #[test]
    fn dxt3_explicit_alpha_and_four_color_mode() {
        let mut data = vec![0; 128];
        data[..4].copy_from_slice(b"DDS ");
        for (offset, value) in [(4, 124u32), (12, 4), (16, 4), (76, 32), (80, 4)] {
            data[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
        }
        data[84..88].copy_from_slice(b"DXT3");
        data.extend([0x10, 0x32, 0x54, 0x76, 0x98, 0xba, 0xdc, 0xfe]);
        data.extend([0, 0, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff]);
        let decoded = decode_dds(&data).unwrap();
        for (i, pixel) in decoded.rgba.as_chunks::<4>().0.iter().enumerate() {
            assert_eq!(*pixel, [164, 167, 164, i as u8 * 17]);
        }
        for len in 0..data.len() {
            assert!(decode_dds(&data[..len]).is_err());
        }
        for (offset, value) in [(28, 4u32), (112, 512)] {
            let mut bad = data.clone();
            bad[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
            assert!(decode_dds(&bad).is_err());
        }
    }

    /// Source-derived Targa::DecodeImage accepts raw and repeated packets across
    /// row boundaries before applying either origin flag.
    #[test]
    fn tga_rle_packets_cross_rows_and_preserve_origins() {
        for bpp in [3, 4] {
            let a = [3, 2, 1, 4];
            let b = [7, 6, 5, 8];
            let c = [11, 10, 9, 12];
            for origin in [0, 0x10, 0x20, 0x30] {
                let mut header = vec![0; 18];
                header[2] = 10;
                header[12] = 3;
                header[14] = 2;
                header[16] = bpp as u8 * 8;
                header[17] = origin | if bpp == 4 { 8 } else { 0 };
                let mut data = header.clone();
                data.push(0x83);
                data.extend_from_slice(&a[..bpp]);
                data.push(1);
                data.extend_from_slice(&b[..bpp]);
                data.extend_from_slice(&c[..bpp]);
                let decoded = decode_tga(&data).unwrap();
                let mut raw = header.clone();
                raw[2] = 2;
                for p in [a, a, a, a, b, c] {
                    raw.extend_from_slice(&p[..bpp]);
                }
                assert_eq!(decoded.rgba, decode_tga(&raw).unwrap().rgba);
                for len in 0..data.len() {
                    assert!(decode_tga(&data[..len]).is_err());
                }
                data[18] = 0x86;
                assert!(decode_tga(&data).is_err(), "oversized packet");
            }
        }
    }
}
