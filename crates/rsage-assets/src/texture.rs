//! Bounded stock texture subset. DDS pixels follow the original CPU fallback,
//! not hardware BC sampling. TGA rows follow TextureLoadTaskClass's DX8 flip.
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
    pub source: Source,
    pub bytes: usize,
    pub sha256: String,
    pub image: Image,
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
    if data.len() < 18 || data.len() > MAX_BYTES {
        return Err(Error("TGA size limit/truncation".into()));
    }
    let w = u16::from_le_bytes([data[12], data[13]]) as u32;
    let h = u16::from_le_bytes([data[14], data[15]]) as u32;
    let count = dimensions(w, h)?;
    let bits = data[16];
    let desc = data[17];
    if data[1] != 0
        || data[2] != 2
        || !matches!(bits, 24 | 32)
        || desc & 0xc0 != 0
        || !matches!(desc & 15, 0 | 8)
    {
        return Err(Error(
            "unsupported TGA: require uncompressed truecolor 24/32-bit, no palette/interleave"
                .into(),
        ));
    }
    let bpp = (bits / 8) as usize;
    let start = 18 + data[0] as usize;
    let pixels = data
        .get(start..start + count * bpp)
        .ok_or_else(|| Error("truncated TGA pixels".into()))?;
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
    if data.len() < 128 || data.len() > MAX_BYTES {
        return Err(Error("DDS size limit/truncation".into()));
    }
    if &data[..4] != b"DDS "
        || word(data, 4) != 124
        || word(data, 76) != 32
        || word(data, 80) != 4
        || !matches!(&data[84..88], b"DXT1" | b"DXT5")
        || word(data, 112) != 0
        || word(data, 24) > 1
    {
        return Err(Error("unsupported DDS: require 2D DXT1/DXT5".into()));
    }
    let dxt5 = &data[84..88] == b"DXT5";
    let block_size = if dxt5 { 16 } else { 8 };
    let w = word(data, 16);
    let h = word(data, 12);
    dimensions(w, h)?;
    // Original Get_Pixel's block stride divides width by four. Limit this path
    // to power-of-two textures with at least one complete block, as installed.
    if w < 4 || h < 4 || !w.is_power_of_two() || !h.is_power_of_two() {
        return Err(Error("unsupported DDS dimensions".into()));
    }
    let mips = word(data, 28).max(1);
    if mips > 1 + w.max(h).ilog2() {
        return Err(Error("invalid DDS mip count".into()));
    }
    let mut expected = 128usize;
    for level in 0..mips {
        expected += ((w >> level).max(1).div_ceil(4) * (h >> level).max(1).div_ceil(4) * block_size)
            as usize;
    }
    if data.len() != expected {
        return Err(Error("DDS mip payload size mismatch".into()));
    }
    let rgba = dds_pixels(&data[128..], w, h, dxt5);
    Ok(image(
        if dxt5 {
            "dds_dxt5_original_cpu"
        } else {
            "dds_dxt1_original_cpu"
        },
        w,
        h,
        mips,
        rgba,
    ))
}
/// The final 2x2 and 1x1 stored levels still occupy one complete BC block.
fn dds_pixels(data: &[u8], w: u32, h: u32, dxt5: bool) -> Vec<u8> {
    let block_size = if dxt5 { 16 } else { 8 };
    let mut rgba = Vec::with_capacity(w as usize * h as usize * 4);
    for y in 0..h {
        for x in 0..w {
            let offset = ((x / 4 + (y / 4) * w.div_ceil(4)) * block_size) as usize;
            let alpha = if dxt5 {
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
            let color_offset = offset + if dxt5 { 8 } else { 0 };
            let block = &data[color_offset..color_offset + 8];
            let a = rgb565(u16::from_le_bytes([block[0], block[1]]));
            let b = rgb565(u16::from_le_bytes([block[2], block[3]]));
            let selector = (block[4 + (y % 4) as usize] >> ((x % 4) * 2)) & 3;
            // Comparing expanded colors is equivalent to the original packed value.
            let four = dxt5 || a[..3] > b[..3];
            let mut p = match selector {
                0 => a,
                1 => b,
                2 => combine(b, a, if four { 85 } else { 128 }),
                _ if four => combine(a, b, 85),
                _ => [0; 4],
            };
            if dxt5 {
                p[3] = alpha;
            }
            rgba.extend(p);
        }
    }
    rgba
}
/// Original compressed loader tries the .dds replacement before the named TGA.
/// Present but unsupported/corrupt DDS rejects rather than hiding an unsupported branch.
pub fn load(vfs: &VirtualFileSystem, name: &str) -> Result<Texture> {
    load_at(vfs, name, "art/textures", false)
}
/// Retain installed DDS levels; generate missing TGA levels for model sampling.
pub fn load_mipmapped(vfs: &VirtualFileSystem, name: &str) -> Result<Texture> {
    load_at(vfs, name, "art/textures", true)
}
/// English UI sheets override the common art, as in the stock language asset path.
pub fn load_ui(vfs: &VirtualFileSystem, name: &str) -> Result<Texture> {
    let localized = format!("data/english/art/textures/{name}");
    let dds = localized
        .rsplit_once('.')
        .map(|(stem, _)| format!("{stem}.dds"));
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
    if name.len() > 128 || name.contains(['/', '\\']) {
        return Err(Error("unsupported texture asset name".into()));
    }
    let path = normalize_path(&format!("{directory}/{name}"))?;
    if !path.ends_with(".tga") && !path.ends_with(".dds") {
        return Err(Error("unsupported texture extension".into()));
    }
    let dds = format!("{}.dds", &path[..path.len() - 4]);
    let path = if vfs.source(&dds).is_ok() { dds } else { path };
    let source = vfs.source(&path)?.clone();
    if source.size > MAX_BYTES as u64 {
        return Err(Error("texture stored size limit".into()));
    }
    let bytes = vfs.read(&path)?;
    let mut image = if path.ends_with(".dds") {
        let mut image = decode_dds(&bytes)?;
        if mipmapped {
            retain_dds_mips(&mut image, &bytes);
        }
        image
    } else {
        decode_tga(&bytes)?
    };
    if mipmapped && image.lower_mips.is_empty() {
        image.generate_mips();
    }
    Ok(Texture {
        requested_name: name.into(),
        path,
        source,
        bytes: bytes.len(),
        sha256: hash(&bytes),
        image,
    })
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
    let dxt5 = &data[84..88] == b"DXT5";
    let block_size = if dxt5 { 16 } else { 8 };
    let mut offset = 128;
    for level in 0..image.stored_mip_count {
        let w = (image.width >> level).max(1);
        let h = (image.height >> level).max(1);
        if level > 0 {
            image
                .lower_mips
                .push(dds_pixels(&data[offset..], w, h, dxt5));
        }
        offset += (w.div_ceil(4) * h.div_ceil(4) * block_size) as usize;
    }
    image.decoded_mip_count = image.stored_mip_count;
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

    /// Synthetic DDS levels with different colors and opacity ensure the loader
    /// retains stored content, including sub-block levels, rather than averaging.
    #[test]
    fn stored_dds_mips_keep_colors_alpha_and_sub_block_sizes() {
        for dxt5 in [false, true] {
            let mut data = vec![0; 128];
            data[..4].copy_from_slice(b"DDS ");
            for (offset, value) in [(4, 124u32), (12, 8), (16, 8), (28, 4), (76, 32), (80, 4)] {
                data[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
            }
            data[84..88].copy_from_slice(if dxt5 { b"DXT5" } else { b"DXT1" });
            let colors = [0xf800u16, 0x07e0, 0x001f, 0xffff];
            let expected = [[248, 0, 0], [0, 252, 0], [0, 0, 248], [248, 252, 248]];
            for (level, color) in colors.into_iter().enumerate() {
                let side = (8u32 >> level).max(1);
                for _ in 0..side.div_ceil(4).pow(2) {
                    if dxt5 {
                        data.extend([64 + level as u8, 0, 0, 0, 0, 0, 0, 0]);
                    }
                    data.extend(color.to_le_bytes());
                    data.extend([0; 6]);
                }
            }
            let mut image = decode_dds(&data).unwrap();
            assert_eq!(image.decoded_mip_count, 1);
            assert!(image.lower_mips.is_empty());
            retain_dds_mips(&mut image, &data);
            assert_eq!(image.decoded_mip_count, 4);
            assert_eq!(image.lower_mips.len(), 3);
            for (level, pixels) in std::iter::once(&image.rgba)
                .chain(&image.lower_mips)
                .enumerate()
            {
                let side = (8usize >> level).max(1);
                assert_eq!(pixels.len(), side * side * 4);
                let [r, g, b] = expected[level];
                let alpha = if dxt5 { 64 + level as u8 } else { 255 };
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
