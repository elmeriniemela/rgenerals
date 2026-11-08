//! Stock MappedImage rectangles packed once for the HUD. No simulation state.
use rsage_assets::{data::Value, texture, vfs::VirtualFileSystem};
use rsage_scenario::templates::ControlBar;
use std::collections::{BTreeMap, BTreeSet};
pub const SIZE: u32 = 2048;
pub struct Art {
    pub rgba: Vec<u8>,
    pub regions: BTreeMap<String, [f32; 4]>,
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
    pub fn load(vfs: &VirtualFileSystem, bar: &ControlBar) -> Result<Self, String> {
        let mut art = Self::default();
        let mut names: BTreeSet<&str> = bar.button_images.values().map(String::as_str).collect();
        names.extend([
            "InGameUIAmericaBase",
            "InGameUIChinaBase",
            "InGameUIGLABase",
        ]);
        let mut textures = BTreeMap::new();
        let (mut x, mut y, mut row_height) = (2, 2, 0);
        for name in names {
            let Some(fields) = bar.images.get(name) else {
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
            let [left, top, right, bottom] = coords.as_slice() else {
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
            if *right > image.width || *bottom > image.height {
                return Err(format!("{name}: MappedImage outside {file}"));
            }
            // Image::parseImageCoords: width/height are right-left/bottom-top.
            let (w, h) = (right - left, bottom - top);
            if w + 4 > SIZE || h + 4 > SIZE {
                return Err(format!("{name}: HUD image exceeds atlas dimensions"));
            }
            if x + w + 1 > SIZE {
                x = 2;
                y += row_height + 2;
                row_height = 0;
            }
            if y + h + 1 > SIZE {
                return Err("HUD image atlas capacity exceeded".into());
            }
            let rotated = matches!(value("Status"), Some(Value::Tokens(t) | Value::Flags(t)) if t.iter().any(|s| s == "ROTATED_90_CLOCKWISE"));
            if rotated {
                return Err(format!("{name}: rotated HUD image is unsupported"));
            }
            for row in 0..h {
                let src = (((top + row) * image.width + left) * 4) as usize;
                let dst = (((y + row) * SIZE + x) * 4) as usize;
                art.rgba[dst..dst + w as usize * 4]
                    .copy_from_slice(&image.rgba[src..src + w as usize * 4]);
            }
            art.regions.insert(
                name.into(),
                [
                    x as f32 / SIZE as f32,
                    y as f32 / SIZE as f32,
                    (x + w) as f32 / SIZE as f32,
                    (y + h) as f32 / SIZE as f32,
                ],
            );
            x += w + 2;
            row_height = row_height.max(h);
        }
        Ok(art)
    }
}
