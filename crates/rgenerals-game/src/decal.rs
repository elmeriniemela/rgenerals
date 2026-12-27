//! Decal shadows: `W3DProjectedShadowManager::addShadow`/`createDecalShadow` and
//! `queueDecal`, for templates with `Shadow = SHADOW_DECAL` and DoShadow trees.
use rgenerals_assets::data::{Catalog, Value};
use rgenerals_assets::map::{HEIGHT_SCALE, HeightMap, XY_SCALE};

/// One decal shadow's texture and `m_decalSize*` / `m_decalOffset*`.
#[derive(Debug, Clone, PartialEq)]
pub struct Decal {
    /// Lowercase texture name with `.tga` appended (`shadow.tga` when unnamed).
    pub texture: String,
    pub size: [f32; 2],
    pub offset: [f32; 2],
}
impl Decal {
    /// `addShadow`/`createDecalShadow` sizing: a zero ShadowSize uses `fallback` (the
    /// bounding box width or the decal default), V runs negative, and offsets are
    /// stored in texture units.
    pub fn new(name: &str, size: [f32; 2], offset: [f32; 2], fallback: [f32; 2]) -> Self {
        let texture = if name.len() <= 1 {
            "shadow.tga".to_owned()
        } else {
            format!("{}.tga", name.to_ascii_lowercase())
        };
        let oow = [
            1.0 / if size[0] != 0.0 { size[0] } else { fallback[0] },
            -1.0 / if size[1] != 0.0 { size[1] } else { fallback[1] },
        ];
        Decal {
            texture,
            size: [1.0 / oow[0], 1.0 / oow[1]],
            offset: [-offset[0] * oow[0], -offset[1] * oow[1]],
        }
    }
}

/// Per ThingTemplate index: its SHADOW_DECAL settings (ThingTemplate::validate picks
/// `shadow` for spheres and cylinders, `shadows` for boxes when ShadowTexture is
/// empty). Zero sizes fall back to the model's bounding box from `bounds`.
pub fn kinds(
    catalog: &Catalog,
    templates: &[rgenerals_sim::objects::ThingTemplate],
    bounds: &mut dyn FnMut(&str) -> Option<[f32; 2]>,
) -> Vec<Option<Decal>> {
    let things = rgenerals_assets::data::Things::build(catalog).ok();
    templates
        .iter()
        .map(|t| {
            let thing = things.as_ref()?.get(&t.name)?;
            let field = |k: &str| thing.fields.iter().find(|(n, _)| n == k).map(|(_, v)| v);
            let tokens = |k: &str| field(k).map(crate::particles::tokens).unwrap_or_default();
            if !tokens("Shadow").iter().any(|s| s == "SHADOW_DECAL") {
                return None;
            }
            let real = |k: &str| {
                field(k)
                    .and_then(|v| crate::particles::reals(v).first().copied())
                    .unwrap_or(0.0)
            };
            let mut name = match field("ShadowTexture") {
                Some(Value::Str(s)) => s.clone(),
                Some(v) => crate::particles::tokens(v)
                    .first()
                    .cloned()
                    .unwrap_or_default(),
                None => String::new(),
            };
            if name.is_empty() {
                let boxed = tokens("Geometry")
                    .iter()
                    .any(|g| g.eq_ignore_ascii_case("BOX"));
                name = if boxed { "shadows" } else { "shadow" }.to_owned();
            }
            let size = [real("ShadowSizeX"), real("ShadowSizeY")];
            let fallback = if size.contains(&0.0) {
                t.draw
                    .as_ref()
                    .and_then(|d| bounds(&d.model))
                    .unwrap_or([20.0; 2])
            } else {
                [0.0; 2]
            };
            Some(Decal::new(
                &name,
                size,
                [real("ShadowOffsetX"), real("ShadowOffsetY")],
                fallback,
            ))
        })
        .collect()
}

