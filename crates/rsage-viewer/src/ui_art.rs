//! Stock MappedImage rectangles packed once for the HUD. No simulation state.
use rsage_assets::{data::Value, texture, vfs::VirtualFileSystem};
use rsage_scenario::templates::ControlBar;
use std::collections::{BTreeMap, BTreeSet};
/// The atlas width and its MappedImage rows (the shell's three full-screen
/// backdrops and faction logos need more than a square); `text` glyphs take the
/// rows below.
pub const SIZE: u32 = 2048;
pub const IMAGES: u32 = 7680;
pub const HEIGHT: u32 = IMAGES + crate::text::ROWS;
/// Mapped images the stock control bar draws besides button and portrait art
/// (`W3DPowerDraw`, `W3DCommandBarGenExpDraw`, overlay states, veterancy overlays,
/// `W3DRadar::drawHeroIcon`, `Drawable::drawAmmo`, `W3DCommandBarHelpPopupDraw`).
const FIXED: [&str; 24] = [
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
    "SCPAmmoFull",
    "SCPAmmoEmpty",
    "SCPPipFull",
    "SCPPipEmpty",
    "SCVeter1",
    "SCVeter2",
    "SCVeter3",
    "Helpbox-top",
    "Helpbox-middle",
    "Helpbox-bottom",
];
/// `Drawable::initStaticImages`' icon animations (`TheDrawableIconNames`) the viewer
/// draws: the healing icons, the disabled lightning and the charge icons.
pub const ICON_ANIMS: [&str; 6] = [
    "DefaultHeal",
    "StructureHeal",
    "VehicleHeal",
    "Disabled",
    "BombTimed",
    "BombRemote",
];
/// One stock `Animation` (Anim2DTemplate): its frame images, `AnimationMode`
/// (Anim2DModeNames index), `AnimationDelay` in logic frames and
/// `RandomizeStartFrame`.
pub struct Anim<'a> {
    pub images: Vec<&'a str>,
    pub mode: i32,
    pub delay: u32,
    pub randomize: bool,
}
impl<'a> Anim<'a> {
    pub fn of(bar: &'a ControlBar, name: &str) -> Option<Self> {
        let fields = bar.anims.get(name)?;
        let mut anim = Anim {
            images: vec![],
            mode: 0,
            delay: 0,
            randomize: false,
        };
        for e in fields {
            match (e.token.as_str(), &e.value) {
                ("Image", Value::Tokens(t)) => anim.images.extend(t.first().map(String::as_str)),
                ("AnimationMode", Value::Index(i)) => anim.mode = *i,
                ("AnimationDelay", Value::UInt(f)) => anim.delay = *f,
                ("RandomizeStartFrame", Value::Bool(b)) => anim.randomize = *b,
                _ => {}
            }
        }
        (!anim.images.is_empty()).then_some(anim)
    }
    /// `Anim2D::tryNextFrame` stepping once every `delay` logic frames for `steps`
    /// steps from `start`: ONCE stops at the end, LOOP wraps and PING_PONG reverses
    /// at either end (the BACKWARDS modes run the same sequence reversed).
    pub fn frame(&self, start: usize, steps: u32) -> usize {
        let n = self.images.len();
        let last = n - 1;
        let backwards = matches!(self.mode, 2 | 4 | 6);
        let pos = if backwards {
            last - start.min(last)
        } else {
            start.min(last)
        };
        let steps = steps as usize;
        let i = match self.mode {
            1 | 2 => (pos + steps).min(last),
            5 | 6 if n > 1 => {
                let p = (pos + steps) % (2 * last);
                if p <= last { p } else { 2 * last - p }
            }
            _ => (pos + steps) % n,
        };
        if backwards { last - i } else { i }
    }
}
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
        let mut rgba = vec![0; (SIZE * HEIGHT * 4) as usize];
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
        let cells = crate::radar::CELLS as u32;
        let raw: Vec<(&str, u32, u32, &[u8])> = radar
            .map(|r| (crate::radar::IMAGE, cells, cells, r))
            .into_iter()
            .collect();
        Self::load_with(vfs, bar, &[], &raw)
    }
    /// `load` with the images code finds by name (`findImageByName`) and raw RGBA
    /// pictures packed under their own names (the radar terrain, a map preview).
    pub fn load_with(
        vfs: &VirtualFileSystem,
        bar: &ControlBar,
        extra: &[&str],
        raw: &[(&str, u32, u32, &[u8])],
    ) -> Result<Self, String> {
        let mut art = Self::default();
        let mut names: BTreeSet<&str> = bar.button_images.values().map(String::as_str).collect();
        names.extend(FIXED);
        names.extend(extra.iter().copied());
        for icon in ICON_ANIMS {
            names.extend(Anim::of(bar, icon).map_or(vec![], |a| a.images));
        }
        for (anim, ..) in bar.crate_animations.values() {
            names.extend(Anim::of(bar, anim).map_or(vec![], |a| a.images));
        }
        for map in [&bar.portraits, &bar.template_images, &bar.upgrade_images] {
            names.extend(map.values().map(String::as_str));
        }
        names.extend(bar.windows.iter().flat_map(|w| w.images()));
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
        let pages: Vec<String> = raw.iter().map(|(name, ..)| name.to_string()).collect();
        for (&(name, width, height, rgba), page) in raw.iter().zip(&pages) {
            textures.insert(
                page.clone(),
                texture::Image {
                    format: "raw",
                    width,
                    height,
                    stored_mip_count: 1,
                    decoded_mip_count: 1,
                    rgba: rgba.to_vec(),
                    lower_mips: vec![],
                },
            );
            placed.push((name, page, [0, 0, width], false, width, height));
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
            // INI::getNextSubToken separates on ':' too: stock GameinfoBOSS writes
            // `Right: 85`.
            let coords: Vec<u32> = coords
                .iter()
                .flat_map(|c| c.split(':'))
                .filter_map(|c| c.trim().parse().ok())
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
            // Image::parseImageCoords never checks the page size, and the clamped
            // texture repeats its edge past it (stock WarSchoolWindow overhangs
            // WarSchoolBar.tga): keep the part on the page.
            let (right, bottom) = (right.min(image.width), bottom.min(image.height));
            if right <= left || bottom <= top {
                continue;
            }
            // Image::parseImageCoords: width/height are right-left/bottom-top, swapped
            // for ROTATED_90_CLOCKWISE pages, which the copy below turns upright.
            let rotated = matches!(value("Status"), Some(Value::Tokens(t) | Value::Flags(t)) if t.iter().any(|s| s == "ROTATED_90_CLOCKWISE"));
            let (tw, th) = (right - left, bottom - top);
            let (w, h) = if rotated { (th, tw) } else { (tw, th) };
            if w + 4 > SIZE || h + 4 > IMAGES {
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
            if y + h + 1 > IMAGES {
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
            extrude(&mut art.rgba, [x, y, w, h]);
            art.regions.insert(
                name.into(),
                Region {
                    uv: [
                        x as f32 / SIZE as f32,
                        y as f32 / HEIGHT as f32,
                        (x + w) as f32 / SIZE as f32,
                        (y + h) as f32 / HEIGHT as f32,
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

impl Art {
    /// Replaces a raw picture packed by `load_with` (same size), for re-upload.
    pub fn write(&mut self, name: &str, rgba: &[u8]) {
        let Some(region) = self.regions.get(name) else {
            return;
        };
        let [w, h] = region.size.map(|v| v as u32);
        let x = (region.uv[0] * SIZE as f32).round() as u32;
        let y = (region.uv[1] * HEIGHT as f32).round() as u32;
        if rgba.len() < (w * h * 4) as usize {
            return;
        }
        for row in 0..h {
            let dst = (((y + row) * SIZE + x) * 4) as usize;
            let src = (row * w * 4) as usize;
            self.rgba[dst..dst + (w * 4) as usize]
                .copy_from_slice(&rgba[src..src + (w * 4) as usize]);
        }
        extrude(&mut self.rgba, [x, y, w, h]);
    }
}

/// Copies an image's edge texels one texel out into the packing gap, so linear
/// filtering of a scaled piece clamps to its own edge (as the original's 1:1 pixel
/// draws do) instead of fading into the transparent gap and leaving seams.
fn extrude(rgba: &mut [u8], [x, y, w, h]: [u32; 4]) {
    let at = |col: u32, row: u32| ((row * SIZE + col) * 4) as usize;
    for row in y..y + h {
        rgba.copy_within(at(x, row)..at(x, row) + 4, at(x - 1, row));
        rgba.copy_within(at(x + w - 1, row)..at(x + w - 1, row) + 4, at(x + w, row));
    }
    let span = (w as usize + 2) * 4;
    rgba.copy_within(at(x - 1, y)..at(x - 1, y) + span, at(x - 1, y - 1));
    rgba.copy_within(
        at(x - 1, y + h - 1)..at(x - 1, y + h - 1) + span,
        at(x - 1, y + h),
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Each packed image's border texels repeat one texel outward on all sides.
    #[test]
    fn packed_images_extrude_their_edges() {
        let mut rgba = vec![0; (SIZE * 8 * 4) as usize];
        let at = |col: u32, row: u32| ((row * SIZE + col) * 4) as usize;
        for (i, (col, row)) in [(2, 2), (3, 2), (2, 3), (3, 3)].into_iter().enumerate() {
            rgba[at(col, row)..at(col, row) + 4].fill(i as u8 + 1);
        }
        extrude(&mut rgba, [2, 2, 2, 2]);
        let texel = |col, row| rgba[at(col, row)];
        assert_eq!(
            [texel(1, 2), texel(4, 2), texel(1, 3), texel(4, 3)],
            [1, 2, 3, 4]
        );
        assert_eq!(
            [texel(2, 1), texel(3, 4), texel(1, 1), texel(4, 4)],
            [1, 4, 1, 4]
        );
        assert_eq!(texel(5, 2), 0);
    }

    /// Source-derived `Anim2D::tryNextFrame`: LOOP wraps, PING_PONG turns back at
    /// either end without repeating the end frame, ONCE holds the last frame.
    #[test]
    fn anim2d_frames_loop_ping_pong_and_hold() {
        let anim = |mode| Anim {
            images: vec!["a", "b", "c", "d"],
            mode,
            delay: 2,
            randomize: false,
        };
        let run = |a: &Anim, start| (0..8).map(|s| a.frame(start, s)).collect::<Vec<_>>();
        assert_eq!(run(&anim(3), 0), [0, 1, 2, 3, 0, 1, 2, 3]);
        assert_eq!(run(&anim(5), 0), [0, 1, 2, 3, 2, 1, 0, 1]);
        assert_eq!(run(&anim(5), 2), [2, 3, 2, 1, 0, 1, 2, 3]);
        assert_eq!(run(&anim(1), 1), [1, 2, 3, 3, 3, 3, 3, 3]);
        assert_eq!(run(&anim(4), 1), [1, 0, 3, 2, 1, 0, 3, 2]);
    }

    /// Local integration: the stock StructureHeal and VehicleHeal icons ping-pong the
    /// ten wrench frames every two logic frames (60 ms) from a random start, and the
    /// 5 x 10 ammo pips, every wrench frame and the charge clocks are packed for the HUD.
    #[test]
    fn stock_heal_icon_and_ammo_pip_art() {
        let Some(profile) = rsage_assets::profile::local() else {
            return;
        };
        let mut session = rsage_scenario::Session::default();
        let vfs = session.mount(&profile).unwrap();
        let scenario = serde_json::json!({
            "schema_version": 2, "rules": rsage_sim::RULES,
            "content_fingerprint": vfs.fingerprint, "seed": 1, "tick_limit": 10,
            "terrain": {"map": "maps/tournament desert/tournament desert.map", "active_boundary": 0},
            "objects": [{"id": 1, "player": 1, "unit": "AmericaVehicleDozer",
                "position": [600.0, 600.0, 40.0], "module_tags": null,
                "aim_inputs": {"relative_angle": 0.0, "aim_delta": 0.0, "preventing_aim": false}}],
            "messages": [],
            "construction": {"players": [{"player": 1, "money": 0}], "shroud_disabled": true},
        });
        let prepared = rsage_scenario::load_value(vfs, scenario).unwrap();
        let bar = &prepared.control_bar;
        for name in ["StructureHeal", "VehicleHeal"] {
            let anim = Anim::of(bar, name).unwrap();
            assert_eq!(anim.images.len(), 10, "{name}");
            assert_eq!(anim.images[0], "SCPWrench000");
            assert_eq!((anim.mode, anim.delay, anim.randomize), (5, 2, true));
        }
        assert_eq!(Anim::of(bar, "DefaultHeal").unwrap().images.len(), 16);
        // drawBombed: a 20-second ONCE countdown and the looping remote light, a
        // frame a second.
        let timed = Anim::of(bar, "BombTimed").unwrap();
        assert_eq!((timed.images.len(), timed.mode, timed.delay), (21, 1, 30));
        assert_eq!(
            [timed.images[0], timed.images[20]],
            ["SCPClock043", "SCPClock063"]
        );
        let remote = Anim::of(bar, "BombRemote").unwrap();
        assert_eq!((remote.images.len(), remote.mode, remote.delay), (2, 3, 30));
        assert_eq!(bar.ammo_pip_offsets, ([0.0, 0.0, 10.0], [-1.0, 0.0]));
        assert_eq!(bar.container_pip_offsets, ([0.0, 0.0, 10.0], [1.0, 0.0]));
        let art = Art::load(vfs, bar, None).unwrap();
        assert_eq!(art.regions["SCPAmmoFull"].size, [5.0, 10.0]);
        assert_eq!(art.regions["SCPAmmoEmpty"].size, [5.0, 10.0]);
        for name in [
            "SCPPipFull",
            "SCPPipEmpty",
            "SCVeter1",
            "SCVeter2",
            "SCVeter3",
            "Helpbox-top",
            "Helpbox-middle",
            "Helpbox-bottom",
        ] {
            assert!(art.regions.contains_key(name), "{name}");
        }
        assert!(art.regions.contains_key("SCPWrench009"));
        assert!(art.regions.contains_key("SCPClock063"));
        assert!(art.regions.contains_key("SCPClock001"));
    }
}
