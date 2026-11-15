//! Stock MappedImage rectangles packed once for the HUD. No simulation state.
use rsage_assets::{data::Value, texture, vfs::VirtualFileSystem};
use rsage_scenario::templates::ControlBar;
use std::collections::{BTreeMap, BTreeSet};
pub const SIZE: u32 = 2048;
/// Mapped images the stock control bar draws besides button and portrait art
/// (`W3DPowerDraw`, `W3DCommandBarGenExpDraw`, overlay states, veterancy overlays,
/// `W3DRadar::drawHeroIcon`).
const FIXED: [&str; 14] = [
    "Cameo_hilited",
    "Cameo_push",
    "PowerPointY",
    "PowerPointR",
    "PowerPointG",
    "PowerBarSlider",
    "GenExpBar1",
    "GenExpBarTop1",
    "GenExpBarBottom1",
    "SSChevron1L",
    "SSChevron2L",
    "SSChevron3L",
    "BlackSquare",
    "HeroReticle",
];
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Region {
    pub uv: [f32; 4],
    /// `Image::getImageWidth`/`getImageHeight` in pixels, after rotation.
    pub size: [f32; 2],
}
pub struct Art {
    pub rgba: Vec<u8>,
    pub regions: BTreeMap<String, Region>,
}
impl Default for Art {
    fn default() -> Self {
        let mut rgba = vec![0; (SIZE * SIZE * 4) as usize];
        rgba[..4].fill(255);
        Self {
            rgba,
            regions: BTreeMap::new(),
        }
    }
}
impl Art {
    /// `radar` is the `CELLS`-square radar terrain image, packed as `radar::IMAGE`.
    pub fn load(
        vfs: &VirtualFileSystem,
        bar: &ControlBar,
        radar: Option<&[u8]>,
    ) -> Result<Self, String> {
        let mut art = Self::default();
        let mut names: BTreeSet<&str> = bar.button_images.values().map(String::as_str).collect();
        names.extend(FIXED);
        for map in [&bar.portraits, &bar.template_images, &bar.upgrade_images] {
            names.extend(map.values().map(String::as_str));
        }
        names.extend(bar.windows.iter().filter_map(|w| w.image.as_deref()));
        // Every scheme image: its parsed MappedImage fields and ImagePart names.
        for fields in bar.schemes.values() {
            for e in fields {
                match &e.value {
                    Value::Str(name) => {
                        names.insert(name);
                    }
                    Value::Block { fields, .. } => names.extend(
                        fields
                            .iter()
                            .filter(|f| f.token == "ImageName")
                            .filter_map(|f| f.value.str()),
                    ),
                    _ => {}
                }
            }
        }
        let mut textures = BTreeMap::new();
        // (name, page, texture rectangle, rotated, upright width and height).
        let mut placed = vec![];
        let radar_page = crate::radar::IMAGE.to_string();
        if let Some(rgba) = radar {
            let cells = crate::radar::CELLS as u32;
            textures.insert(
                radar_page.clone(),
                texture::Image {
                    format: "radar",
                    width: cells,
                    height: cells,
                    stored_mip_count: 1,
                    decoded_mip_count: 1,
                    rgba: rgba.to_vec(),
                    lower_mips: vec![],
                },
            );
            placed.push((
                crate::radar::IMAGE,
                &radar_page,
                [0, 0, cells],
                false,
                cells,
                cells,
            ));
        }
        for name in names {
            // ImageCollection::findImageByName uses a lower-case name key.
            // Stock Command_UpgradeAmericaChemicalSuits references SAChemsuit,
            // while its MappedImage is named SAchemsuit.
            let Some(fields) = bar.images.get(name).or_else(|| {
                bar.images
                    .iter()
                    .find(|(key, _)| key.eq_ignore_ascii_case(name))
                    .map(|(_, fields)| fields)
            }) else {
                continue;
            };
            let value = |key| {
                fields
                    .iter()
                    .rev()
                    .find(|f| f.token == key)
                    .map(|f| &f.value)
            };
            let Some(Value::Str(file)) = value("Texture") else {
                continue;
            };
            let Some(Value::Tokens(coords)) = value("Coords") else {
                continue;
            };
            let coords: Vec<u32> = coords
                .iter()
                .filter_map(|c| c.split_once(':')?.1.parse().ok())
                .collect();
            let &[left, top, right, bottom] = coords.as_slice() else {
                return Err(format!("{name}: invalid MappedImage coordinates"));
            };
            if right <= left || bottom <= top {
                continue;
            }
            if !textures.contains_key(file) {
                match texture::load_ui(vfs, file) {
                    Ok(t) => {
                        textures.insert(file.clone(), t.image);
                    }
                    Err(e) => {
                        eprintln!("HUD image {name}: {e}");
                        continue;
                    }
                }
            }
            let image = &textures[file];
            if right > image.width || bottom > image.height {
                return Err(format!("{name}: MappedImage outside {file}"));
            }
            // Image::parseImageCoords: width/height are right-left/bottom-top, swapped
            // for ROTATED_90_CLOCKWISE pages, which the copy below turns upright.
            let rotated = matches!(value("Status"), Some(Value::Tokens(t) | Value::Flags(t)) if t.iter().any(|s| s == "ROTATED_90_CLOCKWISE"));
            let (tw, th) = (right - left, bottom - top);
            let (w, h) = if rotated { (th, tw) } else { (tw, th) };
            if w + 4 > SIZE || h + 4 > SIZE {
                return Err(format!("{name}: HUD image exceeds atlas dimensions"));
            }
            placed.push((name, file, [left, top, right], rotated, w, h));
        }
        // Shelf packing, tallest first.
        placed.sort_by_key(|&(name, .., h)| (std::cmp::Reverse(h), name));
        let (mut x, mut y, mut row_height) = (2, 2, 0);
        for (name, file, [left, top, right], rotated, w, h) in placed {
            let image = &textures[file];
            if x + w + 1 > SIZE {
                x = 2;
                y += row_height + 2;
                row_height = 0;
            }
            if y + h + 1 > SIZE {
                return Err("HUD image atlas capacity exceeded".into());
            }
            for row in 0..h {
                let dst = (((y + row) * SIZE + x) * 4) as usize;
                if rotated {
                    // W3DDisplay::drawImage: the upright pixel (col, row) is page texel
                    // (right - 1 - row, top + col).
                    for col in 0..w {
                        let src = (((top + col) * image.width + right - 1 - row) * 4) as usize;
                        let at = dst + col as usize * 4;
                        art.rgba[at..at + 4].copy_from_slice(&image.rgba[src..src + 4]);
                    }
                } else {
                    let src = (((top + row) * image.width + left) * 4) as usize;
                    art.rgba[dst..dst + w as usize * 4]
                        .copy_from_slice(&image.rgba[src..src + w as usize * 4]);
                }
            }
            art.regions.insert(
                name.into(),
                Region {
                    uv: [
                        x as f32 / SIZE as f32,
                        y as f32 / SIZE as f32,
                        (x + w) as f32 / SIZE as f32,
                        (y + h) as f32 / SIZE as f32,
                    ],
                    size: [w as f32, h as f32],
                },
            );
            x += w + 2;
            row_height = row_height.max(h);
        }
        Ok(art)
    }
}