/// Per ThingTemplate index: an infantry template's ShadowSizeX/Y (a zero falls back to
/// the model's bounding box, as `addDecal` does) and ShadowOffsetX/Y, the terrain
/// decal's default box. Other templates' decals are always resized (horde vehicles,
/// crates).
pub fn terrain_sizes(
    catalog: &Catalog,
    templates: &[rgenerals_sim::objects::ThingTemplate],
    bounds: &mut dyn FnMut(&str) -> Option<[f32; 2]>,
) -> Vec<Option<([f32; 2], [f32; 2])>> {
    let things = rgenerals_assets::data::Things::build(catalog).ok();
    templates
        .iter()
        .map(|t| {
            if !t.is_kind_of("INFANTRY") {
                return None;
            }
            let thing = things.as_ref()?.get(&t.name)?;
            let field = |k: &str| thing.fields.iter().find(|(n, _)| n == k).map(|(_, v)| v);
            let real = |k: &str| {
                field(k)
                    .and_then(|v| crate::particles::reals(v).first().copied())
                    .unwrap_or(0.0)
            };
            let mut size = [real("ShadowSizeX"), real("ShadowSizeY")];
            if size.contains(&0.0) {
                let b = t.draw.as_ref().and_then(|d| bounds(&d.model))?;
                for k in 0..2 {
                    if size[k] == 0.0 {
                        size[k] = b[k];
                    }
                }
            }
            Some((size, [real("ShadowOffsetX"), real("ShadowOffsetY")]))
        })
        .collect()
}

/// W3DProjectedShadow's `BRIDGE_OFFSET_FACTOR`: how far a decal on a bridge sits above
/// the deck.
pub const BRIDGE_OFFSET_FACTOR: f32 = 1.5;

/// One decal vertex in game space.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Vertex {
    pub position: [f32; 3],
    pub uv: [f32; 2],
}

/// `queueDecal` for a decal at `at` facing `angle` (the owner's x axis; v runs at -90
/// degrees): the height samples under its rotated box (at most 104 a side, clipped to
/// the drawn map), 0.1 above the ground, with UVs projected from the owner. An owner
/// on a bridge layer passes the deck height plus BRIDGE_OFFSET_FACTOR: each sample
/// then lies on the higher of the ground and that. Cells split on the load-time
/// `getFlipState` table, as the shadow decal batch does.
pub fn queue(
    map: &HeightMap,
    flips: &[bool],
    decal: &Decal,
    (at, layer_height): ([f32; 2], Option<f32>),
    angle: f32,
    vertices: &mut Vec<Vertex>,
    indices: &mut Vec<u32>,
) {
    let (s, c) = angle.sin_cos();
    let u = [c, s];
    let v = [u[1], -u[0]];
    let (dx, dy) = (decal.size[0], decal.size[1]);
    let (ou, ov) = (decal.offset[0], decal.offset[1]);
    let left = [-dx * u[0] * (0.5 + ou), -dx * u[1] * (0.5 + ou)];
    let right = [dx * u[0] * (0.5 - ou), dx * u[1] * (0.5 - ou)];
    let top = [-dy * v[0] * (0.5 + ov), -dy * v[1] * (0.5 + ov)];
    let bottom = [dy * v[0] * (0.5 - ov), dy * v[1] * (0.5 - ov)];
    let corners = [
        [left[0] + top[0], left[1] + top[1]],
        [right[0] + top[0], right[1] + top[1]],
        [right[0] + bottom[0], right[1] + bottom[1]],
        [left[0] + bottom[0], left[1] + bottom[1]],
    ];
    let (mut min, mut max) = (corners[0], corners[0]);
    for p in &corners[1..] {
        for k in 0..2 {
            min[k] = min[k].min(p[k]);
            max[k] = max[k].max(p[k]);
        }
    }
    let b = map.border as i32;
    let (edge_x, edge_y) = (map.width as i32 - 1, map.height as i32 - 1);
    let clip = |v: i32, edge: i32| v.clamp(0, edge);
    let mut sx = clip(((at[0] + min[0]) / XY_SCALE).floor() as i32 + b, edge_x);
    let mut ex = clip(((at[0] + max[0]) / XY_SCALE).ceil() as i32 + b, edge_x);
    let mut sy = clip(((at[1] + min[1]) / XY_SCALE).floor() as i32 + b, edge_y);
    let mut ey = clip(((at[1] + max[1]) / XY_SCALE).ceil() as i32 + b, edge_y);
    for (s, e) in [(&mut sx, &mut ex), (&mut sy, &mut ey)] {
        let extra = (*e - *s + 1) - 104;
        if extra > 0 {
            *s += extra / 2;
            *e -= extra - extra / 2;
        }
    }
    let (row, column) = (ex - sx + 1, ey - sy + 1);
    if row <= 1 || column <= 1 {
        return;
    }
    let (uu, vv) = (
        [u[0] / decal.size[0], u[1] / decal.size[0]],
        [v[0] / decal.size[1], v[1] / decal.size[1]],
    );
    let base = vertices.len() as u32;
    for j in sy..=ey {
        for i in sx..=ex {
            let p = [((i - b) as f32) * XY_SCALE, ((j - b) as f32) * XY_SCALE];
            let ground = f32::from(map.samples[(j * map.width as i32 + i) as usize]) * HEIGHT_SCALE;
            let h = layer_height.map_or(ground + 0.1, |l| ground.max(l));
            let d = [p[0] - at[0], p[1] - at[1]];
            vertices.push(Vertex {
                position: [p[0], p[1], h],
                uv: [
                    uu[0] * d[0] + uu[1] * d[1] + ou + 0.5,
                    vv[0] * d[0] + vv[1] * d[1] + ov + 0.5,
                ],
            });
        }
    }
    let row = row as u32;
    for j in 0..(column - 1) as u32 {
        for i in 0..row - 1 {
            let (x, y) = (sx + i as i32, sy + j as i32);
            let flip = crate::scorch::flipped(flips, map.width as i32, x, y);
            indices.extend(crate::scorch::quad(base + j * row + i, row, flip));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn flat() -> HeightMap {
        HeightMap {
            width: 40,
            height: 40,
            border: 0,
            boundaries: vec![],
            samples: vec![16; 1600],
            blend: None,
            polygons: None,
            world: Default::default(),
        }
    }

    /// Source-derived W3DProjectedShadowManager decal batch: a cell set in the
    /// `getFlipState` table shares corners 1 and 3; the rest keep the 0–2 split.
    #[test]
    fn decal_shadow_cells_follow_the_terrain_flip_table() {
        let d = Decal::new("ShadowI", [14.0, 14.0], [0.0; 2], [0.0; 2]);
        let mut flips = vec![false; 39 * 39];
        flips[9 * 39 + 9] = true; // the first covered cell, sample (9, 9)
        let (mut v, mut i) = (vec![], vec![]);
        queue(
            &flat(),
            &flips,
            &d,
            ([100.0, 100.0], None),
            0.0,
            &mut v,
            &mut i,
        );
        assert_eq!(i[..6], [1, 3, 0, 1, 4, 3]);
        assert_eq!(i[6..12], [1, 5, 4, 1, 2, 5]);
    }

    /// Source-derived addShadow/queueDecal: a 14 x 14 ShadowI decal at (100, 100)
    /// covers samples 9..11 on each axis 0.1 above the ground; its UVs put the texture
    /// center under the owner, V running against the owner's -90 degree axis.
    #[test]
    fn decal_shadow_covers_the_samples_under_its_box_with_owner_uvs() {
        let d = Decal::new("ShadowI", [14.0, 14.0], [0.0; 2], [0.0; 2]);
        assert_eq!(d.texture, "shadowi.tga");
        // addShadow stores 1 / (1 / size), as the original does.
        assert!((d.size[0] - 14.0).abs() < 1e-5 && (d.size[1] + 14.0).abs() < 1e-5);
        let (mut v, mut i) = (vec![], vec![]);
        queue(
            &flat(),
            &[],
            &d,
            ([100.0, 100.0], None),
            0.0,
            &mut v,
            &mut i,
        );
        assert_eq!(v.len(), 9);
        assert_eq!(i.len(), 4 * 6);
        let center = v[4];
        assert_eq!(center.position, [100.0, 100.0, 16.0 * HEIGHT_SCALE + 0.1]);
        assert_eq!(center.uv, [0.5, 0.5]);
        // East is +u; north is +v (v axis is -y, divided by the negative height).
        assert!((v[5].uv[0] - (0.5 + 10.0 / 14.0)).abs() < 1e-6);
        assert!((v[7].uv[1] - (0.5 + 10.0 / 14.0)).abs() < 1e-6);
        // Facing north, east becomes -v.
        let (mut v, mut i) = (vec![], vec![]);
        queue(
            &flat(),
            &[],
            &d,
            ([100.0, 100.0], None),
            std::f32::consts::FRAC_PI_2,
            &mut v,
            &mut i,
        );
        assert!(
            (v[5].uv[1] - (0.5 - 10.0 / 14.0)).abs() < 1e-5,
            "{:?}",
            v[5]
        );
        // On a bridge deck the samples lie on the deck's offset height, not 0.1
        // above the ground beneath it.
        let deck = 16.0 * HEIGHT_SCALE + 30.0;
        let (mut v, mut i) = (vec![], vec![]);
        queue(
            &flat(),
            &[],
            &d,
            ([100.0, 100.0], Some(deck)),
            0.0,
            &mut v,
            &mut i,
        );
        assert!(v.iter().all(|v| v.position[2] == deck));
        let unnamed = Decal::new("", [0.0, 0.0], [2.0, 0.0], [30.0, 20.0]);
        assert_eq!(unnamed.texture, "shadow.tga");
        assert!((unnamed.size[0] - 30.0).abs() < 1e-4 && (unnamed.size[1] + 20.0).abs() < 1e-4);
        assert!((unnamed.offset[0] + 2.0 / 30.0).abs() < 1e-6);
    }

    /// Local integration: stock Rangers cast 14 x 14 ShadowI decals, Crusaders use
    /// volume shadows instead, the textures load, and DoShadow dogwoods size their
    /// shadow from the model box.
    #[test]
    fn stock_ranger_decal_and_tree_shadow_settings() {
        let Some(install) = rgenerals_assets::install::local() else {
            return;
        };
        let mut session = rgenerals_scenario::Session::default();
        let vfs = session.mount(&install).unwrap();
        let scenario = serde_json::json!({
            "schema_version": 2, "rules": rgenerals_sim::RULES,
            "seed": 1, "tick_limit": 10,
            "terrain": {"map": "maps/tournament desert/tournament desert.map", "active_boundary": 0},
            "objects": [
                {"id": 1, "player": 1, "unit": "AmericaInfantryRanger", "position": [600.0, 600.0, 40.0],
                 "module_tags": null, "aim_inputs": {"relative_angle": 0.0, "aim_delta": 0.0, "preventing_aim": false}},
                {"id": 2, "player": 1, "unit": "AmericaTankCrusader", "position": [700.0, 600.0, 40.0],
                 "module_tags": null, "aim_inputs": {"relative_angle": 0.0, "aim_delta": 0.0, "preventing_aim": false}}],
            "messages": [],
            "construction": {"players": [{"player": 1, "money": 0}], "shroud_disabled": true},
        });
        let prepared = rgenerals_scenario::load_value(vfs, scenario).unwrap();
        let catalog = Catalog::load(vfs).unwrap();
        let kinds = kinds(&catalog, &prepared.templates, &mut |_| None);
        let index = |n: &str| prepared.templates.iter().position(|t| t.name == n).unwrap();
        let ranger = kinds[index("AmericaInfantryRanger")].clone().unwrap();
        assert_eq!(ranger.texture, "shadowi.tga");
        assert!((ranger.size[0] - 14.0).abs() < 1e-5 && (ranger.size[1] + 14.0).abs() < 1e-5);
        assert!(kinds[index("AmericaTankCrusader")].is_none());
        for name in ["shadowi.tga", "shadow.tga"] {
            assert!(rgenerals_assets::texture::load(vfs, name).is_ok(), "{name}");
        }
        let map = rgenerals_assets::map::load(vfs, "maps/tournament desert/tournament desert.map")
            .unwrap();
        let forest = crate::tree::Forest::load(
            &catalog,
            (&map.terrain.world.objects, Default::default()),
            &|_, _| 0.0,
            Default::default(),
            &mut |d| crate::tree::load_type(vfs, d),
        );
        let dogwood = forest
            .types
            .iter()
            .find(|t| t.0.model == "PTDogwod03")
            .unwrap();
        assert!(
            dogwood.0.shadow && dogwood.1.shadow_size > 5.0,
            "{}",
            dogwood.1.shadow_size
        );
    }
}
