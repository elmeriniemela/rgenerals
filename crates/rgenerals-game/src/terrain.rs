//! Presentation-only mesh and camera; original samples/scales come from assets.
use rgenerals_assets::map::{HEIGHT_SCALE, HeightMap, LoadedMap, XY_SCALE};
use rgenerals_assets::w3d::LoadedModel;
use wgpu::util::DeviceExt;

/// Drawn height of a model's origin above its terrain point. The original draws the
/// origin on the ground (the dozer's tires sink into it), so only a z-fight guard.
pub const FOOT: f32 = 0.5;
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Vertex {
    position: [f32; 3],
    normal: [f32; 3],
    uv: [f32; 2],
    blend_uv: [f32; 2],
    blend_alpha: f32,
    classification: f32,
    local_light: [f32; 3],
}
const VERTEX_ATTRIBUTES: [wgpu::VertexAttribute; 7] = wgpu::vertex_attr_array![0=>Float32x3,1=>Float32x3,2=>Float32x2,3=>Float32x2,4=>Float32,5=>Float32,6=>Float32x3];
fn normalized(a: [f32; 3]) -> [f32; 3] {
    let len = (a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).sqrt();
    [a[0] / len, a[1] / len, a[2] / len]
}
pub use crate::camera::{Camera, Location};
/// The height of an off-screen placeholder instance, which keeps an actor's pose region
/// in a model it does not currently draw.
pub const PARKED: f32 = -100_000.0;
#[repr(C)]
#[derive(
    Debug, Clone, Copy, bytemuck::Pod, bytemuck::Zeroable, serde::Serialize, serde::Deserialize,
)]
pub struct Instance {
    pub position: [f32; 3],
    /// View-space matrix columns (game XY/Z mapped to view XZ/Y).
    pub rotation: [[f32; 3]; 3],
    color: [f32; 3],
    effect_visible: f32,
    house: [f32; 3],
    /// `doHideShowSubObjs`: one bit per hidden mesh (sub-object) index.
    hidden: u32,
    /// Infantry scale, receives dynamic lights, house texture layer, mapper time.
    pub params: [f32; 4],
    /// LightEnvironmentClass: ambient, four diffuse colors and four light vectors.
    pub environment: [[f32; 4]; 13],
    /// The stealth look: 1 - effective opacity, the heat vision pass opacity, whether
    /// only that pass draws, and which copy this is (0 the object, 1 skipped, 2 the
    /// translucent copy, 3 the heat vision copy; set by `Gpu::update_instances`).
    pub look: [f32; 4],
    /// W3DScene's behind-building role ([`OCCLUDER`], [`OCCLUDEE`] or 0) and an
    /// occludee's player color index (1..=7); read only by the draw order.
    pub occlusion: [u32; 4],
}
/// One drawn render object of an object, as `RTS3DScene::castRay` tests it for
/// `W3DView::pickDrawable`: its model slot (`None`: the primary model), hidden
/// sub-objects and placement.
#[derive(Clone, Copy, Debug)]
pub struct PickSource {
    pub id: u32,
    model: Option<usize>,
    hidden: u32,
    position: [f32; 3],
    rotation: [[f32; 3]; 3],
}
impl PickSource {
    fn of(id: u32, model: Option<usize>, instance: &Instance) -> Self {
        Self {
            id,
            model,
            hidden: instance.hidden,
            position: instance.position,
            rotation: instance.rotation,
        }
    }
}
/// `CollisionMath::Collide(LineSegClass, TriClass)`: the two-sided ray-triangle
/// distance along `dir`.
fn ray_triangle(eye: [f32; 3], dir: [f32; 3], t: [[f32; 3]; 3]) -> Option<f32> {
    let sub = |a: [f32; 3], b: [f32; 3]| [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
    let cross = |a: [f32; 3], b: [f32; 3]| {
        [
            a[1] * b[2] - a[2] * b[1],
            a[2] * b[0] - a[0] * b[2],
            a[0] * b[1] - a[1] * b[0],
        ]
    };
    let dot = |a: [f32; 3], b: [f32; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    let (e1, e2) = (sub(t[1], t[0]), sub(t[2], t[0]));
    let p = cross(dir, e2);
    let det = dot(e1, p);
    if det == 0.0 {
        return None;
    }
    let s = sub(eye, t[0]);
    let u = dot(s, p) / det;
    let q = cross(s, e1);
    let v = dot(dir, q) / det;
    let d = dot(e2, q) / det;
    (u >= 0.0 && v >= 0.0 && u + v <= 1.0 && d >= 0.0).then_some(d)
}
/// The 12 triangles of a box from its center and three half-extent axes.
fn box_triangles(center: [f32; 3], axes: [[f32; 3]; 3]) -> impl Iterator<Item = [[f32; 3]; 3]> {
    let corner = move |i: usize| {
        std::array::from_fn(|k| {
            center[k]
                + (0..3)
                    .map(|a| {
                        if i >> a & 1 == 1 {
                            axes[a][k]
                        } else {
                            -axes[a][k]
                        }
                    })
                    .sum::<f32>()
        })
    };
    // Two triangles per face: each face holds the corners with one bit fixed.
    (0..3).flat_map(move |a| {
        [0, 1].into_iter().flat_map(move |side| {
            let (b, c) = ((a + 1) % 3, (a + 2) % 3);
            let at = |x: usize, y: usize| corner(side << a | x << b | y << c);
            [
                [at(0, 0), at(1, 0), at(1, 1)],
                [at(0, 0), at(1, 1), at(0, 1)],
            ]
        })
    })
}
/// [`Instance::occlusion`]'s potential occluder (a STRUCTURE) and occludee roles.
pub const OCCLUDER: u32 = 1;
pub const OCCLUDEE: u32 = 2;
/// The stencil's shadow volume count bits and the first seven occluded player color
/// bits (the eighth color takes bit 3; the occluder bit is 0x80).
const SHADOW_BITS: u32 = 0x0f;
const OCCLUDED_BITS: u32 = 0x70;
/// MAX_PLAYER_COUNT's colors index 1-8 in four stencil bits.
pub const MAX_OCCLUDED_COLORS: usize = 8;
/// `playerIndexToColorIndex(k + 1) << 3`: the k-th occluded color's index with its
/// four bits flipped, so the first seven leave bit 3 to the shadow volumes.
pub fn occluded_stencil(k: usize) -> u32 {
    ((k as u32 + 1).reverse_bits() >> 28) << 3
}
/// GameData's OccludedColorLuminanceScale.
const OCCLUDED_LUMINANCE_SCALE: f32 = 0.5;
/// flushOccludedObjectsIntoStencil's colors: each player with a potential occludee,
/// in player order, and its marker color, the player color with
/// its HSV value scaled by OccludedColorLuminanceScale at alpha 0.5.
pub fn occluded_colors<'a>(
    instances: impl IntoIterator<Item = &'a Instance>,
) -> Vec<(u32, [f32; 4])> {
    let mut players: std::collections::BTreeMap<u32, [f32; 3]> = Default::default();
    for i in instances {
        if i.occlusion[0] == OCCLUDEE && i.position[1] != PARKED {
            players.entry(i.occlusion[1]).or_insert(i.house);
        }
    }
    players
        .into_iter()
        .take(MAX_OCCLUDED_COLORS)
        .map(|(p, [r, g, b])| {
            // HSV_To_RGB(RGB_To_HSV(c) with V scaled) scales every channel by it.
            let s = OCCLUDED_LUMINANCE_SCALE;
            (p, [r * s, g * s, b * s, 0.5])
        })
        .collect()
}
/// `RTS3DScene::Visibility_Check` with UseBehindBuildingMarker: a visible opaque
/// STRUCTURE is a potential occluder; any other object of a SCORE, SCORE_CREATE,
/// SCORE_DESTROY or MP_COUNT_FOR_VICTORY kind is a potential occludee once its
/// safe occlusion frame has come (the frame counts as past the default delay at the
/// start). The occludee keeps its player in the second word, and a translucent one
/// (ERF_IS_TRANSLUCENT, an effective opacity below 1) 1 in the third: it enters the
/// stencil only. A translucent structure is no occluder.
fn occlusion_role(
    player: &crate::playback::Playback,
    o: &rgenerals_sim::objects::Object,
    look: [f32; 4],
) -> [u32; 4] {
    let core = player.world.core();
    // OPTIONS_SET_OCCLUSION_MODE can turn GameLogic's markers off. A heat-only look
    // draws no object of its own.
    let markers =
        (core.script_engine()).and_then(|e| e.presentation.behind_building_markers) != Some(false);
    if !markers || look[2] > 0.5 {
        return [0; 4];
    }
    // Only a translucent copy stands in (see `model::stealth_copies`).
    let translucent = look[0] > 0.0;
    let frame = core.tick().max(rgenerals_sim::objects::OCCLUSION_DELAY + 1);
    match template_occlusion(&core.templates()[o.template]) {
        OCCLUDER if !translucent => [OCCLUDER, 0, 0, 0],
        OCCLUDEE if translucent && look[0] >= 1.0 => [0; 4],
        OCCLUDEE if o.occlusion_safe <= frame => {
            [OCCLUDEE, o.actor.player, u32::from(translucent), 0]
        }
        _ => [0; 4],
    }
}
/// A template's potential behind-building role: STRUCTURE occludes; SCORE,
/// SCORE_CREATE, SCORE_DESTROY or MP_COUNT_FOR_VICTORY objects are occluded.
pub fn template_occlusion(t: &rgenerals_sim::objects::ThingTemplate) -> u32 {
    if t.is_kind_of("STRUCTURE") {
        OCCLUDER
    } else if [
        "SCORE",
        "SCORE_CREATE",
        "SCORE_DESTROY",
        "MP_COUNT_FOR_VICTORY",
    ]
    .iter()
    .any(|k| t.is_kind_of(k))
    {
        OCCLUDEE
    } else {
        0
    }
}
/// The drawable's tint (`getSelectionColor`) waits in the alpha of the first three
/// diffuse colors, which the shader never reads, so relighting keeps it.
fn set_tint(instance: &mut Instance, tint: [f32; 3]) {
    for (light, t) in instance.environment[1..4].iter_mut().zip(tint) {
        light[3] = t;
    }
}
fn tint(instance: &Instance) -> [f32; 3] {
    std::array::from_fn(|i| instance.environment[1 + i][3])
}
/// W3DRenderObjectSnapshot: immutable posed geometry and module transform. A save
/// keeps the model, placement and sub-object visibility; loading re-creates the
/// model in its bind pose (`W3DRenderObjectSnapshot::xfer`).
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct FrozenDraw {
    /// None selects the shared primary model.
    pub slot: Option<usize>,
    pub instance: Instance,
    /// The hidden meshes.
    pub hidden: Vec<bool>,
    #[serde(skip)]
    pub vertices: Vec<crate::model::Vertex>,
}
/// Whether `vertices` from `start` on are exactly the frozen draws, then `bind`.
fn frozen_tail_matches(
    vertices: &[crate::model::Vertex],
    start: usize,
    draws: &[&FrozenDraw],
    bind: &[crate::model::Vertex],
) -> bool {
    let parts = || draws.iter().map(|d| d.vertices.as_slice()).chain([bind]);
    if vertices.len() != start + parts().map(<[_]>::len).sum::<usize>() {
        return false;
    }
    let mut at = start;
    parts().all(|part| {
        let held = &vertices[at..at + part.len()];
        at += part.len();
        bytemuck::cast_slice::<_, u8>(held) == bytemuck::cast_slice::<_, u8>(part)
    })
}
/// Convert both basis axes: B * game_rotation * B (B swaps game Y and Z).
fn view_rotation(m: rgenerals_sim::matrix::Matrix) -> [[f32; 3]; 3] {
    let m = m.0;
    [
        [m[0][0], m[2][0], m[1][0]],
        [m[0][2], m[2][2], m[1][2]],
        [m[0][1], m[2][1], m[1][1]],
    ]
}
#[derive(serde::Serialize)]
pub struct Plan {
    pub vertex_count: usize,
    pub triangle_count: usize,
    pub flipped_cells: Option<usize>,
    pub custom_edge_cells: Option<usize>,
    pub extra_blend_cells: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pathfind_grid: Option<rgenerals_sim::pathfinding::Summary>,
    pub coverage: &'static str,
    #[serde(skip)]
    vertices: Vec<Vertex>,
    #[serde(skip)]
    indices: Vec<u32>,
    #[serde(skip)]
    base_index_count: usize,
    /// Each grid cell's current diagonal (its vertices' rotation).
    #[serde(skip)]
    flips: Vec<bool>,
    /// Each extra blend draw after the grid: its cell and current diagonal.
    #[serde(skip)]
    extras: Vec<(usize, bool)>,
}
/// Writes a cell's four corners in the rotation `flip` selects.
fn place(slots: &mut [Vertex], flip: bool, corner: impl Fn(usize) -> Vertex) {
    for (slot, i) in slots
        .iter_mut()
        .zip(rgenerals_assets::map::tiles::upload_order(flip))
    {
        *slot = corner(i);
    }
}
/// A cell's corners in original order, undoing the rotation `flip` selected.
fn corners(slots: &[Vertex], flip: bool) -> [Vertex; 4] {
    let order = rgenerals_assets::map::tiles::upload_order(flip);
    std::array::from_fn(|corner| slots[order.iter().position(|&i| i == corner).unwrap()])
}
impl Plan {
    /// HeightMapRenderObjClass::updateBlock re-reads getUVData/getAlphaUVData and the
    /// extra blends from the current heights: refresh the textures and diagonals of
    /// these cell rows, keeping each corner's position, normal and classification.
    fn retexture(
        &mut self,
        blend: &rgenerals_assets::map::tiles::Blend,
        relief: rgenerals_assets::map::tiles::Relief<'_>,
        rows: std::ops::Range<usize>,
    ) {
        use rgenerals_assets::map::tiles;
        let cells = relief.width - 1;
        let sample = |cell: usize| cell / cells * relief.width + cell % cells;
        for cell in rows.start * cells..rows.end * cells {
            let s = sample(cell);
            let slots = &mut self.vertices[cell * 4..cell * 4 + 4];
            let old = corners(slots, self.flips[cell]);
            let (uv, _) = tiles::tile_uv(blend, relief, s, blend.indices[s], false);
            let overlay = tiles::primary_blend(blend, relief, s, false);
            place(slots, overlay.flip, |i| Vertex {
                uv: uv[i],
                blend_uv: overlay.uv[i],
                blend_alpha: f32::from(overlay.alpha[i]) / 255.0,
                ..old[i]
            });
            self.flips[cell] = overlay.flip;
        }
        let grid = self.flips.len() * 4;
        for (i, (cell, flip)) in self.extras.iter_mut().enumerate() {
            if !(rows.start * cells..rows.end * cells).contains(cell) {
                continue;
            }
            let Some(overlay) = tiles::extra_blend(blend, relief, sample(*cell)) else {
                continue;
            };
            let slots = &mut self.vertices[grid + i * 4..grid + i * 4 + 4];
            let old = corners(slots, *flip);
            place(slots, overlay.flip, |i| Vertex {
                uv: overlay.uv[i],
                blend_uv: overlay.uv[i],
                blend_alpha: f32::from(overlay.alpha[i]) / 255.0,
                ..old[i]
            });
            *flip = overlay.flip;
        }
    }
}
fn prepare(heights: &HeightMap, texture: Option<&rgenerals_assets::map::tiles::Atlas>) -> Plan {
    let standard = crate::light::map_lights(heights);
    let count = (heights.width as usize - 1) * (heights.height as usize - 1);
    let mut vertices = Vec::with_capacity(count * 4);
    let mut indices = Vec::with_capacity(count * 6);
    let mut flips = Vec::with_capacity(count);
    let mut extras = vec![];
    let sample = |x: u32, y: u32| {
        f32::from(heights.samples[(y * heights.width + x) as usize]) * HEIGHT_SCALE
    };
    for y in 0..heights.height - 1 {
        for x in 0..heights.width - 1 {
            let cell = (y * (heights.width - 1) + x) as usize;
            let uv = texture.map_or([[0.0; 2]; 4], |a| a.cell_uvs[cell]);
            let blend_uv = texture.map_or([[0.0; 2]; 4], |a| a.cell_blend_uvs[cell]);
            let blend_alpha = texture.map_or([0.0; 4], |a| a.cell_blend_alpha[cell]);
            let flip = texture.is_some_and(|a| a.cell_flips[cell]);
            let order = rgenerals_assets::map::tiles::upload_order(flip);
            flips.push(flip);
            let base = vertices.len() as u32;
            let mut corners = Vec::with_capacity(4);
            for (i, (cx, cy)) in [(x, y), (x + 1, y), (x + 1, y + 1), (x, y + 1)]
                .into_iter()
                .enumerate()
            {
                let left = cx.saturating_sub(1);
                let right = (cx + 1).min(heights.width - 1);
                let bottom = cy.saturating_sub(1);
                let top = (cy + 1).min(heights.height - 1);
                // updateVB keeps a two-cell baseline even where the samples clamp
                // at the map boundary.
                let dx = (sample(right, cy) - sample(left, cy)) / (2.0 * XY_SCALE);
                let dy = (sample(cx, top) - sample(cx, bottom)) / (2.0 * XY_SCALE);
                corners.push(Vertex {
                    position: [
                        (cx as f32 - heights.border as f32) * XY_SCALE,
                        sample(cx, cy),
                        (cy as f32 - heights.border as f32) * XY_SCALE,
                    ],
                    normal: [-dx, 1.0, -dy],
                    uv: uv[i],
                    blend_uv: blend_uv[i],
                    blend_alpha: blend_alpha[i],
                    classification: -1.0,
                    local_light: [0.0; 3],
                });
                let vertex = corners.last_mut().unwrap();
                vertex.local_light =
                    crate::light::terrain_light(&standard, vertex.position, vertex.normal);
            }
            for corner in order {
                vertices.push(corners[corner]);
            }
            // HeightMapRenderObjClass's static IB. Rotating the complete vertices
            // above changes the shared diagonal from corners 0–2 to corners 1–3.
            indices.extend([base, base + 2, base + 3, base, base + 1, base + 2]);
        }
    }
    let base_index_count = indices.len();
    if let Some(atlas) = texture {
        for extra in &atlas.extra_blends {
            // Recover the original corners before applying the third layer's own
            // diagonal. getStaticDiffuse uses the same normals as the base mesh.
            let primary = corners(
                &vertices[extra.cell * 4..extra.cell * 4 + 4],
                flips[extra.cell],
            );
            let base = vertices.len() as u32;
            let overlay = &extra.overlay;
            vertices.extend([primary[0]; 4]);
            place(&mut vertices[base as usize..], overlay.flip, |i| Vertex {
                uv: overlay.uv[i],
                blend_uv: overlay.uv[i],
                blend_alpha: f32::from(overlay.alpha[i]) / 255.0,
                ..primary[i]
            });
            extras.push((extra.cell, overlay.flip));
            indices.extend([base, base + 2, base + 3, base, base + 1, base + 2]);
        }
    }
    Plan {
        vertex_count: vertices.len(),
        triangle_count: indices.len() / 3,
        pathfind_grid: None,
        flipped_cells: texture.map(|a| a.flipped_cells),
        custom_edge_cells: texture.map(|a| a.custom_edge_cells),
        extra_blend_cells: texture.map_or(0, |a| a.extra_blend_cells),
        coverage: "original cell diagonals, normals and map lighting; primary and extra blends with cliff UV adjustment; custom edges excluded",
        vertices,
        indices,
        base_index_count,
        flips,
        extras,
    }
}

/// TerrainTextureClass::update: MIP_LEVELS_3, A1R5G5B5, D3DX_FILTER_BOX.
/// Four wrapped border pixels become one at the last level, preventing class bleed.
fn atlas_mips(width: u32, height: u32, rgba: &[u8]) -> Vec<(u32, u32, Vec<u8>)> {
    let mut mips = vec![(width, height, rgba.to_vec())];
    while mips.len() < 3 {
        let (w, h, src) = mips.last().unwrap();
        if *w < 2 || *h < 2 {
            break;
        }
        let (nw, nh) = (w / 2, h / 2);
        let mut out = vec![0u8; (nw * nh * 4) as usize];
        for y in 0..nh as usize {
            for x in 0..nw as usize {
                for c in 0..4 {
                    let at = |dx: usize, dy: usize| {
                        u32::from(src[((2 * y + dy) * *w as usize + 2 * x + dx) * 4 + c])
                    };
                    let values = [at(0, 0), at(1, 0), at(0, 1), at(1, 1)];
                    out[(y * nw as usize + x) * 4 + c] = if c == 3 {
                        // Every mip is stored with one alpha bit, not RGBA8 alpha.
                        if values.iter().sum::<u32>() >= 510 {
                            255
                        } else {
                            0
                        }
                    } else {
                        // Filter normalized five-bit colors, then store the next
                        // A1R5G5B5 level before filtering it again. Expand for wgpu.
                        let v = ((values.iter().map(|v| v >> 3).sum::<u32>() + 2) / 4) as u8;
                        (v << 3) | (v >> 2)
                    };
                }
            }
        }
        mips.push((nw, nh, out));
    }
    mips
}

/// TerrainShaderPixelShader (also TerrainShader2Stage) and RoadShaderPixelShader.
/// The extra pass uses TextureFilterClass's linear default min/mag independently
/// of the terrain switches; device-dependent anisotropy is not selected here.
fn atlas_samplers(
    filtering: rgenerals_assets::map::tiles::Filtering,
) -> [wgpu::SamplerDescriptor<'static>; 3] {
    let linear = filtering.bilinear || filtering.trilinear;
    let base = wgpu::SamplerDescriptor {
        label: Some("terrain base atlas"),
        mag_filter: if linear {
            wgpu::FilterMode::Linear
        } else {
            wgpu::FilterMode::Nearest
        },
        min_filter: if linear {
            wgpu::FilterMode::Linear
        } else {
            wgpu::FilterMode::Nearest
        },
        mipmap_filter: if filtering.trilinear {
            wgpu::MipmapFilterMode::Linear
        } else {
            wgpu::MipmapFilterMode::Nearest
        },
        ..Default::default()
    };
    let mut primary = base.clone();
    primary.label = Some("terrain primary blend atlas");
    // Original quirk: stage 1 keeps linear mip filtering even with trilinear off.
    primary.mipmap_filter = wgpu::MipmapFilterMode::Linear;
    let extra = wgpu::SamplerDescriptor {
        label: Some("terrain extra blend atlas"),
        address_mode_u: wgpu::AddressMode::Repeat,
        address_mode_v: wgpu::AddressMode::Repeat,
        min_filter: wgpu::FilterMode::Linear,
        mag_filter: wgpu::FilterMode::Linear,
        ..base.clone()
    };
    [base, primary, extra]
}
/// Terrain then object lights for the shaders: ambient, three diffuse colors and three
/// light rays (`-lightPos`) in game client axes (game x, z, y).
pub type Lights = [[f32; 4]; 14];
/// The map's GlobalLighting at its TimeOfDay (`setTimeOfDay`), for `doTheLight`: only
/// the first light's ambient counts. Maps without the chunk keep the diagnostic light.
pub fn lights(map: &HeightMap) -> Lights {
    let mut out = [[0.0; 4]; 14];
    let Some((terrain, objects)) = map.world.lighting.as_ref().and_then(|l| l.current()) else {
        let ray = normalized([-0.4, 0.9, -0.5]);
        for base in [0, 7] {
            out[base] = [0.3, 0.3, 0.3, 0.0];
            out[base + 1] = [0.7, 0.7, 0.7, 0.0];
            out[base + 4] = [ray[0], ray[1], ray[2], 0.0];
        }
        return out;
    };
    for (base, set) in [(0, terrain), (7, objects)] {
        let a = set[0].ambient;
        out[base] = [a[0], a[1], a[2], 0.0];
        for (i, light) in set.iter().enumerate() {
            let (d, p) = (light.diffuse, light.light_pos);
            out[base + 1 + i] = [d[0], d[1], d[2], 0.0];
            out[base + 4 + i] = [-p[0], -p[2], -p[1], 0.0];
        }
    }
    out
}

/// The static model an object draws as: its template, or `GenericDebris:MODEL` for
/// debris (one template, many models).
/// The static model key prefix of the move hint's sampled frames.
pub const MOVE_HINT: &str = "MoveHint";
/// How long a move hint shows (`W3DInGameUI::drawMoveHints`).
pub const MOVE_HINT_FRAMES: u32 = 40;
/// `InGameUI::createMoveHint` for the local player's MSG_DO_MOVETO, ATTACKMOVETO and ADD_WAYPOINT:
/// (frames since the order, destination on the ground). Logic ticks stand in for
/// client frames, and the immobile single-selection exception is not applied.
pub fn move_hints(player: &crate::playback::Playback) -> Vec<(u32, [f32; 3])> {
    use rgenerals_sim::objects::Message;
    let (Some(local), core) = (player.local, player.world.core()) else {
        return vec![];
    };
    let now = player.world.tick();
    let mut out = vec![];
    for record in core.messages() {
        if record.player != local || record.tick > now || now - record.tick > MOVE_HINT_FRAMES {
            continue;
        }
        let elapsed = now - record.tick;
        let at = match &record.message {
            Message::DoMoveTo { position }
            | Message::DoAttackMoveTo { position }
            | Message::AddWaypoint { position } => *position,
            _ => continue,
        };
        let ground = core
            .terrain()
            .and_then(|t| t.sample(at[0], at[1]).ok())
            .map_or(at[2], |s| s.height);
        out.push((elapsed, [at[0], at[1], ground]));
    }
    out
}
/// The static model key prefix of the RallyPointMarker's looping SCMRally frames.
pub const RALLY_MARKER: &str = "RallyPointMarker";
/// `ControlBar::showRallyPoint` from the command context: the single selected
/// producer's rally point, where its RallyPointMarker stands.
pub fn rally_marker(player: &crate::playback::Playback) -> Option<[f32; 3]> {
    let &[id] = crate::input::selection(player).as_slice() else {
        return None;
    };
    rally_path(player, id)?.0.last().copied()
}
/// A rally line's points and its node marker positions.
pub type RallyPath = (Vec<[f32; 3]>, Vec<[f32; 3]>);
/// W3DBibBuffer's highlighted (red) bib texture.
pub const BIB_TEXTURE: &str = "TBRedBib.tga";
/// The bibs one frame draws: an illegal ghost's and its blocker's.
const MAX_BIBS: usize = 2;
/// The waypoint node marker model (`W3DWaypointBuffer`'s SCMNode).
pub const WAYPOINT_NODE: &str = "SCMNode";
/// The static model key prefix of the GarrisonGun drawable's models.
pub const GARRISON_GUN: &str = "GarrisonGun";
/// A GarrisonGun draw module's model for its FIRING_A state or default.
pub fn garrison_gun_model(draw: &rgenerals_sim::objects::DrawData, firing: bool) -> Option<String> {
    let flags: &[&str] = if firing { &["FIRING_A"] } else { &[] };
    let model = condition_model(draw, flags).unwrap_or(&draw.model);
    (!model.is_empty() && !model.eq_ignore_ascii_case("None"))
        .then(|| format!("{GARRISON_GUN}:{}", model.to_ascii_lowercase()))
}
/// `W3DWaypointBuffer::drawWaypoints`: in waypoint mode (Alt held) each selected
/// object's goal path ahead of it, from its position, with a node at every waypoint;
/// otherwise its rally path.
pub fn selection_path(
    player: &crate::playback::Playback,
    waypoint_mode: bool,
    id: u32,
) -> Option<RallyPath> {
    if !waypoint_mode {
        return rally_path(player, id);
    }
    let core = player.world.core();
    let o = core.object(id)?;
    if player.templates[o.template].is_kind_of("IGNORED_IN_GUI") {
        return None;
    }
    let ahead = o.ai()?.waypoint_path();
    if ahead.is_empty() {
        return None;
    }
    let mut points = vec![o.position];
    // MAX_DISPLAY_NODES: the line keeps its first 512 waypoints; every node draws.
    points.extend(ahead.iter().take(512));
    Some((points, ahead.to_vec()))
}
/// `W3DWaypointBuffer::drawWaypoints` outside waypoint mode, for a selected, locally
/// controlled producer with a rally point: the line's points (exit, natural rally
/// point, the footprint corners it wraps around, the rally point) and the node marker
/// positions (the natural rally point and the corners).
pub fn rally_path(player: &crate::playback::Playback, id: u32) -> Option<RallyPath> {
    use rgenerals_sim::production::Exit;
    let core = player.world.core();
    let o = core.object(id)?;
    if Some(o.actor.player) != player.local {
        return None;
    }
    let system = core.production_report()?;
    let spec = system.specs.get(o.template)?.as_ref()?;
    if !matches!(
        spec.exit,
        Exit::SupplyCenter | Exit::Default | Exit::Queue(_) | Exit::Parking(_)
    ) {
        return None;
    }
    let mut rally = system.queues.get(&id)?.rally?;
    let entry = core.partition()?.entry(id)?;
    let (ctr, angle, g) = (o.position, entry.angle, entry.geometry);
    let world = |v| rgenerals_sim::supply::to_world(ctr, angle, v);
    if let Some(sample) = core
        .terrain()
        .and_then(|t| t.sample(rally[0], rally[1]).ok())
    {
        rally[2] = sample.height;
    }
    // ParkingPlaceBehavior's exit and natural rally point are both its HeliPark01
    // bone, so the line runs straight from it without wrapping the footprint; an
    // airfield without the bone draws no line, only the marker.
    if let Exit::Parking(parking) = &spec.exit {
        let Some((bone, _)) = parking.heli_park else {
            return Some((vec![rally], vec![]));
        };
        let pad = world(bone);
        return Some((vec![pad, rally], vec![pad]));
    }
    let exit = world(spec.create_point);
    let natural = world(spec.natural_rally);
    let mut points = vec![exit];
    let mut nodes = vec![];
    let box_wrap = natural != exit;
    if box_wrap {
        points.push(natural);
    }
    let len2 = |v: [f32; 2]| v[0] * v[0] + v[1] * v[1];
    let normalize = |v: [f32; 2]| {
        let l = len2(v).sqrt();
        if l > 0.0 { [v[0] / l, v[1] / l] } else { v }
    };
    if box_wrap {
        // Does the rally point lie behind the door, so the line wraps the footprint?
        let way_dir = normalize([natural[0] - exit[0], natural[1] - exit[1]]);
        let way_out = [
            way_dir[0] * 99999.9 + natural[0],
            way_dir[1] * 99999.9 + natural[1],
        ];
        let way_length = 99999.9_f32;
        let rally_to_way = [way_out[0] - rally[0], way_out[1] - rally[1]];
        let to_rally = normalize([natural[0] - rally[0], natural[1] - rally[1]]);
        if 100.0 + len2(rally_to_way).sqrt() > way_length
            && to_rally[0] * way_dir[0] + to_rally[1] * way_dir[1] > 0.0
        {
            let (c, s) = (angle.cos(), angle.sin());
            let (major, minor) = (g.major, g.minor);
            let (exc, eyc, exs, eys) = (major * c, minor * c, major * s, minor * s);
            let corners = [
                [ctr[0] - exc - eys, ctr[1] + eyc - exs],
                [ctr[0] + exc - eys, ctr[1] + eyc + exs],
                [ctr[0] + exc + eys, ctr[1] - eyc + exs],
                [ctr[0] - exc + eys, ctr[1] - eyc - exs],
            ];
            let (mut near, mut far) = (None, None);
            let (mut near_d, mut far_d) = (99999.9_f32, 99999.9_f32);
            for corner in corners {
                let to_exit = normalize([exit[0] - corner[0], exit[1] - corner[1]]);
                let d = len2([rally[0] - corner[0], rally[1] - corner[1]]).sqrt();
                if to_exit[0] * way_dir[0] + to_exit[1] * way_dir[1] < 0.0 {
                    if d < near_d {
                        near_d = d;
                        near = Some(corner);
                    }
                } else if d < far_d {
                    far_d = d;
                    far = Some(corner);
                }
            }
            if let Some(n) = near {
                points.push([n[0], n[1], ctr[2]]);
                nodes.push([n[0], n[1], ctr[2]]);
                if let Some(f) = far {
                    let first = normalize([natural[0] - n[0], natural[1] - n[1]]);
                    let to_rp = normalize([n[0] - rally[0], n[1] - rally[1]]);
                    if to_rp[0] * first[0] + to_rp[1] * first[1] < 0.0 {
                        points.push([f[0], f[1], ctr[2]]);
                        nodes.push([f[0], f[1], ctr[2]]);
                    }
                }
            }
        }
    }
    points.push(rally);
    nodes.push(natural);
    Some((points, nodes))
}
pub fn model_key(player: &crate::playback::Playback, o: &rgenerals_sim::objects::Object) -> String {
    // Neutrals and enemies see a disguised object as its disguise.
    let template = player
        .world
        .core()
        .disguised_as(o.actor.id)
        .filter(|_| crate::presentation::sees_disguise(player, o))
        .unwrap_or(o.template);
    let name = &player.templates[template].name;
    match o.debris_model() {
        Some(model) => format!("{name}:{model}"),
        None => name.clone(),
    }
}
/// `SparseMatchFinder::findBestInfoSlow` over the draw's condition states (after
/// IgnoreConditionStates): the most flags in common, then the fewest of the state's
/// flags the object lacks; each state's sets are tried last first.
pub fn condition_state<'a>(
    draw: &'a rgenerals_sim::objects::DrawData,
    flags: &[&str],
) -> Option<&'a rgenerals_sim::objects::ConditionModel> {
    crate::draw_state::matched(draw, flags).map(|i| &draw.condition_models[i])
}
/// The matched state's Model (`findBestInfo`).
pub fn condition_model<'a>(
    draw: &'a rgenerals_sim::objects::DrawData,
    flags: &[&str],
) -> Option<&'a str> {
    condition_state(draw, flags)
        .map(|s| s.model.as_str())
        .filter(|m| !m.is_empty())
}
/// `doHideShowSubObjs` on a freshly drawn model: each listed sub-object (by full
/// name, else the name after the hierarchy's '.') and the sub-objects on bones below
/// its bone, hidden or shown in list order, for every mesh index.
pub fn hidden_meshes<'a>(
    model: &LoadedModel,
    hide_show: impl IntoIterator<Item = &'a (String, bool)>,
) -> Vec<bool> {
    let mut mask = vec![false; model.meshes.len()];
    let short = |n: &str| n.split_once('.').map_or(n, |(_, s)| s).to_owned();
    for (name, hide) in hide_show {
        let found = model
            .meshes
            .iter()
            .position(|m| m.name.eq_ignore_ascii_case(name))
            .or_else(|| {
                model
                    .meshes
                    .iter()
                    .position(|m| short(&m.name).eq_ignore_ascii_case(name))
            });
        let Some(found) = found else {
            continue;
        };
        let bone = model.meshes[found].bone;
        for (i, m) in model.meshes.iter().enumerate() {
            let mut child = false;
            let mut b = m.bone;
            while b != 0 {
                match model.parents.get(b).copied().flatten() {
                    Some(p) => b = p,
                    None => break,
                }
                if b == bone {
                    child = true;
                    break;
                }
            }
            if i == found || child {
                mask[i] = *hide;
            }
        }
    }
    mask
}
fn effect_visibility(
    model: &LoadedModel,
    binding: &crate::draw_state::Binding,
    track: &crate::draw_state::Track,
) -> Vec<bool> {
    let mut mask = hidden_meshes(model, track.visibility());
    headlights(model, &mut mask, binding.night);
    if let Some(barrels) = binding.barrels(track, model) {
        track.muzzle_visibility(model, &barrels, &mut mask);
    }
    mask
}
/// `W3DModelDraw::hideAllHeadlights`, after every state's show/hide operations:
/// sub-objects named with HEADLIGHT show only at night.
pub fn headlights(model: &LoadedModel, mask: &mut [bool], night: bool) {
    for (mesh, hidden) in model.meshes.iter().zip(mask) {
        if mesh.name.contains("HEADLIGHT") {
            *hidden = !night;
        }
    }
}
/// Compact fallback for static instances. Sampled draw tracks use all meshes.
pub fn hidden_mask(model: &LoadedModel, hide_show: &[(String, bool)], night: bool) -> u32 {
    let mut mask = hidden_meshes(model, hide_show);
    headlights(model, &mut mask, night);
    mask.into_iter()
        .take(32)
        .enumerate()
        .fold(0, |mask, (i, hide)| mask | (u32::from(hide) << i))
}
/// The draw data of a static model key's template (`name` or `name:debris model`).
fn draw_of<'a>(
    player: &'a crate::playback::Playback,
    key: &str,
) -> Option<&'a rgenerals_sim::objects::DrawData> {
    // GenericDebris has no model draw; its animated models have debris bindings.
    if let Some(b) = player.binding(key).filter(|b| b.debris.is_some()) {
        return Some(&b.draw);
    }
    player.template(key.split(':').next()?)?.draw.as_ref()
}
/// The static model key of a template key's condition model.
pub fn condition_key(key: &str, model: &str) -> String {
    format!("{key}:@{}", model.to_ascii_lowercase())
}
/// Whether the slot `unit` is the one a `key` actor in a state drawing `model`
/// selects (`condition_key`, or `key` itself for the draw module's own model).
fn selects(unit: &str, key: &str, draw_model: &str, model: &str) -> bool {
    if model.is_empty() || model.eq_ignore_ascii_case("None") {
        return false;
    }
    if model.eq_ignore_ascii_case(draw_model) {
        return unit == key;
    }
    unit.strip_prefix(key)
        .and_then(|u| u.strip_prefix(":@"))
        .is_some_and(|u| u == model.to_ascii_lowercase())
}
pub struct StaticModel {
    pub unit: String,
    pub model: LoadedModel,
    pub plan: crate::model::Plan,
    /// Condition-driven clips: every actor of this template then has its own pose.
    pub anim: Option<ModelAnim>,
}
/// Loaded clips and per-actor pose workspaces for one model.
pub struct ModelAnim {
    pub clips: std::collections::BTreeMap<String, rgenerals_assets::w3d::animation::LoadedClip>,
    pub bind: rgenerals_assets::w3d::animation::Clip,
    /// handleClientTurretPositioning's angle and pitch pivots and art angles of
    /// each condition state (in `Binding::states` order).
    pub turrets: Vec<Option<TurretPose>>,
    pub vertices: Vec<crate::model::Vertex>,
    samples: Vec<(
        rgenerals_assets::w3d::animation::Workspace,
        rgenerals_assets::w3d::animation::Pose,
    )>,
    keys: Vec<Option<PoseKey>>,
}
/// An object's last shadow volume in object space, what it was extruded from and the
/// transform it was built at (`m_objectXformHistory`).
struct CachedVolume {
    key: VolumeKey,
    built: [[f32; 4]; 3],
    volume: Vec<[f32; 3]>,
    /// The volume at the last transform it was drawn at, and that transform.
    placed: ([[f32; 4]; 3], Vec<[f32; 3]>),
}
/// Static model slots by unit, and each unit's slots (`View::slot_names`).
#[derive(Default)]
struct SlotNames(
    std::collections::HashMap<String, usize>,
    std::collections::HashMap<String, Vec<usize>>,
);
/// Everything besides the transform a cached shadow volume was extruded from: the
/// caster, the sampled pose, the sun and the terrain under it.
#[derive(Clone, Copy, PartialEq)]
struct VolumeKey {
    caster: usize,
    pose: Option<PoseKey>,
    sun: [u32; 3],
    terrain: u32,
}
#[derive(Clone, Copy, PartialEq)]
struct PoseKey {
    id: u32,
    revision: u32,
    animation: Option<usize>,
    frame: u32,
    aims: [[u32; 2]; 2],
}
impl PoseKey {
    fn new(track: &crate::draw_state::Track, aims: [(f32, f32); 2]) -> Self {
        Self {
            id: track.id,
            revision: track.revision,
            animation: track.animation,
            frame: track.frame.to_bits(),
            aims: aims.map(|(a, p)| [a.to_bits(), p.to_bits()]),
        }
    }
}
/// One turret's pivots in the model hierarchy (0: none) and its art angles.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TurretBones {
    pub angle_pivot: usize,
    pub pitch_pivot: usize,
    pub art_angle: f32,
    pub art_pitch: f32,
}
/// A condition state's TURRET_MAIN and TURRET_ALT bones (`m_turrets`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TurretPose(pub [Option<TurretBones>; 2]);
impl TurretPose {
    /// A state's turret bones on `model`; None without any.
    pub fn new(
        state: &rgenerals_sim::objects::ConditionModel,
        model: &rgenerals_assets::w3d::LoadedModel,
    ) -> Option<Self> {
        let pivot = |b: &Option<String>| {
            b.as_deref().map_or(0, |b| {
                rgenerals_assets::w3d::animation::bone_index(model, b)
            })
        };
        let bones = |turret: &rgenerals_sim::objects::DrawTurret| {
            let bones = TurretBones {
                angle_pivot: pivot(&turret.angle_bone),
                pitch_pivot: pivot(&turret.pitch_bone),
                art_angle: turret.art_angle,
                art_pitch: turret.art_pitch,
            };
            (bones.angle_pivot != 0 || bones.pitch_pivot != 0).then_some(bones)
        };
        let pose = Self([bones(&state.turret), bones(&state.alt_turret)]);
        pose.0.iter().any(Option::is_some).then_some(pose)
    }
    /// handleClientTurretPositioning's `Control_Bone` transforms for each turret's
    /// `getTurretRotAndPitch`: Rotate_Z(angle + art) on the turret and
    /// Rotate_Y(-(pitch + art)) on its pitch bone.
    pub fn controls(&self, aims: [(f32, f32); 2]) -> Vec<(usize, rgenerals_assets::w3d::Matrix)> {
        let mut out = vec![];
        for (bones, (angle, pitch)) in self.0.iter().zip(aims) {
            let Some(t) = bones else { continue };
            if t.angle_pivot != 0 {
                let (s, c) = (angle + t.art_angle).sin_cos();
                out.push((
                    t.angle_pivot,
                    [[c, -s, 0.0, 0.0], [s, c, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0]],
                ));
            }
            if t.pitch_pivot != 0 {
                let (s, c) = (-(pitch + t.art_pitch)).sin_cos();
                out.push((
                    t.pitch_pivot,
                    [[c, 0.0, s, 0.0], [0.0, 1.0, 0.0, 0.0], [-s, 0.0, c, 0.0]],
                ));
            }
        }
        out
    }
}
impl ModelAnim {
    pub fn new(
        clips: std::collections::BTreeMap<String, rgenerals_assets::w3d::animation::LoadedClip>,
        bind: rgenerals_assets::w3d::animation::Clip,
        turrets: Vec<Option<TurretPose>>,
    ) -> Self {
        Self {
            clips,
            bind,
            turrets,
            vertices: vec![],
            samples: vec![],
            keys: vec![],
        }
    }
}
/// The local player's shroud as a texture: one byte per partition cell, multiplied
/// into the terrain and read by the minimap.
#[derive(Clone)]
pub struct Fog {
    pub pixels: Vec<u8>,
    pub counts: [u32; 2],
    /// The largest boundary's cell grid: the texture keeps this size so a scripted
    /// border switch (MAP_SWITCH_BORDER) only changes which texels hold cells.
    capacity: [u32; 2],
    /// World low corner and 1 / cell size.
    pub lo: [f32; 2],
    pub inv: f32,
    /// W3DShroud's border level (`setBorderShroudLevel`).
    border: u8,
    /// GameData ShroudAlpha, FogAlpha and ClearAlpha, W3DDisplay::setShroudLevel's
    /// levels for shrouded, fogged and clear cells; `m_boderShroudLevel` starts at the
    /// shrouded one.
    pub levels: [u8; 3],
    revision: u32,
    tick: u32,
}
/// The level that leaves the terrain undarkened (no shroud grid, or revealed).
pub(crate) const FOG_CLEAR: u8 = 255;
impl Fog {
    /// The stock GameData's levels, unless it sets others.
    pub fn levels(catalog: &rgenerals_assets::data::Catalog) -> [u8; 3] {
        let level = |token, default| {
            (catalog.of_kind("GameData").flat_map(|b| &b.fields))
                .filter(|e| e.token == token)
                .last()
                .and_then(|e| crate::particles::reals(&e.value).first().copied())
                .map_or(default, |v| v.clamp(0.0, 255.0) as u8)
        };
        // W3DShroud::setShroudLevel raises every level to at least ShroudAlpha.
        let shrouded = level("ShroudAlpha", 0);
        [
            shrouded,
            level("FogAlpha", 127).max(shrouded),
            level("ClearAlpha", 255).max(shrouded),
        ]
    }
    /// W3DScene's foggedLightFrac: FogAlpha over ClearAlpha.
    pub fn fogged_light(&self) -> f32 {
        f32::from(self.levels[1]) / f32::from(self.levels[2].max(1))
    }
}
impl Default for Fog {
    fn default() -> Self {
        Self {
            pixels: vec![FOG_CLEAR],
            counts: [1, 1],
            capacity: [1, 1],
            lo: [0.0, 0.0],
            inv: 0.0,
            border: 0,
            levels: [0, 127, 255],
            revision: 0,
            tick: u32::MAX,
        }
    }
}
/// The structure the player is placing, drawn at the cursor (`InGameUI` build drawable).
pub struct Ghost<'a> {
    pub unit: &'a str,
    pub position: [f32; 3],
    pub angle: f32,
    pub legal: bool,
}
/// W3DBridgeBuffer's shared mesh and each bridge's index range and texture.
pub type Bridges = (
    rgenerals_scenario::bridge::Mesh,
    Vec<(
        std::ops::Range<u32>,
        Option<rgenerals_assets::texture::Image>,
    )>,
);
pub struct View {
    pub fog: Fog,
    /// Decoded textures of the particle templates (uploaded with the GPU view).
    pub particle_images: Vec<crate::particles::Image>,
    /// ScorchTextureClass's EXScorch01, with its stored mips.
    pub scorch_image: Option<rgenerals_assets::texture::Image>,
    /// The map's W3DTreeDraw trees and bushes.
    pub forest: crate::tree::Forest,
    pub props: crate::prop::Props,
    pub water: crate::water::Water,
    pub sky_box: Option<crate::water::SkyBox>,
    pub bridges: Bridges,
    /// Per ThingTemplate index: its SHADOW_DECAL shadow.
    pub decals: Vec<Option<crate::decal::Decal>>,
    /// Per ThingTemplate index: the terrain decal's default size and offset.
    pub terrain_decal_sizes: Vec<Option<([f32; 2], [f32; 2])>>,
    /// Decal shadow textures by lowercase name (no mips: FILTER_TYPE_NONE).
    pub decal_images: std::collections::HashMap<String, rgenerals_assets::texture::Image>,
    /// Per ThingTemplate index: its SHADOW_VOLUME caster.
    pub casters: Vec<Option<std::sync::Arc<crate::shadow::Caster>>>,
    /// Per animated static model: its shadow geometry, which follows each actor's
    /// pose (`static_models` order; the template caster supplies the length scale).
    pub slot_casters: Vec<Option<crate::shadow::Caster>>,
    /// TrackMarks textures by lowercase name.
    pub track_images: std::collections::HashMap<String, rgenerals_assets::texture::Image>,
    /// The map's roads and each road type's texture.
    pub roads: (
        crate::road::Roads,
        Vec<Option<rgenerals_assets::texture::Image>>,
    ),
    /// The local player's ghost objects.
    pub ghosts: crate::ghost::Memory,
    /// This frame's highlighted faction bibs (W3DBibBuffer): an illegal placement's
    /// and its blocker's corners, in game axes.
    pub bibs: Vec<[[f32; 3]; 4]>,
    /// Spectate: draw everything, whatever the local player sees (F toggles).
    pub reveal: bool,
    pub static_models: Vec<StaticModel>,
    pub art: crate::ui_art::Art,
    /// GameData's camera (`ControlBar::camera`); None keeps the game client's framing.
    pub stock_camera: Option<[f32; 3]>,
    /// The detail options' GlobalData settings the drawing follows.
    pub display: crate::display::Settings,
    pub house_colors: Vec<[f32; 3]>,
    /// The house color each model was made with (W3DModelDraw's m_hexColor at
    /// construction), kept for models without OkToChangeModelColor.
    house_locks: std::cell::RefCell<std::collections::HashMap<u32, [f32; 3]>>,
    /// Each model's behind-building role by unit key (its template's kinds).
    pub occlusion: std::collections::HashMap<String, u32>,
    /// The radar's terrain image and map extent (None until the scenario prepares it).
    pub radar: Option<crate::radar::Radar>,
    /// Water.ini's radar water color and the boundary the radar image was built for:
    /// a scripted border switch (`ScriptActions::doBorderSwitch`) rebuilds it.
    pub radar_water: [i32; 3],
    pub radar_boundary: usize,
    /// The REFRESH_RADAR count the radar image was built at.
    radar_refreshes: u32,
    /// Each terrain bridge's working state the radar image last saw, and the logic
    /// frame of a bridge's queued refresh (`Radar::queueTerrainRefresh`).
    pub radar_bridges: Vec<bool>,
    radar_queued: Option<u32>,
    /// `art` changed since the renderer last uploaded it.
    pub art_dirty: bool,
    /// Templates drawn with the shared (animated) model; None draws every actor.
    pub(crate) primary_units: Option<Vec<String>>,
    terrain_identity: Option<u32>,
    /// The core height samples `plan` was last sampled from.
    heights: Vec<u8>,
    /// The revision before the last and the vertices it changed (None: all).
    terrain_dirty: Option<(u32, Vec<std::ops::Range<usize>>)>,
    /// The terrain identity and construction-site count the classification shows.
    classified: Option<(u32, usize)>,
    terrain_revision: u32,
    /// Each object's last shadow volume and what it was extruded from.
    shadow_cache: std::cell::RefCell<std::collections::HashMap<u32, CachedVolume>>,
    /// A model slot's base-pose bone transform by name (None when absent).
    bones: std::cell::RefCell<
        std::collections::HashMap<(usize, String), Option<rgenerals_assets::w3d::Matrix>>,
    >,
    slot_names: std::cell::RefCell<Option<(usize, std::sync::Arc<SlotNames>)>>,
    pub plan: Plan,
    pub map: LoadedMap,
    standard_lights: Vec<crate::light::Point>,
    pub model: Option<LoadedModel>,
    pub model_plan: Option<crate::model::Plan>,
    pub camera: Camera,
    /// Draw the pathfinder classification (G toggles; refreshed while shown).
    pub show_grid: bool,
    /// InGameUI::isInWaypointMode (MSG_META_BEGIN_WAYPOINTS: Alt held).
    pub waypoint_mode: bool,
    /// The RallyPointMarker loop's length in logic frames (its posed static models).
    pub rally_frames: u32,
    pub primary_anim: Option<ModelAnim>,
    pub actor_poses: Vec<crate::rifle::PoseReport>,
    pub actor_vertices: Vec<crate::model::Vertex>,
    /// Per unanimated slot drawing ghosts: its leading bind-pose copies, then the
    /// vertices (those copies, the frozen draws and the bind pose).
    frozen_vertices: std::collections::BTreeMap<usize, (usize, Vec<crate::model::Vertex>)>,
    /// The ghost revision and whether ghosts drew when the frozen regions were last
    /// written: while both hold, a region of the right length needs no comparison.
    frozen_ghosts: Option<(u64, bool)>,
    /// Per static model, the epoch its pose vertices last changed in.
    pose_revisions: Vec<u64>,
    /// Per animated static model, the epoch each actor's pose region last changed in;
    /// empty after a change to the whole buffer (then all of it is compared).
    pose_regions: Vec<Vec<u64>>,
    pose_epoch: u64,
    /// The instances `update_actor_poses` computed, without the placement ghost; the
    /// frame reuses them instead of computing them twice.
    posed: Option<(Vec<Instance>, Vec<Vec<Instance>>)>,
    /// `update_actor_poses` phases for the frame log.
    pub laps: crate::perf::Laps,
    pub inspect: bool,
}
impl View {
    pub fn new(map: LoadedMap, model: Option<LoadedModel>) -> Self {
        let camera = Camera::new(&map.terrain);
        let plan = prepare(&map.terrain, map.terrain_texture.as_ref());
        let mut view = Self {
            standard_lights: crate::light::map_lights(&map.terrain),
            fog: Fog::default(),
            particle_images: vec![],
            scorch_image: None,
            forest: Default::default(),
            props: Default::default(),
            water: Default::default(),
            sky_box: None,
            bridges: Default::default(),
            roads: Default::default(),
            track_images: Default::default(),
            decals: vec![],
            terrain_decal_sizes: vec![],
            decal_images: Default::default(),
            bibs: vec![],
            casters: vec![],
            slot_casters: vec![],
            ghosts: Default::default(),
            reveal: false,
            static_models: vec![],
            art: Default::default(),
            radar: None,
            radar_water: [140, 140, 255],
            radar_boundary: 0,
            radar_refreshes: 0,
            radar_bridges: vec![],
            radar_queued: None,
            art_dirty: false,
            stock_camera: None,
            display: Default::default(),
            house_colors: vec![],
            house_locks: Default::default(),
            occlusion: Default::default(),
            primary_units: None,
            terrain_identity: None,
            heights: vec![],
            terrain_dirty: None,
            classified: None,
            terrain_revision: 0,
            shadow_cache: Default::default(),
            bones: Default::default(),
            slot_names: Default::default(),
            plan,
            model_plan: model.as_ref().map(crate::model::prepare),
            map,
            camera,
            model,
            show_grid: false,
            waypoint_mode: false,
            rally_frames: 0,
            primary_anim: None,
            actor_poses: vec![],
            actor_vertices: vec![],
            frozen_vertices: Default::default(),
            frozen_ghosts: None,
            pose_revisions: vec![],
            pose_regions: vec![],
            pose_epoch: 0,
            posed: None,
            laps: Default::default(),
            inspect: false,
        };
        view.reset_camera();
        view
    }
    pub fn enable_pathfind_grid(&mut self) -> Result<(), rgenerals_assets::Error> {
        let grid = rgenerals_scenario::pathfinding::from_map(&self.map.terrain, 0)?;
        let map = &self.map.terrain;
        for y in 0..map.height - 1 {
            for x in 0..map.width - 1 {
                let code = grid
                    .cell(x as i32 - map.border as i32, y as i32 - map.border as i32)
                    .map_or(-1.0, f32::from);
                let first = ((y * (map.width - 1) + x) * 4) as usize;
                for vertex in &mut self.plan.vertices[first..first + 4] {
                    vertex.classification = code;
                }
            }
        }
        self.plan.pathfind_grid = Some(grid.summary());
        Ok(())
    }

    /// Paint the world pathfinder's footprint cells (classification at load).
    pub fn show_obstacles(&mut self, cells: &[([i32; 2], u32, u8)]) {
        let map = &self.map.terrain;
        for &([x, y], _, state) in cells {
            let (vx, vy) = (x + map.border as i32, y + map.border as i32);
            if vx < 0 || vy < 0 || vx >= map.width as i32 - 1 || vy >= map.height as i32 - 1 {
                continue;
            }
            let first = ((vy as u32 * (map.width - 1) + vx as u32) * 4) as usize;
            for vertex in &mut self.plan.vertices[first..first + 4] {
                vertex.classification = f32::from(state);
            }
        }
    }
    /// Refresh the fog texture from the core's shroud (every few ticks: looks persist
    /// for many frames and the whole cell grid is uploaded).
    /// Without a shroud or local player the partition's cells stay clear, so the map
    /// border still darkens.
    pub fn update_fog(&mut self, player: &crate::playback::Playback) {
        let core = player.world.core();
        let shroud = core.shroud().zip(player.local);
        let Some((counts, lo, inv)) = shroud
            .map(|(s, _)| s.grid())
            .or_else(|| core.partition().map(|p| p.grid()))
        else {
            return;
        };
        let tick = player.world.tick();
        if self.fog.tick != u32::MAX && tick.abs_diff(self.fog.tick) < 8 {
            return;
        }
        let levels = self.fog.levels;
        let mut pixels = Vec::with_capacity((counts[0] * counts[1]) as usize);
        for y in 0..counts[1] {
            for x in 0..counts[0] {
                pixels.push(match shroud.filter(|_| !self.reveal) {
                    None => FOG_CLEAR,
                    Some((shroud, local)) => match shroud.status(local, [x, y]) {
                        rgenerals_sim::shroud::Status::Clear => levels[2],
                        rgenerals_sim::shroud::Status::Fogged => levels[1],
                        rgenerals_sim::shroud::Status::Shrouded => levels[0],
                    },
                });
            }
        }
        let capacity = core.terrain().map_or([0, 0], |t| {
            let hi = t.info().maximum_pathfind_extent.hi;
            [0, 1].map(|i| ((hi[i] - lo[i]) * inv).ceil().max(0.0) as u32)
        });
        // DISABLE_BORDER_SHROUD: the border at GameData ClearAlpha.
        let border = (core.script_engine()).and_then(|e| e.presentation.border_shroud);
        self.fog = Fog {
            pixels,
            counts: [counts[0] as u32, counts[1] as u32],
            capacity,
            lo,
            inv,
            border: if border == Some(false) {
                levels[2]
            } else {
                levels[0]
            },
            levels,
            revision: self.fog.revision.wrapping_add(1),
            tick,
        };
    }
    /// Refresh the ghost objects' statuses and snapshots for the local player.
    fn update_ghosts(&mut self, player: &crate::playback::Playback) {
        let core = player.world.core();
        self.house_locks
            .get_mut()
            .retain(|id, _| core.object(*id).is_some());
        let actors: std::collections::HashMap<u32, (usize, crate::presentation::ActorView)> =
            crate::presentation::actors(player)
                .into_iter()
                .enumerate()
                .map(|(i, a)| (a.id, (i, a)))
                .collect();
        let mut ghosts = std::mem::take(&mut self.ghosts);
        ghosts.update(core, player.local, |o| {
            let mut snapshot = actors
                .get(&o.actor.id)
                .and_then(|(i, a)| self.inputs(player, a, *i, o))
                .unwrap_or_else(|| crate::ghost::Snapshot {
                    draws: vec![],
                    key: model_key(player, o),
                    position: o.position,
                    transform: rgenerals_sim::matrix::IDENTITY,
                    health: o.actor.health,
                    max_health: 1.0,
                    sink: 0.0,
                    color: [1.0; 3],
                    house: self.object_house(player, o),
                });
            snapshot.draws = self.capture_draws(player, o, &snapshot);
            snapshot
        });
        self.ghosts = ghosts;
    }
    /// W3DDependencyModelDraw: the container drawing a non-enclosed rider whose draw
    /// module names AttachToBoneInContainer, and the rider's drawn transform there:
    /// the container's drawn transform times its bone (the base pose's), or, when
    /// `Get_Bone_Index` finds no such bone, the container's logic transform
    /// (`getTransformMatrix`, without its physics xform). The stock Spectre's CHASIS
    /// is not a bone of AVSGunship, so its cannon takes the ship's logic transform.
    pub fn attached(
        &self,
        player: &crate::playback::Playback,
        o: &rgenerals_sim::objects::Object,
    ) -> Option<(u32, [f32; 3], rgenerals_sim::matrix::Matrix)> {
        let core = player.world.core();
        let bone = player.templates[o.template]
            .draw
            .as_ref()?
            .attach_bone
            .as_ref()?;
        let carrier = core.contained_by(o.actor.id)?;
        if core.enclosed(o.actor.id) {
            return None;
        }
        let c = core.object(carrier)?;
        let logic = core
            .object_transform(carrier)
            .unwrap_or(rgenerals_sim::matrix::IDENTITY);
        let slot = self.slot_names().0.get(&model_key(player, c)).copied();
        let pivot = slot.and_then(|slot| {
            *self
                .bones
                .borrow_mut()
                .entry((slot, bone.to_ascii_lowercase()))
                .or_insert_with(|| {
                    use rgenerals_assets::w3d::animation as anim;
                    let model = &self.static_models[slot].model;
                    let tree = anim::hierarchy(model).ok()?;
                    let index = tree
                        .pivots
                        .iter()
                        .position(|p| p.name.eq_ignore_ascii_case(bone))?;
                    let clip = anim::bind_clip(model).ok()?;
                    anim::transforms(&clip, tree, 0.0)
                        .ok()?
                        .1
                        .get(index)
                        .copied()
                })
        });
        let m = match pivot {
            Some(pivot) => {
                // The render object's transform: the physics xform and instance Z.
                let mut m = player.sway.apply(carrier, logic);
                let lift = c.conditions.instance_z;
                let p: [f32; 3] = std::array::from_fn(|i| c.position[i] + m.0[i][2] * lift);
                crate::particles::set_translation(&mut m, p);
                rgenerals_sim::matrix::Matrix(rgenerals_assets::w3d::multiply(m.0, pivot))
            }
            None => {
                let mut m = logic;
                crate::particles::set_translation(&mut m, c.position);
                m
            }
        };
        let at = [m.0[0][3], m.0[1][3], m.0[2][3]];
        Some((carrier, at, m))
    }
    /// An actor's presentation inputs, which a ghost freezes.
    /// W3DModelDraw's m_hexColor: the object's indicator color (a script's custom
    /// color, else its apparent owner's, at night the night colors) when the model
    /// is made; `replaceIndicatorColor` follows later changes only with
    /// OkToChangeModelColor.
    pub(crate) fn object_house(
        &self,
        player: &crate::playback::Playback,
        o: &rgenerals_sim::objects::Object,
    ) -> [f32; 3] {
        let current = match o.custom_color {
            Some(c) => [16, 8, 0].map(|s| ((c >> s) & 0xff) as f32 / 255.0),
            None => crate::presentation::model_house(
                player,
                crate::presentation::apparent_owner(player, o),
                self.night(),
            ),
        };
        let ok = player.world.core().templates()[o.template]
            .draw
            .as_ref()
            .is_some_and(|d| d.ok_to_change_color);
        let mut locks = self.house_locks.borrow_mut();
        if ok {
            locks.remove(&o.actor.id);
            return current;
        }
        *locks.entry(o.actor.id).or_insert(current)
    }
    fn inputs(
        &self,
        player: &crate::playback::Playback,
        actor: &crate::presentation::ActorView,
        i: usize,
        o: &rgenerals_sim::objects::Object,
    ) -> Option<crate::ghost::Snapshot> {
        // Drawable::setDrawableHidden (and hideBeacon's).
        if o.conditions.hidden || player.beacons.hidden.contains(&o.actor.id) {
            return None;
        }
        let core = player.world.core();
        let transform = core
            .structure_death_transform(actor.id)
            .or_else(|| core.object_transform(actor.id))
            .unwrap_or(rgenerals_sim::matrix::IDENTITY);
        // Drawable::setInstanceMatrix: a local Z translation after the object transform.
        let lift = o.conditions.instance_z;
        actor.position?;
        // NeutronMissileUpdate's launch jitter along the missile's Y and Z axes.
        let [jy, jz] = core
            .neutron_missile(actor.id)
            .map_or([0.0; 2], |m| m.jitter);
        let p = std::array::from_fn(|i| {
            transform.0[i][3] + transform.0[i][2] * (lift + jz) + transform.0[i][1] * jy
        });
        let sink = self.construction_sink(player, actor.id, &model_key(player, o));
        let color = if actor.health == 0.0 {
            crate::presentation::color(actor, i)
        } else {
            [1.0; 3]
        };
        let (p, transform) = match self.attached(player, o) {
            Some((_, at, m)) => (at, m),
            None => (p, player.sway.apply(actor.id, transform)),
        };
        Some(crate::ghost::Snapshot {
            draws: vec![],
            key: model_key(player, o),
            position: p,
            transform,
            health: actor.health,
            max_health: player.world.max_health(actor.id),
            sink,
            color,
            house: self.object_house(player, o),
        })
    }
    /// A saved ghost memory with each draw re-created in its model's bind pose.
    pub fn loaded_ghosts(&self, saved: crate::ghost::Memory) -> crate::ghost::Memory {
        saved.loaded(|slot, hidden| {
            let mut vertices = match slot {
                None => self.model_plan.as_ref()?.vertices.clone(),
                Some(s) => self.static_models.get(s)?.plan.vertices.clone(),
            };
            crate::model::apply_visibility(&mut vertices, hidden);
            Some(vertices)
        })
    }
    /// Clone the active render objects, including unlimited sub-object visibility.
    fn capture_draws(
        &self,
        player: &crate::playback::Playback,
        o: &rgenerals_sim::objects::Object,
        snapshot: &crate::ghost::Snapshot,
    ) -> Vec<FrozenDraw> {
        let core = player.world.core();
        if core.missile(o.actor.id).is_some_and(|m| m.hidden)
            || (core.enclosed(o.actor.id) && !core.parachuting(o.actor.id))
            || core.parachute_closed(o.actor.id)
        {
            return vec![];
        }
        let mut draws = vec![];
        let prefix = format!("{}:", snapshot.key);
        for (key, binding) in player
            .model_states
            .iter()
            .filter(|(key, _)| key == &snapshot.key || key.starts_with(&prefix))
        {
            let Some((region, track)) = binding
                .tracks
                .iter()
                .enumerate()
                .find(|(_, t)| t.id == o.actor.id)
            else {
                continue;
            };
            let Some(state) = binding.state(track) else {
                continue;
            };
            if state.model.is_empty() || state.model.eq_ignore_ascii_case("None") {
                continue;
            }
            let primary = key == &snapshot.key
                && self
                    .primary_units
                    .as_ref()
                    .is_none_or(|units| units.contains(key))
                && self
                    .model
                    .as_ref()
                    .is_some_and(|m| m.name.eq_ignore_ascii_case(&state.model));
            let model_key = if state.model.eq_ignore_ascii_case(&binding.draw.model) {
                key.clone()
            } else {
                condition_key(key, &state.model)
            };
            let slot = self.static_models.iter().position(|m| m.unit == model_key);
            let (model, mut vertices) = if primary {
                let (Some(model), Some(plan)) = (&self.model, &self.model_plan) else {
                    continue;
                };
                let region = self.actor_poses.iter().position(|p| p.id == o.actor.id);
                let vertices = region
                    .and_then(|i| {
                        self.actor_vertices
                            .get(i * plan.vertices.len()..(i + 1) * plan.vertices.len())
                    })
                    .unwrap_or(&plan.vertices)
                    .to_vec();
                (model, vertices)
            } else if let Some(slot) = slot {
                let m = &self.static_models[slot];
                let n = m.plan.vertices.len();
                let vertices = m
                    .anim
                    .as_ref()
                    .and_then(|a| a.vertices.get(region * n..(region + 1) * n))
                    .unwrap_or(&m.plan.vertices)
                    .to_vec();
                (&m.model, vertices)
            } else {
                continue;
            };
            let mut hidden = hidden_meshes(model, track.visibility());
            headlights(model, &mut hidden, self.night());
            // W3DGhostObject::disableUVAnimations suppresses muzzle flashes in clones.
            for (mesh, hidden) in model.meshes.iter().zip(&mut hidden) {
                *hidden |= mesh.name.contains("MUZZLEFX");
            }
            crate::model::apply_visibility(&mut vertices, &hidden);
            let p = snapshot.position;
            draws.push(FrozenDraw {
                hidden,
                slot: if primary { None } else { slot },
                instance: Instance {
                    position: [
                        p[0],
                        FOOT + p[2] - self.construction_sink(player, o.actor.id, key),
                        p[1],
                    ],
                    rotation: view_rotation(snapshot.transform),
                    color: snapshot.color,
                    effect_visible: 0.0,
                    house: snapshot.house,
                    hidden: 0,
                    params: [1.0, 0.0, 0.0, -1.0],
                    environment: [[0.0; 4]; 13],
                    look: [0.0; 4],
                    occlusion: [0; 4],
                },
                vertices,
            });
        }
        draws
    }
    /// Keep live actor indices stable; append frozen regions before the placement pose.
    fn upload_frozen_poses(&mut self, player: &crate::playback::Playback) {
        let mut primary = vec![];
        let mut extras: std::collections::BTreeMap<usize, Vec<&FrozenDraw>> = Default::default();
        let ghosts = (
            self.ghosts.revision(),
            !self.reveal && player.local.is_some(),
        );
        let same_ghosts = self.frozen_ghosts == Some(ghosts);
        self.frozen_ghosts = Some(ghosts);
        if ghosts.1 {
            for draw in self.ghosts.snapshots().flat_map(|s| &s.draws) {
                match draw.slot {
                    None => primary.push(draw),
                    Some(slot) => extras.entry(slot).or_default().push(draw),
                }
            }
        }
        for &slot in self.frozen_vertices.keys() {
            extras.entry(slot).or_default();
        }
        // Animated slots whose tail still holds last frame's frozen regions.
        for (slot, m) in self.static_models.iter().enumerate() {
            if let Some(anim) = &m.anim
                && anim.vertices.len() != (anim.keys.len() + 1) * m.plan.vertices.len()
            {
                extras.entry(slot).or_default();
            }
        }
        // frame_instances places the ghost and lights these once per frame.
        let (instances, extra_instances) = self.unplaced_instances(player, &mut vec![]);
        let counts: Vec<usize> = extra_instances.iter().map(Vec::len).collect();
        let primary_count = instances.len();
        self.posed = Some((instances, extra_instances));
        if self.primary_anim.is_none() {
            self.actor_vertices.clear();
            if let Some(plan) = &self.model_plan {
                self.actor_vertices.extend(
                    (0..primary_count - primary.len()).flat_map(|_| plan.vertices.iter().copied()),
                );
            }
        }
        for draw in primary {
            self.actor_vertices.extend_from_slice(&draw.vertices);
        }
        // A slot's pose revision changes only when its frozen tail does, so an
        // unchanged ghost is neither rebuilt nor compared again for upload.
        for (slot, draws) in extras {
            let m = &mut self.static_models[slot];
            let bind = &m.plan.vertices;
            let length = |start: usize| {
                start + draws.iter().map(|d| d.vertices.len()).sum::<usize>() + bind.len()
            };
            let changed = if let Some(anim) = &mut m.anim {
                let start = anim.keys.len() * bind.len();
                let changed = if same_ghosts {
                    anim.vertices.len() != length(start)
                } else {
                    !frozen_tail_matches(&anim.vertices, start, &draws, bind)
                };
                if changed {
                    anim.vertices.truncate(start);
                    for draw in draws {
                        anim.vertices.extend_from_slice(&draw.vertices);
                    }
                    anim.vertices.extend_from_slice(bind);
                }
                changed
            } else {
                let head = counts[slot] - draws.len();
                let (copies, vertices) = self.frozen_vertices.entry(slot).or_default();
                let changed = *copies != head
                    || if same_ghosts {
                        vertices.len() != length(head * bind.len())
                    } else {
                        !frozen_tail_matches(vertices, head * bind.len(), &draws, bind)
                    };
                if changed {
                    *copies = head;
                    vertices.clear();
                    for _ in 0..head {
                        vertices.extend_from_slice(bind);
                    }
                    for draw in draws {
                        vertices.extend_from_slice(&draw.vertices);
                    }
                    vertices.extend_from_slice(bind);
                }
                changed
            };
            if changed {
                self.pose_revisions[slot] = self.pose_epoch;
                self.pose_regions[slot].clear();
            }
        }
    }
    /// W3DModelDraw::adjustTransformMtx applies sinking only for the matched
    /// state's ADJUST_HEIGHT_BY_CONSTRUCTION_PERCENT flag and a nonnegative percent.
    fn construction_sink(&self, player: &crate::playback::Playback, id: u32, key: &str) -> f32 {
        let core = player.world.core();
        let percent = core.construction_percent(id);
        let adjust = player
            .binding(key)
            .and_then(|b| {
                b.tracks
                    .iter()
                    .find(|t| t.id == id)
                    .and_then(|t| b.state(t))
            })
            .is_some_and(|s| {
                s.animation_flags
                    .iter()
                    .any(|f| f == "ADJUST_HEIGHT_BY_CONSTRUCTION_PERCENT")
            });
        if !adjust || percent < 0.0 {
            return 0.0;
        }
        let height = core.object_height(id).unwrap_or(0.0);
        height - height * percent / 100.0
    }
    /// The matched model slot and whether it owns per-actor pose regions.
    fn slot(
        &self,
        index: &std::collections::HashMap<String, usize>,
        key: &str,
        draw: Option<&rgenerals_sim::objects::DrawData>,
        flags: &[&str],
    ) -> (Option<usize>, bool) {
        let base = index.get(key).copied();
        if draw
            .and_then(|d| condition_state(d, flags))
            .is_some_and(|s| s.model.is_empty())
        {
            return (None, false);
        }
        let slot = draw
            .and_then(|d| condition_model(d, flags).filter(|m| !m.eq_ignore_ascii_case(&d.model)))
            .and_then(|m| index.get(condition_key(key, m).as_str()).copied())
            .or(base);
        (
            slot,
            slot.is_some_and(|s| self.static_models[s].anim.is_some()),
        )
    }
    /// The model condition flags this game client derives for a drawn object: the body damage
    /// state (`Drawable::setBodyDamageState`), NIGHT and SNOW for the map, the
    /// modules' conditions (`World::model_flags`) and the weapon set flags' model
    /// conditions.
    fn flags(
        &self,
        core: &rgenerals_sim::objects::World,
        health: f32,
        max_health: f32,
        modules: &[&'static str],
        weapon_set_flags: u32,
    ) -> Vec<&'static str> {
        use rgenerals_sim::objects::body::BodyDamage;
        let mut flags = vec![];
        match core.damage_state_at(health, max_health.max(1.0)) {
            BodyDamage::Pristine => {}
            BodyDamage::Damaged => flags.push("DAMAGED"),
            BodyDamage::ReallyDamaged => flags.push("REALLYDAMAGED"),
            BodyDamage::Rubble => flags.push("RUBBLE"),
        }
        if self.night() {
            flags.push("NIGHT");
        }
        if self.snow() {
            flags.push("SNOW");
        }
        flags.extend(modules);
        // Object::setWeaponSetFlag mirrors each flag into the drawable.
        flags.extend(rgenerals_sim::weapon_set::model_conditions(
            weapon_set_flags,
        ));
        flags
    }
    /// GlobalData m_timeOfDay is NIGHT (the map's lighting).
    pub fn night(&self) -> bool {
        self.map
            .terrain
            .world
            .lighting
            .as_ref()
            .is_some_and(|l| l.time_of_day == 4)
    }
    /// GlobalData m_weather is SNOWY: WorldHeightMap reads the map's `weather`.
    pub fn snow(&self) -> bool {
        let info = self.map.terrain.world.info.as_ref();
        info.and_then(|i| i.int("weather")) == Some(1)
    }
    /// The next tick refreshes the fog even if the world is paused (F key, restart).
    pub fn invalidate_fog(&mut self) {
        self.fog.tick = u32::MAX;
    }
    /// Whether the terrain vertices equal a full resample of the core terrain.
    #[cfg(test)]
    pub fn terrain_resampled(&self, player: &crate::playback::Playback) -> bool {
        let terrain = player.world.core().terrain().unwrap();
        self.plan.vertices.iter().all(|v| {
            let sample = terrain.sample(v.position[0], v.position[2]).unwrap();
            v.position[1].to_bits() == sample.height.to_bits()
                && v.normal == [sample.normal[0], sample.normal[2], sample.normal[1]]
        })
    }
    #[cfg(test)]
    pub fn terrain_vertices(&self) -> &[u8] {
        bytemuck::cast_slice(&self.plan.vertices)
    }
    /// Overwrites every live static pose region with an unposed sentinel and forgets
    /// its sample, so the next `update_actor_poses` must resample whatever is drawn.
    #[cfg(test)]
    pub fn forget_poses(&mut self) {
        self.pose_epoch += 1;
        for (slot, m) in self.static_models.iter_mut().enumerate() {
            let Some(anim) = &mut m.anim else { continue };
            let live = anim.keys.len() * m.plan.vertices.len();
            crate::model::unpose(&mut anim.vertices[..live]);
            anim.keys.fill(None);
            self.pose_revisions[slot] = self.pose_epoch;
            self.pose_regions[slot].clear();
        }
    }
    /// `ScriptActions::doBorderSwitch` after `TerrainLogic::setActiveBoundary`:
    /// `Radar::newMap` rebuilds the radar terrain over the new extent, and the camera
    /// constrains to the new border. REFRESH_RADAR (`Radar::refreshTerrain`) rebuilds
    /// the terrain image with the logic's current water.
    fn follow_border(&mut self, player: &crate::playback::Playback) {
        let core = player.world.core();
        let boundary = core.terrain().map_or(0, |t| t.info().active_boundary);
        let refreshes = core.radar_refreshes();
        // BridgeBehavior::onBodyDamageStateChange queues a refresh when a bridge
        // turns to or from rubble; Radar::update refreshes once it is three seconds old.
        let bridges = core.working_bridges();
        let now = player.world.tick();
        if bridges != self.radar_bridges {
            self.radar_bridges = bridges;
            self.radar_queued = Some(now);
        }
        let queued = self
            .radar_queued
            .is_some_and(|q| now.saturating_sub(q) > crate::radar::REFRESH_DELAY);
        if boundary == self.radar_boundary && refreshes == self.radar_refreshes && !queued {
            return;
        }
        self.radar_queued = None;
        if boundary != self.radar_boundary {
            self.camera.set_terrain(core.terrain_arc());
        }
        (self.radar_boundary, self.radar_refreshes) = (boundary, refreshes);
        let Some(radar) = self.radar.as_mut() else {
            return;
        };
        let water = core.pathfinder().map(|p| p.water());
        let bridges = crate::radar::working_bridges(core, &player.control_bar.radar_bridges);
        match crate::radar::Radar::new(&self.map, boundary, self.radar_water, water, &bridges) {
            Ok(new) => *radar = new,
            Err(e) => crate::report!("radar terrain: {e}"),
        }
        self.art.write(crate::radar::IMAGE, &radar.rgba);
        self.art_dirty = true;
    }
    pub fn update_actor_poses(
        &mut self,
        player: &crate::playback::Playback,
    ) -> rgenerals_assets::Result<()> {
        self.laps.start();
        self.pose_epoch += 1;
        self.pose_revisions
            .resize(self.static_models.len(), self.pose_epoch);
        self.pose_regions
            .resize_with(self.static_models.len(), Vec::new);
        self.update_fog(player);
        self.follow_border(player);
        self.laps.lap("fog");
        let core = player.world.core();
        if core.construction_report().is_some() {
            let terrain = core.terrain().unwrap();
            let sites = core.construction_report().unwrap().sites.len();
            if self.terrain_identity != Some(terrain.identity()) {
                // A placement flattens a footprint: resample only the cell rows near
                // changed height samples (heights and normals read neighbours) and
                // the extra blend layers after the grid.
                let map = &self.map.terrain;
                let (w, h) = (map.width as usize, map.height as usize);
                let grid = (w - 1) * (h - 1) * 4;
                let partial = self.heights.len() == terrain.samples().len()
                    && self.heights.len() == w * h
                    && self.plan.vertices.len() >= grid;
                let rows = if partial {
                    let changed: Vec<usize> = (0..h)
                        .filter(|&y| {
                            let row = y * w..(y + 1) * w;
                            self.heights[row.clone()] != terrain.samples()[row]
                        })
                        .collect();
                    match (changed.first(), changed.last()) {
                        (Some(&a), Some(&b)) => a.saturating_sub(3)..(b + 3).min(h - 1),
                        _ => 0..0,
                    }
                } else {
                    0..h - 1
                };
                // Cliff UVs and diagonals follow the new heights, as updateBlock does.
                if let (Some(blend), Some(atlas)) = (&map.blend, &self.map.terrain_texture)
                    && terrain.samples().len() == w * h
                {
                    let relief = rgenerals_assets::map::tiles::Relief {
                        samples: terrain.samples(),
                        width: w,
                        adjust_cliffs: atlas.adjust_cliffs,
                    };
                    self.plan.retexture(blend, relief, rows.clone());
                }
                let ranges = if partial {
                    vec![
                        rows.start * (w - 1) * 4..rows.end * (w - 1) * 4,
                        grid..self.plan.vertices.len(),
                    ]
                } else {
                    vec![std::ops::Range {
                        start: 0,
                        end: self.plan.vertices.len(),
                    }]
                };
                for range in &ranges {
                    for v in &mut self.plan.vertices[range.clone()] {
                        let sample = terrain
                            .sample(v.position[0], v.position[2])
                            .map_err(rgenerals_assets::Error)?;
                        v.position[1] = sample.height;
                        v.normal = [sample.normal[0], sample.normal[2], sample.normal[1]];
                        v.local_light = crate::light::terrain_light(
                            &self.standard_lights,
                            v.position,
                            v.normal,
                        );
                    }
                }
                self.heights = terrain.samples().to_vec();
                self.terrain_identity = Some(terrain.identity());
                self.terrain_dirty = partial.then_some((self.terrain_revision, ranges));
                self.terrain_revision = self.terrain_revision.wrapping_add(1);
            }
            // The classification is drawn only by the G overlay; rebuilding it on
            // every placement stalled a frame.
            let classes = (terrain.identity(), sites);
            if self.show_grid && self.classified != Some(classes) {
                self.enable_pathfind_grid()?;
                if let Some(f) = core.pathfinder() {
                    self.show_obstacles(&f.obstacles());
                }
                self.classified = Some(classes);
                self.terrain_dirty = None;
                self.terrain_revision = self.terrain_revision.wrapping_add(1);
            }
        }
        self.laps.lap("terrain");
        for (slot, m) in self.static_models.iter_mut().enumerate() {
            let Some(anim) = &mut m.anim else { continue };
            let base = m.unit.split(":@").next().unwrap_or(&m.unit);
            let Some(binding) = player.binding(base) else {
                continue;
            };
            let count = binding.tracks.len();
            let vertices = m.plan.vertices.len();
            // One region per bound actor, then the fogged ghosts' frozen regions
            // and a last bind-pose region for the placement ghost, which follow the
            // actors' instances (`upload_frozen_poses` keeps that tail).
            if anim.keys.len() != count || anim.vertices.len() < (count + 1) * vertices {
                anim.vertices = (0..=count)
                    .flat_map(|_| m.plan.vertices.iter().copied())
                    .collect();
                anim.samples.resize_with(count, Default::default);
                anim.keys = vec![None; count];
                self.pose_revisions[slot] = self.pose_epoch;
                self.pose_regions[slot].clear();
            }
            let core = player.world.core();
            for (index, track) in binding.tracks.iter().enumerate() {
                // An actor draws only the model its condition state selects; its
                // regions in the other variants stay hidden, so they keep their last
                // pose and key until it selects them again.
                if binding
                    .state(track)
                    .is_some_and(|s| !selects(&m.unit, base, &binding.draw.model, &s.model))
                {
                    continue;
                }
                // AIUpdateInterface::getTurretRotAndPitch.
                let ai = core.object(track.id).and_then(|o| o.ai());
                let aims = ai.map_or([(0.0, 0.0); 2], |a| a.turret_aims());
                let key = PoseKey::new(track, aims);
                if anim.keys[index] == Some(key) {
                    continue;
                }
                let clip = binding
                    .clip(track)
                    .and_then(|name| anim.clips.get(name))
                    .map_or(&anim.bind, |c| &c.clip);
                let mut controls = track
                    .current
                    .and_then(|i| anim.turrets.get(i).copied().flatten())
                    .map(|t| t.controls(aims))
                    .unwrap_or_default();
                if let Some(barrels) = binding.barrels(track, &m.model) {
                    controls.extend(track.recoil_controls(&barrels));
                }
                controls.extend(track.vehicle_controls(&binding.draw.vehicle, &m.model));
                let (workspace, pose) = &mut anim.samples[index];
                rgenerals_assets::w3d::animation::sample_controlled_into(
                    &m.model,
                    clip,
                    track.frame,
                    &controls,
                    workspace,
                    pose,
                )?;
                let region = &mut anim.vertices[index * vertices..(index + 1) * vertices];
                crate::model::write_pose(region, pose);
                if let Some(state) = binding.state(track) {
                    track.scroll_treads(binding.treads(&state.model), region, &m.plan.vertices);
                }
                self.pose_revisions[slot] = self.pose_epoch;
                let regions = &mut self.pose_regions[slot];
                regions.resize(anim.vertices.len().div_ceil(vertices), self.pose_epoch);
                regions[index] = self.pose_epoch;
                crate::model::apply_visibility(
                    &mut anim.vertices[index * vertices..(index + 1) * vertices],
                    &effect_visibility(&m.model, binding, track),
                );
                anim.keys[index] = Some(key);
            }
        }
        self.laps.lap("static poses");
        if let (Some(anim), Some(model), Some(plan)) =
            (&mut self.primary_anim, &self.model, &self.model_plan)
        {
            let tracks: Vec<_> = player
                .world
                .actors()
                .iter()
                .filter_map(|actor| {
                    let o = core.object(actor.id)?;
                    let unit = &player.templates[o.template].name;
                    if !crate::presentation::presented(core, actor)
                        || !self
                            .primary_units
                            .as_ref()
                            .is_none_or(|units| units.contains(unit))
                    {
                        return None;
                    }
                    let binding = player.binding(unit)?;
                    binding
                        .tracks
                        .iter()
                        .find(|t| t.id == actor.id)
                        .map(|t| (binding, t))
                })
                .collect();
            let count = tracks.len();
            let vertices = plan.vertices.len();
            self.actor_vertices.truncate(count * vertices);
            if anim.keys.len() != count || self.actor_vertices.len() != count * vertices {
                self.actor_vertices = (0..count)
                    .flat_map(|_| plan.vertices.iter().copied())
                    .collect();
                anim.samples.resize_with(count, Default::default);
                anim.keys = vec![None; count];
                self.actor_poses
                    .resize_with(count, || crate::rifle::PoseReport {
                        id: 0,
                        clip: String::new(),
                        firing: false,
                        requested_frame: 0.0,
                        sampled_frame: 0,
                        vertex_offset: 0,
                    });
            }
            for (index, (binding, track)) in tracks.into_iter().enumerate() {
                let ai = core.object(track.id).and_then(|o| o.ai());
                let aims = ai.map_or([(0.0, 0.0); 2], |a| a.turret_aims());
                let key = PoseKey::new(track, aims);
                if anim.keys[index] == Some(key) {
                    continue;
                }
                let loaded = binding.clip(track).and_then(|name| anim.clips.get(name));
                let clip = loaded.map_or(&anim.bind, |c| &c.clip);
                let mut controls = track
                    .current
                    .and_then(|i| anim.turrets.get(i).copied().flatten())
                    .map(|t| t.controls(aims))
                    .unwrap_or_default();
                if let Some(barrels) = binding.barrels(track, model) {
                    controls.extend(track.recoil_controls(&barrels));
                }
                controls.extend(track.vehicle_controls(&binding.draw.vehicle, model));
                let (workspace, pose) = &mut anim.samples[index];
                rgenerals_assets::w3d::animation::sample_controlled_into(
                    model,
                    clip,
                    track.frame,
                    &controls,
                    workspace,
                    pose,
                )?;
                let region = &mut self.actor_vertices[index * vertices..(index + 1) * vertices];
                crate::model::write_pose(region, pose);
                if let Some(state) = binding.state(track) {
                    track.scroll_treads(binding.treads(&state.model), region, &plan.vertices);
                }
                crate::model::apply_visibility(region, &effect_visibility(model, binding, track));
                self.actor_poses[index] = crate::rifle::PoseReport {
                    id: track.id,
                    clip: loaded.map_or_else(String::new, |c| c.path.clone()),
                    firing: binding.state(track).is_some_and(|s| {
                        s.flags
                            .iter()
                            .any(|f| f.iter().any(|b| b == "FIRING_A" || b == "USING_WEAPON_A"))
                    }),
                    requested_frame: track.frame,
                    sampled_frame: pose.sampled_frame,
                    vertex_offset: (index * vertices) as u32,
                };
                anim.keys[index] = Some(key);
            }
        }
        self.laps.lap("primary poses");
        self.update_ghosts(player);
        self.laps.lap("ghosts");
        self.upload_frozen_poses(player);
        self.laps.lap("frozen poses");
        Ok(())
    }
    /// `InGameUI::resetCamera` (KP5) and the middle-button click: the default angle
    /// and zoom, looking at the same spot.
    pub fn reset_camera_angle(&mut self) {
        self.camera.angle_to_default();
        self.camera.zoom_to_default();
    }
    /// A fresh camera with GameData's offset, keeping the window, terrain and settings.
    pub fn reset_camera(&mut self) {
        let old = &self.camera;
        let mut camera = Camera::new(&self.map.terrain);
        camera.screen = old.screen;
        camera.control = old.control;
        camera.set_terrain(old.terrain_arc());
        self.camera = camera;
        if let Some(stock) = self.stock_camera {
            self.camera.stock(stock);
        }
    }
    /// GameLogic::startNewGame's camera: look at the first presented unit (the
    /// player's start), `initHeightForMap`, the default angle and zoom. Without
    /// GameData's camera, frame the first and last presented units (scripted input
    /// replays depend on it).
    pub fn focus_positions(&mut self, positions: &[[f32; 3]]) {
        self.reset_camera();
        if let (Some(_), Some(first)) = (self.stock_camera, positions.first()) {
            self.camera.set_look_at([first[0], first[1]]);
            self.camera.init_height_for_map();
            self.camera.angle_to_default();
            self.camera.zoom_to_default();
            return;
        }
        if let (true, Some(first), Some(last)) =
            (self.model.is_some(), positions.first(), positions.last())
        {
            let spread = (last[0] - first[0]).hypot(last[1] - first[1]);
            let mut camera = Camera::looking_at(
                [
                    (first[0] + last[0]) * 0.5,
                    FOOT + (first[2] + last[2]) * 0.5 + 7.0,
                    (first[1] + last[1]) * 0.5,
                ],
                1.45,
                0.65,
                (spread + 50.0).max(100.0) * 1.4,
            );
            camera.screen = self.camera.screen;
            camera.control = self.camera.control;
            self.camera = camera;
        }
    }
    pub fn set_primary_units(&mut self, units: Vec<String>) {
        self.primary_units = Some(units);
    }
    pub fn frame<'a>(
        &'a self,
        player: &'a crate::playback::Playback,
        instances: &'a [Instance],
        extra: &'a [Vec<Instance>],
    ) -> ModelFrame<'a> {
        ModelFrame {
            // FlatHeightMap's cloud and light map stages, each only when enabled.
            cloud_offset: {
                let [x, y, ..] = player.clouds.offset;
                let on = |b: bool| f32::from(u8::from(b));
                [x, y, on(self.display.cloud_map), on(self.display.light_map)]
            },
            pulses: player
                .particles
                .as_ref()
                .map_or([[0.0; 4]; crate::light::MAX_ENABLED * 2 + 1], |p| {
                    p.lights.uniform()
                }),
            scorches: player
                .particles
                .as_ref()
                .map_or((0, &[][..]), |p| (p.scorches.revision, &p.scorches.marks)),
            heights: &self.map.terrain,
            flips: self
                .map
                .terrain_texture
                .as_ref()
                .map_or(&[][..], |a| &a.cell_flips),
            sway: (self.display.tree_sway)
                .then_some(())
                .and(player.forest.sway.as_ref())
                .map_or([[0.0; 4]; crate::tree::SWAY_TYPES + 1], |s| {
                    s.uniform(player.world.tick().saturating_sub(player.forest.sway_start))
                }),
            forest: &player.forest,
            props: self.prop_instances(player),
            sky_box: self.sky_box_instance(player),
            water_frame: player.world.tick(),
            water: player.world.core().pathfinder().map(|p| p.water()),
            soft_water: self.display.soft_water,
            tracks: &player.tracks,
            waves: &player.waves,
            bibs: &self.bibs,
            // m_useShadowDecals and m_useShadowVolumes.
            decals: if self.display.shadow_decals {
                self.decal_shadows(player)
            } else {
                Default::default()
            },
            volumes: if self.display.shadow_volumes {
                self.shadow_volumes(player)
            } else {
                vec![]
            },
            particles: (&[], &[]),
            instances,
            vertices: self.animated_vertices(),
            extra,
            fog: &self.fog,
            extra_vertices: self
                .static_models
                .iter()
                .enumerate()
                .map(|(i, m)| {
                    self.frozen_vertices
                        .get(&i)
                        .map(|(_, v)| v.as_slice())
                        .or_else(|| {
                            m.anim
                                .as_ref()
                                .filter(|a| !a.vertices.is_empty())
                                .map(|a| a.vertices.as_slice())
                        })
                })
                .collect(),
            extra_revisions: (0..self.static_models.len())
                .map(|i| self.pose_revisions.get(i).copied())
                .collect(),
            extra_regions: (self.static_models.iter().enumerate())
                .map(|(i, m)| {
                    let regions = self.pose_regions.get(i).map_or(&[][..], Vec::as_slice);
                    match self.frozen_vertices.contains_key(&i) {
                        true => (&[][..], 0),
                        false => (regions, m.plan.vertices.len()),
                    }
                })
                .collect(),
            terrain: self.terrain_identity.map(|_| TerrainFrame {
                revision: self.terrain_revision,
                vertices: self.plan.vertices.as_slice(),
                grid: self.show_grid,
                dirty: self.terrain_dirty.clone(),
            }),
        }
    }
    /// WaterRenderObjClass::Render: while m_drawSkyBox, the sky box is centered on the
    /// camera's XY at SkyBoxPositionZ, scaled by SkyBoxScale.
    fn sky_box_instance(&self, player: &crate::playback::Playback) -> Vec<Instance> {
        let Some(sky) = self.sky_box.as_ref() else {
            return vec![];
        };
        let core = player.world.core();
        if !core.script_engine().is_some_and(|e| e.draw_sky_box) {
            return vec![];
        }
        let eye = self.camera.vectors()[0];
        let globals = lights(&self.map.terrain);
        let s = sky.scale;
        vec![Instance {
            position: [eye[0], sky.z, eye[2]],
            rotation: [[s, 0.0, 0.0], [0.0, s, 0.0], [0.0, 0.0, s]],
            color: [1.0; 3],
            effect_visible: 1.0,
            house: [1.0; 3],
            hidden: 0,
            params: [s, 0.0, 0.0, player.world.tick() as f32 * 0.033],
            environment: crate::light::environment(
                &globals[7..],
                [0.0; 3],
                0.0,
                crate::light::SceneLights::default(),
                1.0,
                false,
                [0.0; 3],
            ),
            look: [0.0; 4],
            occlusion: [0; 4],
        }]
    }
    /// drawProps: global object lights only; shrouded props are culled at their
    /// location, fogged props take the projected shroud material pass.
    fn prop_instances(&self, player: &crate::playback::Playback) -> Vec<Vec<Instance>> {
        let mut out = vec![vec![]; player.props.kinds.len()];
        let globals = lights(&self.map.terrain);
        let environment = crate::light::environment(
            &globals[7..],
            [0.0; 3],
            0.0,
            crate::light::SceneLights::default(),
            1.0,
            false,
            [0.0; 3],
        );
        for p in player.props.objects.iter().filter(|p| !p.deleted) {
            let status = player.local.filter(|_| !self.reveal).and_then(|l| {
                player
                    .world
                    .core()
                    .shroud_status(l, [p.position[0], p.position[1]])
            });
            if status == Some(rgenerals_sim::shroud::Status::Shrouded) {
                continue;
            }
            let (s, c) = p.angle.sin_cos();
            out[p.kind].push(Instance {
                position: [p.position[0], p.position[2], p.position[1]],
                rotation: [
                    [c * p.scale, 0.0, s * p.scale],
                    [0.0, p.scale, 0.0],
                    [-s * p.scale, 0.0, c * p.scale],
                ],
                color: [1.0; 3],
                effect_visible: if status == Some(rgenerals_sim::shroud::Status::Fogged) {
                    2.0
                } else {
                    1.0
                },
                house: [1.0; 3],
                hidden: 0,
                params: [p.scale, 0.0, 0.0, player.world.tick() as f32 * 0.033],
                environment,
                look: [0.0; 4],
                occlusion: [0; 4],
            });
        }
        out
    }
    /// `W3DProjectedShadowManager::renderShadows`' decals: each drawn object with a
    /// SHADOW_DECAL (hidden when fogged, `enableShadowInvisible`), then drawTrees'
    /// DoShadow trees (not while falling or down), grouped by texture.
    fn decal_shadows(&self, player: &crate::playback::Playback) -> DecalMesh {
        // queueDecal: an owner off LAYER_GROUND lifts its decal to the layer's height
        // plus BRIDGE_OFFSET_FACTOR.
        fn decal_layer_height(
            core: &rgenerals_sim::objects::World,
            o: &rgenerals_sim::objects::Object,
        ) -> Option<f32> {
            let layer = core.layer(o.actor.id);
            (layer != rgenerals_sim::route::LAYER_GROUND).then(|| {
                let [x, y, _] = o.position;
                let deck = core.terrain().map_or(0.0, |t| t.layer_height(x, y, layer));
                crate::decal::BRIDGE_OFFSET_FACTOR + deck
            })
        }
        let core = player.world.core();
        let mut groups: std::collections::BTreeMap<String, (Vec<crate::decal::Vertex>, Vec<u32>)> =
            Default::default();
        let map = &self.map.terrain;
        let flips = self
            .map
            .terrain_texture
            .as_ref()
            .map_or(&[][..], |a| &a.cell_flips);
        for o in core.objects() {
            let Some(Some(d)) = self.decals.get(o.template) else {
                continue;
            };
            if !crate::presentation::presented(core, &o.actor)
                || !crate::presentation::visible(player, self, o)
                || player.stealth.shadowless(o.actor.id)
                || player.beacons.hidden.contains(&o.actor.id)
                || core.toppling(o.actor.id)
                || core.sinking_infantry_death(o.actor.id)
                || core.shadows_disabled(o.actor.id)
            {
                continue;
            }
            let angle = core
                .partition()
                .and_then(|p| p.entry(o.actor.id))
                .map_or(0.0, |e| e.angle);
            let g = groups.entry(d.texture.clone()).or_default();
            crate::decal::queue(
                map,
                flips,
                d,
                ([o.position[0], o.position[1]], decal_layer_height(core, o)),
                angle,
                &mut g.0,
                &mut g.1,
            );
        }
        let forest = &player.forest;
        for t in &forest.trees {
            let (draw, mesh, _) = &forest.types[t.kind];
            if t.deleted
                || !draw.shadow
                || matches!(
                    t.state,
                    crate::tree::Topple::Falling | crate::tree::Topple::Down
                )
            {
                continue;
            }
            let d = crate::decal::Decal {
                texture: "shadow.tga".into(),
                size: [mesh.shadow_size, -mesh.shadow_size],
                offset: [0.0; 2],
            };
            let g = groups.entry(d.texture.clone()).or_default();
            crate::decal::queue(
                map,
                flips,
                &d,
                ([t.location[0], t.location[1]], None),
                0.0,
                &mut g.0,
                &mut g.1,
            );
        }
        // W3DModelDraw's terrain decals (SHADOW_ALPHA_DECAL through addDecal: positive
        // V, offsets in texture units), drawn and hidden with the object's shadow.
        // Each texture's vertices, indices and per-vertex opacity.
        type AlphaGroup = (Vec<crate::decal::Vertex>, Vec<u32>, Vec<f32>);
        let mut alpha: std::collections::BTreeMap<String, AlphaGroup> = Default::default();
        for (&id, s) in &player.terrain_decals.0 {
            let (Some(kind), Some(o)) = (s.kind, core.object(id)) else {
                continue;
            };
            let default = self.terrain_decal_sizes.get(o.template).copied().flatten();
            let Some((size, offset)) = s.size.map(|z| (z, [0.0; 2])).or(default) else {
                continue;
            };
            if s.shown <= 0.0
                || size.contains(&0.0)
                || !crate::presentation::presented(core, &o.actor)
                || !crate::presentation::visible(player, self, o)
                || player.stealth.shadowless(id)
                || player.beacons.hidden.contains(&id)
            {
                continue;
            }
            let d = crate::decal::Decal {
                texture: kind.texture().to_owned(),
                size,
                offset: [offset[0] / size[0], offset[1] / size[1]],
            };
            let angle = core
                .partition()
                .and_then(|p| p.entry(id))
                .map_or(0.0, |e| e.angle);
            let g = alpha.entry(d.texture.clone()).or_default();
            crate::decal::queue(
                map,
                flips,
                &d,
                ([o.position[0], o.position[1]], decal_layer_height(core, o)),
                angle,
                &mut g.0,
                &mut g.1,
            );
            g.2.resize(g.0.len(), s.shown);
        }
        let (mut v, mut i, mut ranges) = (vec![], vec![], vec![]);
        let all = groups
            .into_iter()
            .map(|(name, (gv, gi))| (name, gv, gi, None))
            .chain(
                alpha
                    .into_iter()
                    .map(|(name, (gv, gi, a))| (name, gv, gi, Some(a))),
            );
        for (name, gv, gi, opacity) in all {
            if v.len() + gv.len() > DECAL_VERTICES || i.len() + gi.len() > DECAL_INDICES {
                continue;
            }
            let (base, start) = (v.len() as u32, i.len() as u32);
            v.extend(gv.iter().enumerate().map(|(k, p)| Vertex {
                position: [p.position[0], p.position[2], p.position[1]],
                normal: [0.0, 1.0, 0.0],
                uv: p.uv,
                blend_uv: p.uv,
                blend_alpha: opacity.as_ref().map_or(1.0, |a| a[k]),
                classification: -1.0,
                local_light: [0.0; 3],
            }));
            i.extend(gi.iter().map(|k| k + base));
            ranges.push((name, start..i.len() as u32, opacity.is_some()));
        }
        (v, i, ranges)
    }
    /// `W3DVolumetricShadow::Update` for each drawn SHADOW_VOLUME caster (fogged and
    /// hidden ones cast none): the sun clamped to its ShadowSizeX elevation, the
    /// extrusion floor (airborne: the terrain's lowest point; immobile:
    /// `updateOptimalExtrusionPadding`; others SHADOW_EXTRUSION_BUFFER), and the
    /// silhouette volumes.
    pub(crate) fn shadow_volumes(&self, player: &crate::playback::Playback) -> Vec<[f32; 3]> {
        let core = player.world.core();
        let Some((_, objects)) = self
            .map
            .terrain
            .world
            .lighting
            .as_ref()
            .and_then(|l| l.current())
        else {
            return vec![];
        };
        let sun = crate::shadow::sun(objects);
        let min_height = self.min_height();
        let height = |x: f32, y: f32| {
            core.terrain()
                .and_then(|t| t.sample(x, y).ok())
                .map_or(0.0, |s| s.height)
        };
        let mut out = vec![];
        let mut cache = self.shadow_cache.borrow_mut();
        let mut seen = std::collections::HashSet::new();
        for o in core.objects() {
            let Some(Some(caster)) = self.casters.get(o.template) else {
                continue;
            };
            if o.position == [0.0; 3]
                || !crate::presentation::presented(core, &o.actor)
                || !crate::presentation::visible(player, self, o)
                || player.stealth.shadowless(o.actor.id)
                || player.beacons.hidden.contains(&o.actor.id)
                || core.toppling(o.actor.id)
                || core.sinking_infantry_death(o.actor.id)
                || core.shadows_disabled(o.actor.id)
            {
                continue;
            }
            let mut m = core
                .object_transform(o.actor.id)
                .unwrap_or(rgenerals_sim::matrix::IDENTITY);
            crate::particles::set_translation(&mut m, o.position);
            let m = m.0;
            // The drawn model's own geometry in this actor's sampled pose.
            let posed = self.actor_shadow_pose_keyed(player, o);
            let (geometry, pose) = match &posed {
                Some((g, p, _)) => (*g, Some(p)),
                None => (&**caster, None),
            };
            let key = VolumeKey {
                caster: std::ptr::from_ref(geometry) as usize,
                pose: posed.as_ref().map(|p| p.2),
                sun: sun.map(f32::to_bits),
                terrain: self.terrain_revision,
            };
            seen.insert(o.actor.id);
            // updateMeshVolume keeps the volume while the object neither turns nor
            // rises, drawing it at the current transform.
            if let Some(cached) = cache
                .get_mut(&o.actor.id)
                .filter(|c| c.key == key && crate::shadow::volume_holds(&c.built, &m))
            {
                if out.len() + cached.volume.len() > VOLUME_VERTICES {
                    break;
                }
                if cached.placed.0 != m {
                    let placed = cached.volume.iter().map(|p| crate::shadow::place(&m, *p));
                    cached.placed = (m, placed.collect());
                }
                out.extend_from_slice(&cached.placed.1);
                continue;
            }
            let ground = height(o.position[0], o.position[1]);
            let mut scale = caster.length_scale;
            let padding = if core.templates()[o.template].is_kind_of("IMMOBILE") {
                let (mut lo, mut hi) = ([f32::MAX; 3], [f32::MIN; 3]);
                for p in caster.meshes.iter().flat_map(|mesh| &mesh.vertices) {
                    let w = [0, 1, 2]
                        .map(|i| m[i][0] * p[0] + m[i][1] * p[1] + m[i][2] * p[2] + m[i][3]);
                    for k in 0..3 {
                        lo[k] = lo[k].min(w[k]);
                        hi[k] = hi[k].max(w[k]);
                    }
                }
                let (pad, s) = crate::shadow::padding(lo, hi, o.position, sun, scale, &height);
                scale = s;
                pad
            } else {
                crate::shadow::EXTRUSION_BUFFER
            };
            let light = crate::shadow::caster_light(sun, scale);
            let floor = crate::shadow::floor_z(o.position, ground, min_height, padding);
            let start = out.len();
            crate::shadow::volume_in_object(geometry, pose, &m, light, floor, &mut out);
            if out.len() > VOLUME_VERTICES {
                out.truncate(start);
                break;
            }
            let volume = out[start..].to_vec();
            for p in &mut out[start..] {
                *p = crate::shadow::place(&m, *p);
            }
            let placed = (m, out[start..].to_vec());
            let built = m;
            cache.insert(
                o.actor.id,
                CachedVolume {
                    key,
                    built,
                    volume,
                    placed,
                },
            );
        }
        cache.retain(|id, _| seen.contains(id));
        out.iter().map(|p| [p[0], p[2], p[1]]).collect()
    }
    /// The shadow geometry and current pose of a primary or animated static actor:
    /// the model its condition state selects (as `instances` does), the pose
    /// `update_animation` last sampled for its track and its hide/show visibility.
    #[cfg(test)]
    pub(crate) fn actor_shadow_pose<'a>(
        &'a self,
        player: &'a crate::playback::Playback,
        o: &rgenerals_sim::objects::Object,
    ) -> Option<(&'a crate::shadow::Caster, crate::shadow::Posed<'a>)> {
        self.actor_shadow_pose_keyed(player, o)
            .map(|(caster, posed, _)| (caster, posed))
    }
    /// `actor_shadow_pose` with the sampled pose's key.
    fn actor_shadow_pose_keyed<'a>(
        &'a self,
        player: &'a crate::playback::Playback,
        o: &rgenerals_sim::objects::Object,
    ) -> Option<(&'a crate::shadow::Caster, crate::shadow::Posed<'a>, PoseKey)> {
        let key = model_key(player, o);
        let binding = player.binding(&key)?;
        let index = binding.tracks.iter().position(|t| t.id == o.actor.id)?;
        let track = &binding.tracks[index];
        let state = binding.state(track)?;
        if state.model.is_empty() || state.model.eq_ignore_ascii_case("None") {
            return None;
        }
        let slot_key = if state.model.eq_ignore_ascii_case(&binding.draw.model) {
            key.clone()
        } else {
            condition_key(&key, &state.model)
        };
        let (model, anim, index, caster) = if slot_key == key
            && self
                .primary_units
                .as_ref()
                .is_some_and(|units| units.contains(&key))
        {
            let index = self.actor_poses.iter().position(|p| p.id == o.actor.id)?;
            (
                self.model.as_ref()?,
                self.primary_anim.as_ref()?,
                index,
                &**self.casters.get(o.template)?.as_ref()?,
            )
        } else {
            let slot = self.static_models.iter().position(|m| m.unit == slot_key)?;
            let model = &self.static_models[slot];
            (
                &model.model,
                model.anim.as_ref()?,
                index,
                self.slot_casters.get(slot)?.as_ref()?,
            )
        };
        let key = (*anim.keys.get(index)?)?;
        let (_, pose) = anim.samples.get(index)?;
        let positions = pose.meshes.iter().map(|m| m.positions.as_slice()).collect();
        let mut hidden = hidden_meshes(model, track.visibility());
        headlights(model, &mut hidden, self.night());
        for (h, m) in hidden.iter_mut().zip(&pose.meshes) {
            *h |= !m.visible;
        }
        Some((caster, crate::shadow::Posed { positions, hidden }, key))
    }
    pub fn animated_vertices(&self) -> Option<&[crate::model::Vertex]> {
        (!self.actor_vertices.is_empty()).then_some(self.actor_vertices.as_slice())
    }
    /// The frame's instances: the animated model's (one per animated actor, in actor
    /// order, since each owns a vertex region) and each static model's. A hidden animated
    /// actor stays in its slot, far below the map.
    pub fn instances(
        &self,
        player: &crate::playback::Playback,
        ghost: Option<&Ghost>,
    ) -> (Vec<Instance>, Vec<Vec<Instance>>) {
        let (mut primary, mut extra) = self.unplaced_instances(player, &mut vec![]);
        self.place_ghost(player, ghost, &mut extra);
        self.light_instances(player, &mut primary, &mut extra);
        (primary, extra)
    }
    /// The render objects each drawn object presents to the pick ray this frame.
    pub fn pick_sources(&self, player: &crate::playback::Playback) -> Vec<PickSource> {
        let mut picks = vec![];
        self.unplaced_instances(player, &mut picks);
        picks
    }
    /// `RTS3DScene::castRay` against one render object: the quick ray-sphere test,
    /// then `HLodClass::Cast_Ray` over the top LOD. A mesh collides unless hidden,
    /// hidden by its animation or blended (`Is_Alpha`: headlights and flashes), with
    /// its current pose; a skin with its undeformed bone-space vertices at its own
    /// transform; an oriented box with its bone, an aligned one along the world axes.
    /// Returns the distance along `dir` (view space) to the nearest hit.
    pub fn pick_distance(
        &self,
        player: &crate::playback::Playback,
        source: &PickSource,
        eye: [f32; 3],
        dir: [f32; 3],
    ) -> Option<f32> {
        use rgenerals_assets::w3d::transform;
        let (model, sample) = match source.model {
            None => {
                let index = self.actor_poses.iter().position(|p| p.id == source.id);
                let sample = self
                    .primary_anim
                    .as_ref()
                    .zip(index)
                    .and_then(|(a, i)| a.samples.get(i).filter(|_| a.keys[i].is_some()));
                (self.model.as_ref()?, sample)
            }
            Some(slot) => {
                let m = &self.static_models[slot];
                let base = m.unit.split(":@").next().unwrap_or(&m.unit);
                let index = player
                    .binding(base)
                    .and_then(|b| b.tracks.iter().position(|t| t.id == source.id));
                let sample = m
                    .anim
                    .as_ref()
                    .zip(index)
                    .and_then(|(a, i)| a.samples.get(i).filter(|_| a.keys[i].is_some()));
                (&m.model, sample)
            }
        };
        let r = source.rotation;
        let place = |p: [f32; 3]| -> [f32; 3] {
            let v = [p[0], p[2], p[1]];
            std::array::from_fn(|k| {
                r[0][k] * v[0] + r[1][k] * v[1] + r[2][k] * v[2] + source.position[k]
            })
        };
        let (center, radius) = model.sphere;
        let to = {
            let c = place(center);
            [c[0] - eye[0], c[1] - eye[1], c[2] - eye[2]]
        };
        let along = to[0] * dir[0] + to[1] * dir[1] + to[2] * dir[2];
        let length = (dir[0] * dir[0] + dir[1] * dir[1] + dir[2] * dir[2]).sqrt();
        let along = along / length;
        if radius * radius - (to[0] * to[0] + to[1] * to[1] + to[2] * to[2] - along * along) < 0.0 {
            return None;
        }
        let bone = |bone: usize, rest: rgenerals_assets::w3d::Matrix| {
            sample
                .and_then(|(w, _)| w.transforms.get(bone).copied())
                .unwrap_or(rest)
        };
        let shown =
            |bone: usize| sample.is_none_or(|(w, _)| w.visibility.get(bone) != Some(&false));
        let mut best: Option<f32> = None;
        let mut hit = |t: [[f32; 3]; 3]| {
            if let Some(d) = ray_triangle(eye, dir, t)
                && best.is_none_or(|b| d < b)
            {
                best = Some(d);
            }
        };
        for (i, mesh) in model.meshes.iter().enumerate() {
            if (i < 32 && source.hidden >> i & 1 == 1)
                || mesh.material.as_ref().is_some_and(crate::shadow::alpha)
            {
                continue;
            }
            let posed = sample.and_then(|(_, pose)| pose.meshes.get(i));
            if posed.is_some_and(|m| !m.visible) || !shown(mesh.bone) {
                continue;
            }
            let at = |v: usize| -> [f32; 3] {
                match &mesh.skin_positions {
                    Some(raw) => place(transform(
                        bone(mesh.bone, model.mesh_rest[i]),
                        raw[v],
                        false,
                    )),
                    None => place(posed.map_or(mesh.positions[v], |m| m.positions[v])),
                }
            };
            for tri in &mesh.triangles {
                hit(tri.map(|v| at(v as usize)));
            }
        }
        for b in &model.boxes {
            if !shown(b.bone) {
                continue;
            }
            let m = bone(b.bone, b.rest);
            let (c, e) = (b.w3d.center, b.w3d.extent);
            let center = place(transform(m, c, false));
            // W3D_BOX_ATTRIBUTE_ORIENTED: OBBoxRenderObjClass turns with its bone;
            // else AABoxRenderObjClass offsets the bone's translation only.
            let axes: [[f32; 3]; 3] = if b.w3d.attributes & 1 != 0 {
                std::array::from_fn(|a| {
                    let mut unit = [0.0; 3];
                    unit[a] = e[a];
                    let v = place(transform(m, unit, true));
                    let o = place([0.0; 3]);
                    [v[0] - o[0], v[1] - o[1], v[2] - o[2]]
                })
            } else {
                let world = place([m[0][3], m[1][3], m[2][3]]);
                let center = [world[0] + c[0], world[1] + c[2], world[2] + c[1]];
                for t in box_triangles(
                    center,
                    [[e[0], 0.0, 0.0], [0.0, e[2], 0.0], [0.0, 0.0, e[1]]],
                ) {
                    hit(t);
                }
                continue;
            };
            for t in box_triangles(center, axes) {
                hit(t);
            }
        }
        best
    }
    /// `instances` for this frame, reusing those of the last `update_actor_poses`.
    pub fn frame_instances(
        &mut self,
        player: &crate::playback::Playback,
        ghost: Option<&Ghost>,
    ) -> (Vec<Instance>, Vec<Vec<Instance>>) {
        let Some((mut primary, mut extra)) = self.posed.take() else {
            return self.instances(player, ghost);
        };
        self.place_ghost(player, ghost, &mut extra);
        self.light_instances(player, &mut primary, &mut extra);
        (primary, extra)
    }
    /// The height map's lowest height (`m_minHeight`).
    pub fn min_height(&self) -> f32 {
        let samples = self.map.terrain.samples.iter().copied();
        f32::from(samples.min().unwrap_or(0)) * HEIGHT_SCALE
    }
    /// W3DParticleSystemManager::doParticles' cull box (`getMaximumVisibleBox`).
    pub fn particle_box(&self) -> [[f32; 3]; 2] {
        self.camera.visible_box(self.min_height())
    }
    fn light_instances(
        &self,
        player: &crate::playback::Playback,
        primary: &mut [Instance],
        extra: &mut [Vec<Instance>],
    ) {
        let globals = lights(&self.map.terrain);
        let mut fogged = globals;
        let fraction = self.fog.fogged_light();
        for light in &mut fogged[7..11] {
            for color in &mut light[..3] {
                *color *= fraction;
            }
        }
        let dynamic = player
            .particles
            .as_ref()
            .map_or(&[][..], |p| p.lights.list.as_slice());
        let scrolls = |plan: &crate::model::Plan| plan.batches.iter().any(|b| b.mapper.kind == 4);
        let fill = |instances: &mut [Instance], plan: &crate::model::Plan| {
            let scrolls = scrolls(plan);
            // A parked instance (an inactive variant's or hidden actor's placeholder)
            // is never drawn, so it is not lit.
            for instance in instances.iter_mut().filter(|i| i.position[1] != PARKED) {
                let center = std::array::from_fn(|i| {
                    instance.position[i]
                        + (0..3)
                            .map(|j| instance.rotation[j][i] * plan.center[j])
                            .sum::<f32>()
                });
                // Posed instances are lit again every frame; the tint survives.
                let tint = tint(instance);
                instance.environment = crate::light::environment(
                    if instance.params[3] < 0.0 {
                        &fogged[7..]
                    } else {
                        &globals[7..]
                    },
                    center,
                    plan.radius,
                    if instance.params[3] < 0.0 {
                        crate::light::SceneLights::default()
                    } else {
                        crate::light::SceneLights {
                            standard: &self.standard_lights,
                            dynamic,
                        }
                    },
                    instance.params[0],
                    instance.params[1] > 0.0,
                    tint,
                );
                set_tint(instance, tint);
                instance.params[2] = self
                    .house_colors
                    .iter()
                    .position(|c| *c == instance.house)
                    .map_or(0.0, |i| (i + 1) as f32);
                if instance.params[3] >= 0.0 && scrolls {
                    instance.params[3] = player.world.tick() as f32 * 0.033;
                }
            }
        };
        if let Some(plan) = &self.model_plan {
            fill(primary, plan);
        }
        for (instances, model) in extra.iter_mut().zip(&self.static_models) {
            fill(instances, &model.plan);
        }
    }
    /// Each static model slot by unit, and each unit's slots (its own and its `:@`
    /// condition models) in slot order; rebuilt when the slots change.
    fn slot_names(&self) -> std::sync::Arc<SlotNames> {
        let mut cached = self.slot_names.borrow_mut();
        if let Some((count, names)) = &*cached
            && *count == self.static_models.len()
        {
            return names.clone();
        }
        let mut names = SlotNames::default();
        for (i, m) in self.static_models.iter().enumerate() {
            // A repeated unit keeps its last slot.
            names.0.insert(m.unit.clone(), i);
            let base = m.unit.split(":@").next().unwrap_or(&m.unit);
            names.1.entry(base.into()).or_default().push(i);
        }
        let names = std::sync::Arc::new(names);
        *cached = Some((self.static_models.len(), names.clone()));
        names
    }
    fn unplaced_instances(
        &self,
        player: &crate::playback::Playback,
        picks: &mut Vec<PickSource>,
    ) -> (Vec<Instance>, Vec<Vec<Instance>>) {
        let mut primary = vec![];
        let mut extra: Vec<Vec<Instance>> = vec![vec![]; self.static_models.len()];
        let names = self.slot_names();
        let index = &names.0;
        let variants = |unit: &str| names.1.get(unit).map_or(&[][..], Vec::as_slice);
        let core = player.world.core();
        for (i, actor) in crate::presentation::actors(player).iter().enumerate() {
            let Some(o) = core.object(actor.id) else {
                continue;
            };
            let template = &core.templates()[o.template];
            // Drawable::setInstanceScale (EMPUpdate's pulse).
            let scale = crate::presentation::instance_scale(core, actor.id);
            let rotation = |m| view_rotation(m).map(|c: [f32; 3]| c.map(|v| v * scale));
            let tod = self
                .map
                .terrain
                .world
                .lighting
                .as_ref()
                .map_or(2, |l| l.time_of_day);
            let infantry = if template.is_kind_of("INFANTRY") {
                core.script_engine()
                    .and_then(|e| e.presentation.infantry_light)
                    .unwrap_or(player.control_bar.infantry_light[(tod.clamp(1, 4) - 1) as usize])
            } else {
                1.0
            };
            let receives = !player
                .control_bar
                .no_dynamic_lights
                .contains(&template.name);
            let params = [infantry, if receives { 1.0 } else { 0.0 }, 0.0, 0.0];
            // A fogged structure draws its ghost's frozen inputs instead.
            let ghost = self
                .ghosts
                .snapshot(actor.id)
                .filter(|_| !self.reveal && player.local.is_some());
            let Some(live) = self.inputs(player, actor, i, o) else {
                continue;
            };
            let s = &live;
            let primary_actor = self.model.is_some()
                && self
                    .primary_units
                    .as_ref()
                    .is_none_or(|units| units.contains(&s.key));
            let draw = draw_of(player, &s.key);
            // The modules' conditions (a ghost keeps none).
            let modules = if ghost.is_none() {
                core.module_flags(actor.id)
            } else {
                vec![]
            };
            let weapon_set_flags = if ghost.is_none() {
                o.weapon_set_flags
            } else {
                0
            };
            let mut flags = self.flags(core, s.health, s.max_health, &modules, weapon_set_flags);
            if core.post_collapse(actor.id) {
                flags.retain(|f| *f != "RUBBLE");
                flags.push("POST_COLLAPSE");
            }
            let bound = player.binding(&s.key).and_then(|binding| {
                binding
                    .tracks
                    .iter()
                    .find(|t| t.id == actor.id)
                    .map(|track| (binding, track))
            });
            let state = bound.and_then(|(b, t)| b.state(t));
            let animated = primary_actor
                && state.is_none_or(|s| {
                    self.model
                        .as_ref()
                        .is_some_and(|m| m.name.eq_ignore_ascii_case(&s.model))
                });
            let (slot, posed) = if let Some(state) = state {
                let slot = if state.model.eq_ignore_ascii_case("None") || state.model.is_empty() {
                    None
                } else if draw.is_some_and(|d| state.model.eq_ignore_ascii_case(&d.model)) {
                    index.get(s.key.as_str()).copied()
                } else {
                    index
                        .get(condition_key(&s.key, &state.model).as_str())
                        .copied()
                };
                (
                    slot,
                    slot.is_some_and(|s| self.static_models[s].anim.is_some()),
                )
            } else {
                self.slot(index, &s.key, draw, &flags)
            };
            if !animated && slot.is_none() && bound.is_none() {
                continue;
            }
            let hide_mask = match (
                slot,
                if ghost.is_none() { state } else { None }
                    .or_else(|| draw.and_then(|d| condition_state(d, &flags))),
            ) {
                (Some(slot), Some(state)) if !animated && !posed => {
                    let visibility = if ghost.is_none() {
                        bound.map_or(state.hide_show.as_slice(), |(_, t)| t.visibility.as_slice())
                    } else {
                        &state.hide_show
                    };
                    hidden_mask(&self.static_models[slot].model, visibility, self.night())
                }
                _ => 0,
            };
            // MissileAIUpdate::detonate hides the drawable until kill-self, and
            // addOrRemoveObjFromWorld hides an enclosed rider's drawable.
            // A dependency draw draws only after its container drew this frame, and
            // imitates the container's stealth look.
            let carrier = self.attached(player, o).and_then(|(c, ..)| core.object(c));
            let hidden = ghost.is_some()
                || (core.missile(actor.id).is_some_and(|m| m.hidden)
                    || (core.enclosed(actor.id) && !core.parachuting(actor.id))
                    || core.parachute_closed(actor.id)
                    || !crate::presentation::visible(player, self, carrier.unwrap_or(o)));
            let (p, sink) = (s.position, s.sink);
            let mut color = s.color;
            if let Some(local) = player.local.filter(|_| !self.reveal)
                && actor.player != local
                && core.shroud_status(local, [p[0], p[1]])
                    == Some(rgenerals_sim::shroud::Status::Fogged)
            {
                color = color.map(|c| c * self.fog.fogged_light());
            }
            // The stealth look's opacity and heat vision pass (none for a ghost).
            let look = if ghost.is_none() {
                player
                    .stealth
                    .look(carrier.map_or(actor.id, |c| c.actor.id))
            } else {
                [0.0; 4]
            };
            // m_enableBehindBuildingMarkers.
            let occlusion = if hidden || ghost.is_some() || !self.display.behind_building {
                [0; 4]
            } else {
                occlusion_role(player, o, look)
            };
            // The scaffold's own state machine selects geometry/poses independently
            // of the body's height offset; retain actor slots for inactive variants.
            for (module_key, binding) in player.variants(&s.key) {
                // Drawable's constructor skips the draw modules above the static LOD.
                if !crate::display::Detail::draws(binding.draw.min_lod, &self.display) {
                    continue;
                }
                let Some(track) = binding.tracks.iter().find(|t| t.id == actor.id) else {
                    continue;
                };
                let state = binding.state(track);
                let slot = state.filter(|s| !s.model.is_empty()).and_then(|s| {
                    let key = if s.model.eq_ignore_ascii_case(&binding.draw.model) {
                        module_key.clone()
                    } else {
                        condition_key(module_key, &s.model)
                    };
                    index.get(key.as_str()).copied()
                });
                let offset = self.construction_sink(player, actor.id, module_key);
                // adjustTransformMtx: the attach bone's offset turned by the transform.
                let at = binding.attach_offset.map_or(p, |a| {
                    let r = s.transform.rotate_vector(a);
                    [p[0] + r[0], p[1] + r[1], p[2] + r[2]]
                });
                let p = at;
                for &other in variants(module_key) {
                    let model = &self.static_models[other];
                    let shown = !hidden && slot == Some(other);
                    if shown {
                        picks.push(PickSource {
                            id: actor.id,
                            model: Some(other),
                            hidden: 0,
                            position: [p[0], FOOT + p[2] - offset, p[1]],
                            rotation: rotation(s.transform),
                        });
                    }
                    if model.anim.is_some() || shown {
                        extra[other].push(Instance {
                            position: if shown {
                                [p[0], FOOT + p[2] - offset, p[1]]
                            } else {
                                [p[0], PARKED, p[1]]
                            },
                            rotation: rotation(s.transform),
                            color,
                            effect_visible: 0.0,
                            house: s.house,
                            hidden: 0,
                            params,
                            environment: [[0.0; 4]; 13],
                            look,
                            occlusion,
                        });
                    }
                }
            }
            let mut instance = Instance {
                position: [p[0], FOOT + p[2] - sink, p[1]],
                rotation: rotation(s.transform),
                color,
                effect_visible: if actor.shot_flash { 1.0 } else { 0.0 },
                house: s.house,
                hidden: hide_mask,
                params,
                environment: [[0.0; 4]; 13],
                look,
                occlusion,
            };
            // W3DScene: the tint and selection colors add to every light.
            let flash = crate::presentation::selection_tint(player, actor.id);
            let disabled = player.tints.color(actor.id);
            set_tint(
                &mut instance,
                std::array::from_fn(|i| flash[i] + disabled[i]),
            );
            if primary_actor && !hidden && animated {
                picks.push(PickSource::of(actor.id, None, &instance));
            }
            if primary_actor {
                primary.push(Instance {
                    position: if hidden || !animated {
                        [p[0], PARKED, p[1]]
                    } else {
                        instance.position
                    },
                    ..instance
                });
            }
            {
                // Every posed variant owns the same actor indices. Inactive variants
                // retain off-screen placeholders so vertex regions cannot shift.
                for &other_slot in variants(&s.key) {
                    if self.static_models[other_slot].anim.is_none() {
                        continue;
                    }
                    if !hidden && !animated && slot == Some(other_slot) {
                        picks.push(PickSource::of(actor.id, slot, &instance));
                    }
                    extra[other_slot].push(Instance {
                        position: if hidden || animated || slot != Some(other_slot) {
                            [p[0], PARKED, p[1]]
                        } else {
                            instance.position
                        },
                        ..instance
                    });
                }
                if !animated
                    && !posed
                    && !hidden
                    && let Some(slot) = slot
                {
                    extra[slot].push(instance);
                    picks.push(PickSource::of(actor.id, Some(slot), &instance));
                }
            }
        }
        if !self.reveal && player.local.is_some() {
            for draw in self.ghosts.snapshots().flat_map(|s| &s.draws) {
                let mut instance = draw.instance;
                instance.params[1] = 0.0;
                // A ghost keeps no flash it was captured in.
                set_tint(&mut instance, [0.0; 3]);
                match draw.slot {
                    None => primary.push(instance),
                    Some(slot) => extra[slot].push(instance),
                }
            }
        }
        // Rally path node markers of the selected producers.
        if let Some(&slot) = index.get(WAYPOINT_NODE) {
            for id in crate::input::selection(player) {
                let path = selection_path(player, self.waypoint_mode, id);
                for at in path.map(|(_, n)| n).unwrap_or_default() {
                    extra[slot].push(Instance {
                        position: [at[0], FOOT + at[2], at[1]],
                        rotation: view_rotation(rgenerals_sim::matrix::IDENTITY),
                        color: [1.0; 3],
                        effect_visible: 0.0,
                        house: crate::ghost::NO_HOUSE,
                        hidden: 0,
                        params: [1.0, 1.0, 0.0, 0.0],
                        environment: [[0.0; 4]; 13],
                        look: [0.0; 4],
                        occlusion: [0; 4],
                    });
                }
            }
        }
        // GarrisonContain's GarrisonGun drawables: a gun barrel at each occupied point
        // of an enclosing garrison, facing its rider's target, with a muzzle flash
        // while FIRING_A.
        for actor in crate::presentation::actors(player).iter() {
            let guns = core.garrison_guns(actor.id);
            if guns.is_empty() {
                continue;
            }
            let Some(o) = core.object(actor.id) else {
                continue;
            };
            let ghost = self.ghosts.snapshot(actor.id).is_some() && !self.reveal;
            if ghost || !crate::presentation::visible(player, self, o) {
                continue;
            }
            for gun in guns {
                for draw in &player.control_bar.garrison_gun {
                    let Some(&slot) = garrison_gun_model(draw, gun.flash_frame != 0)
                        .and_then(|key| index.get(key.as_str()))
                    else {
                        continue;
                    };
                    let p = gun.position;
                    let rotation = rgenerals_sim::matrix::Matrix::from_yaw([0.0; 3], gun.angle);
                    extra[slot].push(Instance {
                        position: [p[0], FOOT + p[2], p[1]],
                        rotation: view_rotation(rotation),
                        color: [1.0; 3],
                        effect_visible: 1.0,
                        house: crate::ghost::NO_HOUSE,
                        hidden: 0,
                        params: [1.0, 1.0, 0.0, 0.0],
                        environment: [[0.0; 4]; 13],
                        look: [0.0; 4],
                        occlusion: [0; 4],
                    });
                }
            }
        }
        // ControlBar::showRallyPoint: the RallyPointMarker drawable (SCMRally, its
        // clip looping) at the rally point, facing downwind in the local player's color.
        let frames = self.rally_frames.max(1);
        if let Some(at) = rally_marker(player)
            && let Some(&slot) =
                index.get(format!("{RALLY_MARKER}:{}", player.world.tick() % frames).as_str())
        {
            let rotation = rgenerals_sim::matrix::Matrix::from_yaw(
                [0.0; 3],
                player.control_bar.downwind_angle,
            );
            extra[slot].push(Instance {
                position: [at[0], FOOT + at[2], at[1]],
                rotation: view_rotation(rotation),
                color: [1.0; 3],
                effect_visible: 0.0,
                house: player.local.map_or(crate::ghost::NO_HOUSE, |p| {
                    crate::presentation::model_house(player, p, self.night())
                }),
                hidden: 0,
                params: [1.0, 1.0, 0.0, 0.0],
                environment: [[0.0; 4]; 13],
                look: [0.0; 4],
                occlusion: [0; 4],
            });
        }
        // InGameUI move hints: GlobalData MoveHintName played once at the destination
        // of the local player's recent move orders, for 40 frames.
        for (elapsed, at) in move_hints(player) {
            if let Some(&slot) = index.get(format!("{MOVE_HINT}:{elapsed}").as_str()) {
                extra[slot].push(Instance {
                    position: [at[0], FOOT + at[2], at[1]],
                    rotation: view_rotation(rgenerals_sim::matrix::IDENTITY),
                    color: [1.0; 3],
                    effect_visible: 0.0,
                    house: crate::ghost::NO_HOUSE,
                    hidden: 0,
                    params: [1.0, 1.0, 0.0, 0.0],
                    environment: [[0.0; 4]; 13],
                    look: [0.0; 4],
                    occlusion: [0; 4],
                });
            }
        }
        (primary, extra)
    }
    fn place_ghost(
        &self,
        player: &crate::playback::Playback,
        ghost: Option<&Ghost>,
        extra: &mut [Vec<Instance>],
    ) {
        if let Some(ghost) = ghost
            && let Some(slot) = self
                .static_models
                .iter()
                .rposition(|m| m.unit == ghost.unit)
        {
            let p = ghost.position;
            extra[slot].push(Instance {
                position: [p[0], FOOT + p[2], p[1]],
                rotation: view_rotation(rgenerals_sim::matrix::Matrix::from_yaw(
                    ghost.position,
                    ghost.angle,
                )),
                color: if ghost.legal {
                    [1.0; 3]
                } else {
                    [1.4, 0.4, 0.4]
                },
                effect_visible: 0.0,
                house: player.local.map_or(crate::ghost::NO_HOUSE, |p| {
                    crate::presentation::model_house(player, p, self.night())
                }),
                hidden: 0,
                params: [1.0, 1.0, 0.0, 0.0],
                environment: [[0.0; 4]; 13],
                look: [0.0; 4],
                occlusion: [0; 4],
            });
        }
    }
}

impl Fog {
    /// The texture's cell grid: the largest boundary's, at least the active one.
    fn size(&self) -> [u32; 2] {
        [0, 1].map(|i| self.capacity[i].max(self.counts[i]))
    }
}
/// W3DShroud's video texture: the cells start at texel (1, 1), with a ring of
/// border-level texels around them (`fillBorderShroudData`); clamped addressing
/// spreads that level over the whole map border. Without a cell grid nothing darkens.
fn padded_fog(fog: &Fog) -> Vec<u8> {
    let [w, h] = fog.counts.map(|c| c as usize);
    let stride = fog.size()[0] as usize + 2;
    let border = if fog.inv > 0.0 { fog.border } else { FOG_CLEAR };
    let mut out = vec![border; stride * (fog.size()[1] as usize + 2)];
    for y in 0..h {
        out[(y + 1) * stride + 1..][..w].copy_from_slice(&fog.pixels[y * w..][..w]);
    }
    out
}
/// ShroudTextureShader's texture transform: world origin shifted one cell for the
/// border texels, one cell per texel.
fn fog_transform(fog: &Fog) -> [f32; 4] {
    let cell = if fog.inv > 0.0 { 1.0 / fog.inv } else { 0.0 };
    [
        fog.lo[0] - cell,
        fog.lo[1] - cell,
        fog.inv / (fog.size()[0] + 2) as f32,
        fog.inv / (fog.size()[1] + 2) as f32,
    ]
}
fn write_fog(queue: &wgpu::Queue, texture: &wgpu::Texture, fog: &Fog) {
    queue.write_texture(
        texture.as_image_copy(),
        &padded_fog(fog),
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(fog.size()[0] + 2),
            rows_per_image: Some(fog.size()[1] + 2),
        },
        texture.size(),
    );
}

/// TerrainShader2Stage::updateNoise1, driven by W3DDisplay's unfrozen client
/// frames (the stock TheW3DFrameLengthInMsec is 1000 / 30 = 33).
#[derive(Default)]
pub struct Clouds {
    offset: [f32; 4],
}
impl Clouds {
    pub fn step(&mut self) {
        for (offset, rate) in self.offset[..2].iter_mut().zip([-0.02, -0.03]) {
            *offset += rate * 33.0 / 1000.0;
            while *offset < -1.0 {
                *offset += 1.0;
            }
        }
    }
}

pub(super) fn noise_texture_upload(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    noise: Option<&rgenerals_assets::texture::Image>,
    label: &str,
) -> wgpu::Texture {
    // White preserves terrain when the layer is disabled (including night clouds).
    let (nw, nh, top) = noise.map_or((1, 1, &[255u8; 4][..]), |i| {
        (i.width, i.height, i.rgba.as_slice())
    });
    let lower = noise.map_or(&[][..], |i| i.lower_mips.as_slice());
    let noise_texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size: wgpu::Extent3d {
            width: nw,
            height: nh,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1 + lower.len() as u32,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    for (level, pixels) in std::iter::once(top)
        .chain(lower.iter().map(Vec::as_slice))
        .enumerate()
    {
        let width = (nw >> level).max(1);
        let height = (nh >> level).max(1);
        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &noise_texture,
                mip_level: level as u32,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            pixels,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(width * 4),
                rows_per_image: Some(height),
            },
            wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
        );
    }
    noise_texture
}

/// The shared depth buffer: depth plus the stencil the volume shadows count in.
pub const DEPTH_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Depth24PlusStencil8;
/// The volume shadow vertex buffer's size.
const VOLUME_VERTICES: usize = 600_000;
/// Decal shadow vertices, indices and per-texture ranges.
/// Writes `new` at the start of `buffer` unless it repeats `last`.
fn write_changed<T: bytemuck::Pod>(
    queue: &wgpu::Queue,
    buffer: &wgpu::Buffer,
    last: &mut Vec<T>,
    new: &[T],
) {
    if bytemuck::cast_slice::<_, u8>(last) != bytemuck::cast_slice::<_, u8>(new) {
        queue.write_buffer(buffer, 0, bytemuck::cast_slice(new));
        last.clear();
        last.extend_from_slice(new);
    }
}
/// Decal vertices, indices and each texture's range; `true` ranges are
/// SHADOW_ALPHA_DECAL terrain decals, the rest multiplicative SHADOW_DECAL shadows.
type DecalMesh = (
    Vec<Vertex>,
    Vec<u32>,
    Vec<(String, std::ops::Range<u32>, bool)>,
);
/// The decal shadow buffer's size.
const DECAL_VERTICES: usize = 65536;
const DECAL_INDICES: usize = 3 * 65536;
pub struct ModelFrame<'a> {
    cloud_offset: [f32; 4],
    /// This frame's terrain dynamic lights.
    pulses: crate::light::Uniform,
    /// The scorch list's revision and marks, over these heights.
    scorches: (u32, &'a [crate::scorch::Mark]),
    heights: &'a HeightMap,
    /// The load-time cell diagonals (`getFlipState`) scorches split on.
    flips: &'a [bool],
    /// This frame's tree sway (`drawTrees`), frozen while paused.
    sway: crate::tree::SwayUniform,
    /// The live trees (pushed, toppled, sunk).
    forest: &'a crate::tree::Forest,
    pub props: Vec<Vec<Instance>>,
    /// The sky box around the camera while the scripts draw it.
    sky_box: Vec<Instance>,
    water_frame: u32,
    /// The logic's water polygons (script height changes).
    water: Option<&'a rgenerals_sim::pathfinding::Water>,
    /// m_showSoftWaterEdge.
    soft_water: bool,
    tracks: &'a crate::tracks::Tracks,
    /// The map's shore waves.
    waves: &'a crate::waves::Waves,
    bibs: &'a [[[f32; 3]; 4]],
    /// This frame's decal shadows: vertices, indices and per-texture ranges.
    decals: DecalMesh,
    /// This frame's shadow volume triangles (game client axes).
    volumes: Vec<[f32; 3]>,
    pub fog: &'a Fog,
    /// This frame's particle vertices and their batches.
    pub particles: (
        &'a [crate::particles::Vertex],
        &'a [crate::particles::Batch],
    ),
    /// Per static model: its per-actor pose vertices, when animated.
    pub extra_vertices: Vec<Option<&'a [crate::model::Vertex]>>,
    /// Each static model's pose revision (`None`: unknown, compare the vertices).
    pub extra_revisions: Vec<Option<u64>>,
    /// Each static model's region revisions and region length (`Uploads::pose`).
    pub extra_regions: Vec<(&'a [u64], usize)>,
    pub extra: &'a [Vec<Instance>],
    terrain: Option<TerrainFrame<'a>>,
    pub instances: &'a [Instance],
    pub vertices: Option<&'a [crate::model::Vertex]>,
}
#[cfg(test)]
impl ModelFrame<'_> {
    /// Bytes of the buffers written every frame regardless of change (uniforms,
    /// shadow decals and volumes, particles).
    /// Applies this frame's terrain write to a GPU copy at `written`; its bytes.
    pub fn write_terrain(&self, written: &mut Option<(u32, bool)>, copy: &mut Vec<u8>) -> usize {
        let Some(t) = &self.terrain else { return 0 };
        let bytes: &[u8] = bytemuck::cast_slice(t.vertices);
        copy.resize(bytes.len(), 0);
        let mut total = 0;
        for r in t.upload(*written) {
            let r = r.start * size_of::<Vertex>()..r.end * size_of::<Vertex>();
            copy[r.clone()].copy_from_slice(&bytes[r.clone()]);
            total += r.len();
        }
        *written = Some((t.revision, t.grid));
        total
    }
    pub fn streamed_bytes(&self) -> usize {
        size_of_val(&self.cloud_offset)
            + size_of_val(&self.pulses)
            + size_of_val(&self.sway)
            + size_of_val(self.decals.0.as_slice())
            + size_of_val(self.decals.1.as_slice())
            + size_of_val(self.volumes.as_slice())
            + size_of_val(self.particles.0)
            + 32 // Standing-water phase and color uniform.
    }
}
/// The terrain vertices a frame shows, and what changed since the previous revision.
pub struct TerrainFrame<'a> {
    revision: u32,
    vertices: &'a [Vertex],
    grid: bool,
    dirty: Option<(u32, Vec<std::ops::Range<usize>>)>,
}
impl TerrainFrame<'_> {
    /// The vertices to write over a GPU copy of `written` (revision, grid): none when
    /// current, the dirty ranges when one revision behind, else all.
    pub fn upload(&self, written: Option<(u32, bool)>) -> Vec<std::ops::Range<usize>> {
        match (written, &self.dirty) {
            (Some(w), _) if w == (self.revision, self.grid) => vec![],
            (Some(w), Some((base, ranges))) if w == (*base, self.grid) => ranges.clone(),
            _ => vec![std::ops::Range {
                start: 0,
                end: self.vertices.len(),
            }],
        }
    }
}
pub struct Gpu {
    cloud_uniform: wgpu::Buffer,
    pulse_uniform: wgpu::Buffer,
    scorch_pipeline: wgpu::RenderPipeline,
    scorch_bind: wgpu::BindGroup,
    scorch_vertices: wgpu::Buffer,
    scorch_indices: wgpu::Buffer,
    scorch_count: u32,
    scorch_revision: u32,
    sway_uniform: wgpu::Buffer,
    tree_pipeline: wgpu::RenderPipeline,
    tree_vertices: wgpu::Buffer,
    tree_indices: wgpu::Buffer,
    /// Per tree type: its texture's bind group and index range.
    tree_draws: Vec<(wgpu::BindGroup, std::ops::Range<u32>)>,
    tree_revision: u32,
    track_pipeline: wgpu::RenderPipeline,
    track_vertices: wgpu::Buffer,
    track_indices: wgpu::Buffer,
    /// TrackMarks texture bind groups by name.
    track_binds: std::collections::HashMap<String, wgpu::BindGroup>,
    /// This frame's tracks: texture and index range.
    track_draws: Vec<(String, std::ops::Range<u32>)>,
    /// WaterTracksRenderSystem: this frame's wave quads and their index count.
    wave_pipeline: wgpu::RenderPipeline,
    wave_vertices: wgpu::Buffer,
    wave_indices: wgpu::Buffer,
    wave_count: u32,
    /// W3DBibBuffer: this frame's red bib quads (six vertices each).
    bib_pipeline: wgpu::RenderPipeline,
    bib_vertices: wgpu::Buffer,
    bib_count: u32,
    track_revision: Option<u32>,
    decal_pipeline: wgpu::RenderPipeline,
    decal_vertices: wgpu::Buffer,
    decal_indices: wgpu::Buffer,
    decal_binds: std::collections::HashMap<String, wgpu::BindGroup>,
    decal_draws: Vec<(String, std::ops::Range<u32>, bool)>,
    /// `_PresetAlphaShader` for SHADOW_ALPHA_DECAL terrain decals.
    alpha_decal_pipeline: wgpu::RenderPipeline,
    /// renderShadows' increment and decrement passes.
    /// The volume passes with up to seven occluded colors, then with eight.
    volume_pipelines: [[wgpu::RenderPipeline; 2]; 2],
    occluded_clear_pipeline: wgpu::RenderPipeline,
    shadow_pipeline: wgpu::RenderPipeline,
    occluded_pipeline: wgpu::RenderPipeline,
    occluded_colors: wgpu::Buffer,
    volume_vertices: wgpu::Buffer,
    /// The decal and shadow volume geometry last written, so unchanged frames skip
    /// the transfer.
    written: (Vec<Vertex>, Vec<u32>, Vec<[f32; 3]>),
    volume_count: u32,
    road_vertices: wgpu::Buffer,
    road_indices: wgpu::Buffer,
    /// Road types in drawRoads order: texture bind group and index range.
    road_draws: Vec<(wgpu::BindGroup, std::ops::Range<u32>)>,
    particles: crate::particles::Gpu,
    fog_texture: wgpu::Texture,
    fog_counts: [u32; 2],
    fog_revision: u32,
    static_models: Vec<crate::model::Gpu>,
    props: Vec<crate::model::Gpu>,
    sky_box: Option<crate::model::Gpu>,
    bridge_pipeline: wgpu::RenderPipeline,
    bridge_vertices: wgpu::Buffer,
    bridge_indices: wgpu::Buffer,
    bridge_draws: Vec<(wgpu::BindGroup, std::ops::Range<u32>)>,
    water: crate::water::Gpu,
    terrain_identity: Option<(u32, bool)>,
    model: Option<crate::model::Gpu>,
    pipeline: wgpu::RenderPipeline,
    extra_blend_pipeline: wgpu::RenderPipeline,
    vertices: wgpu::Buffer,
    indices: wgpu::Buffer,
    uniform: wgpu::Buffer,
    lights: Lights,
    bind_group: wgpu::BindGroup,
    count: u32,
    base_count: u32,
    show_grid: bool,
    depth: wgpu::TextureView,
    texture_bind: wgpu::BindGroup,
    empty_bind: wgpu::BindGroup,
    /// The models' instance and pose writes; `recall` after each submit.
    pub belt: wgpu::util::StagingBelt,
}
impl Gpu {
    pub fn new(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        format: wgpu::TextureFormat,
        width: u32,
        height: u32,
        view: &View,
    ) -> Self {
        // The classification overlay is baked into vertices; G re-creates the GPU view.
        let hidden: Vec<Vertex>;
        let vertices = if view.show_grid {
            &view.plan.vertices
        } else {
            hidden = view
                .plan
                .vertices
                .iter()
                .map(|v| Vertex {
                    classification: -1.0,
                    ..*v
                })
                .collect();
            &hidden
        };
        let indices = &view.plan.indices;
        let model = view.model.as_ref().zip(view.model_plan.as_ref());
        let vertex_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("stock height vertices"),
            contents: bytemuck::cast_slice(vertices),
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
        });
        let index_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("terrain preview triangles"),
            contents: bytemuck::cast_slice(indices),
            usage: wgpu::BufferUsages::INDEX,
        });
        let uniform = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("presentation camera"),
            size: 19 * 16,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("terrain camera layout"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            }],
        });
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("terrain camera"),
            layout: &layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: uniform.as_entire_binding(),
            }],
        });
        let texture_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("terrain atlas layout"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 3,
                    visibility: wgpu::ShaderStages::VERTEX,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 4,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 5,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 6,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 7,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 8,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 9,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 10,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 11,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 12,
                    visibility: wgpu::ShaderStages::VERTEX,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 13,
                    visibility: wgpu::ShaderStages::VERTEX,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 14,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
            ],
        });
        // The fog texture exists from the first frame; its size is the shroud grid's.
        let fog_texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("local player shroud"),
            size: wgpu::Extent3d {
                width: view.fog.size()[0] + 2,
                height: view.fog.size()[1] + 2,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::R8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        write_fog(queue, &fog_texture, &view.fog);
        let fog_transform = fog_transform(&view.fog);
        let fog_uniform = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("fog transform"),
            contents: bytemuck::cast_slice(&fog_transform),
            usage: wgpu::BufferUsages::UNIFORM,
        });
        let (tw, th, rgba) = view
            .map
            .terrain_texture
            .as_ref()
            .map_or((1, 1, &[255u8; 4][..]), |a| {
                (a.width as u32, a.height as u32, a.rgba.as_slice())
            });
        let mips = atlas_mips(tw, th, rgba);
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("stock terrain base atlas"),
            size: wgpu::Extent3d {
                width: tw,
                height: th,
                depth_or_array_layers: 1,
            },
            mip_level_count: mips.len() as u32,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        for (level, (w, h, pixels)) in mips.iter().enumerate() {
            queue.write_texture(
                wgpu::TexelCopyTextureInfo {
                    texture: &texture,
                    mip_level: level as u32,
                    origin: wgpu::Origin3d::ZERO,
                    aspect: wgpu::TextureAspect::All,
                },
                pixels,
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(w * 4),
                    rows_per_image: Some(*h),
                },
                wgpu::Extent3d {
                    width: *w,
                    height: *h,
                    depth_or_array_layers: 1,
                },
            );
        }
        let filtering = view
            .map
            .terrain_texture
            .as_ref()
            .map(|a| a.filtering)
            .unwrap_or_default();
        let [base, primary, extra] = atlas_samplers(filtering).map(|d| device.create_sampler(&d));
        let fog_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("terrain shroud"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            ..Default::default()
        });
        let noise = view
            .map
            .terrain_texture
            .as_ref()
            .and_then(|a| a.macro_noise.as_ref())
            .map(|t| &t.image);
        let noise_texture = noise_texture_upload(device, queue, noise, "stock terrain macro noise");
        // TerrainShaderPixelShader: repeat, point minification and linear
        // magnification; TextureFilterClass's BEST mip filtering is point in
        // the stock bilinear WW3D::TextureFilter mode.
        let noise_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("terrain macro noise repeat"),
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::Repeat,
            min_filter: wgpu::FilterMode::Nearest,
            mag_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Nearest,
            ..Default::default()
        });
        let clouds = view
            .map
            .terrain_texture
            .as_ref()
            .and_then(|a| a.clouds.as_ref());
        let cloud_texture = noise_texture_upload(
            device,
            queue,
            clouds.map(|t| &t.image),
            "stock terrain clouds",
        );
        // TerrainShaderPixelShader's linear min/mag, CloudMapTerrainTextureClass's
        // FAST (point) mip mapping, with wrapping in both world-ground axes.
        let cloud_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("terrain cloud repeat"),
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::Repeat,
            min_filter: wgpu::FilterMode::Linear,
            mag_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Nearest,
            ..Default::default()
        });
        let cloud_uniform = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("terrain cloud offset"),
            contents: bytemuck::cast_slice(&[0.0f32; 4]),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });
        let shadow_rgb = crate::shadow::color(
            view.map
                .terrain
                .world
                .lighting
                .as_ref()
                .and_then(|l| l.shadow_color)
                .unwrap_or(crate::shadow::DEFAULT_COLOR),
        );
        let shadow_uniform = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("volume shadow color"),
            contents: bytemuck::cast_slice(&[shadow_rgb[0], shadow_rgb[1], shadow_rgb[2], 1.0]),
            usage: wgpu::BufferUsages::UNIFORM,
        });
        let sway_uniform = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("tree sway"),
            contents: bytemuck::cast_slice(&[[0.0f32; 4]; crate::tree::SWAY_TYPES + 1]),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });
        let pulse_uniform = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("terrain dynamic lights"),
            contents: bytemuck::cast_slice(&[[0.0f32; 4]; crate::light::MAX_ENABLED * 2 + 1]),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });
        // The scorch pass binds its own texture in the atlas slot.
        let make_bind = |label, first: &wgpu::TextureView| {
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some(label),
                layout: &texture_layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: wgpu::BindingResource::TextureView(first),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::Sampler(&base),
                    },
                    wgpu::BindGroupEntry {
                        binding: 2,
                        resource: wgpu::BindingResource::TextureView(
                            &fog_texture.create_view(&Default::default()),
                        ),
                    },
                    wgpu::BindGroupEntry {
                        binding: 3,
                        resource: fog_uniform.as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 4,
                        resource: wgpu::BindingResource::TextureView(
                            &noise_texture.create_view(&Default::default()),
                        ),
                    },
                    wgpu::BindGroupEntry {
                        binding: 5,
                        resource: wgpu::BindingResource::Sampler(&noise_sampler),
                    },
                    wgpu::BindGroupEntry {
                        binding: 6,
                        resource: wgpu::BindingResource::TextureView(
                            &cloud_texture.create_view(&Default::default()),
                        ),
                    },
                    wgpu::BindGroupEntry {
                        binding: 7,
                        resource: wgpu::BindingResource::Sampler(&cloud_sampler),
                    },
                    wgpu::BindGroupEntry {
                        binding: 8,
                        resource: cloud_uniform.as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 9,
                        resource: wgpu::BindingResource::Sampler(&primary),
                    },
                    wgpu::BindGroupEntry {
                        binding: 10,
                        resource: wgpu::BindingResource::Sampler(&extra),
                    },
                    wgpu::BindGroupEntry {
                        binding: 11,
                        resource: wgpu::BindingResource::Sampler(&fog_sampler),
                    },
                    wgpu::BindGroupEntry {
                        binding: 12,
                        resource: pulse_uniform.as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 13,
                        resource: sway_uniform.as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 14,
                        resource: shadow_uniform.as_entire_binding(),
                    },
                ],
            })
        };
        let texture_bind = make_bind("terrain atlas", &texture.create_view(&Default::default()));
        let scorch_texture = noise_texture_upload(
            device,
            queue,
            view.scorch_image.as_ref(),
            "terrain scorch marks",
        );
        let scorch_bind = make_bind(
            "terrain scorch marks",
            &scorch_texture.create_view(&Default::default()),
        );
        let (tree_vertices, tree_indices, tree_ranges) = view.forest.mesh();
        let tree_draws: Vec<_> = view
            .forest
            .types
            .iter()
            .zip(tree_ranges)
            .map(|((draw, _, image), range)| {
                let texture = noise_texture_upload(device, queue, image.as_ref(), &draw.texture);
                (
                    make_bind("tree texture", &texture.create_view(&Default::default())),
                    range,
                )
            })
            .collect();
        let tree_vertex_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("tree vertices"),
            size: (crate::tree::MAX_VERTICES * std::mem::size_of::<crate::tree::Vertex>()) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let tree_index_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("tree indices"),
            size: (crate::tree::MAX_INDICES * 4) as u64,
            usage: wgpu::BufferUsages::INDEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        queue.write_buffer(&tree_vertex_buffer, 0, bytemuck::cast_slice(&tree_vertices));
        queue.write_buffer(&tree_index_buffer, 0, bytemuck::cast_slice(&tree_indices));
        let (tree_vertices, tree_indices) = (tree_vertex_buffer, tree_index_buffer);
        let track_binds = view
            .track_images
            .iter()
            .map(|(name, image)| {
                let texture = noise_texture_upload(device, queue, Some(image), name);
                (
                    name.clone(),
                    make_bind("track texture", &texture.create_view(&Default::default())),
                )
            })
            .collect();
        let decal_binds = view
            .decal_images
            .iter()
            .map(|(name, image)| {
                let texture = noise_texture_upload(device, queue, Some(image), name);
                (
                    name.clone(),
                    make_bind("decal shadow", &texture.create_view(&Default::default())),
                )
            })
            .collect();
        let decal_vertices = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("decal shadows"),
            size: (DECAL_VERTICES * std::mem::size_of::<Vertex>()) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let decal_indices = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("decal shadow indices"),
            size: (DECAL_INDICES * 4) as u64,
            usage: wgpu::BufferUsages::INDEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let track_vertices = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("terrain tracks"),
            size: (crate::tracks::MAX_TRACKS
                * crate::tracks::MAX_EDGES
                * 2
                * std::mem::size_of::<Vertex>()) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let wave_vertices = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("shore waves"),
            size: (crate::waves::Waves::MAX_WAVES * 4 * std::mem::size_of::<Vertex>()) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let bib_vertices = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("faction bibs"),
            size: (MAX_BIBS * 6 * std::mem::size_of::<Vertex>()) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let wave_indices = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("shore wave indices"),
            size: (crate::waves::Waves::MAX_WAVES * 6 * 4) as u64,
            usage: wgpu::BufferUsages::INDEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let track_indices = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("terrain track indices"),
            size: (crate::tracks::MAX_TRACKS * (crate::tracks::MAX_EDGES - 1) * 6 * 4) as u64,
            usage: wgpu::BufferUsages::INDEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let (mut road_vertices, mut road_indices, mut road_draws) = (vec![], vec![], vec![]);
        let (roads, road_images) = &view.roads;
        for t in roads.draw_order() {
            let (v, i) = roads.type_mesh(roads.types[t].id);
            if i.is_empty() {
                continue;
            }
            let base = road_vertices.len() as u32;
            let start = road_indices.len() as u32;
            road_vertices.extend(v.iter().map(|v| {
                let (position, normal) = crate::road::lit(&view.map.terrain, v);
                Vertex {
                    position,
                    normal,
                    uv: v.uv,
                    blend_uv: v.uv,
                    blend_alpha: 1.0,
                    classification: -1.0,
                    local_light: crate::light::terrain_light(
                        &view.standard_lights,
                        crate::road::light_position(&view.map.terrain, v),
                        normal,
                    ),
                }
            }));
            road_indices.extend(i.iter().map(|k| k + base));
            let texture = noise_texture_upload(
                device,
                queue,
                road_images[t].as_ref(),
                &roads.types[t].texture,
            );
            road_draws.push((
                make_bind("road texture", &texture.create_view(&Default::default())),
                start..road_indices.len() as u32,
            ));
        }
        if road_vertices.is_empty() {
            road_vertices.push(Vertex {
                position: [0.0; 3],
                normal: [0.0, 1.0, 0.0],
                uv: [0.0; 2],
                blend_uv: [0.0; 2],
                blend_alpha: 0.0,
                classification: -1.0,
                local_light: [0.0; 3],
            });
            road_indices.extend([0u32; 3]);
        }
        let (bridge_mesh, bridge_images) = &view.bridges;
        let mut bridge_vertices: Vec<Vertex> = bridge_mesh
            .vertices
            .iter()
            .map(|v| Vertex {
                position: [v.position[0], v.position[2], v.position[1]],
                normal: [v.normal[0], v.normal[2], v.normal[1]],
                uv: v.uv,
                blend_uv: v.uv,
                blend_alpha: 1.0,
                classification: -1.0,
                local_light: [0.0; 3],
            })
            .collect();
        let mut bridge_indices = bridge_mesh.indices.clone();
        if bridge_vertices.is_empty() {
            bridge_vertices.push(road_vertices[0]);
            bridge_indices.extend([0u32; 3]);
        }
        let bridge_draws = bridge_images
            .iter()
            .filter(|(range, _)| !range.is_empty())
            .map(|(range, image)| {
                let texture = noise_texture_upload(device, queue, image.as_ref(), "bridge texture");
                (
                    make_bind("bridge texture", &texture.create_view(&Default::default())),
                    range.clone(),
                )
            })
            .collect();
        let bridge_vertices = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("bridge vertices"),
            contents: bytemuck::cast_slice(&bridge_vertices),
            usage: wgpu::BufferUsages::VERTEX,
        });
        let bridge_indices = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("bridge indices"),
            contents: bytemuck::cast_slice(&bridge_indices),
            usage: wgpu::BufferUsages::INDEX,
        });
        let road_vertices = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("road vertices"),
            contents: bytemuck::cast_slice(&road_vertices),
            usage: wgpu::BufferUsages::VERTEX,
        });
        let road_indices = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("road indices"),
            contents: bytemuck::cast_slice(&road_indices),
            usage: wgpu::BufferUsages::INDEX,
        });
        let scorch_vertices = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("terrain scorch vertices"),
            size: (crate::scorch::MAX_VERTICES * std::mem::size_of::<Vertex>()) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let scorch_indices = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("terrain scorch indices"),
            size: (crate::scorch::MAX_INDICES * 4) as u64,
            usage: wgpu::BufferUsages::INDEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let empty_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("unused model material slot"),
            entries: &[],
        });
        let empty_bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("terrain unused material slot"),
            layout: &empty_layout,
            entries: &[],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("terrain pipeline layout"),
            bind_group_layouts: &[Some(&layout), Some(&empty_layout), Some(&texture_layout)],
            immediate_size: 0,
        });
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("heightmap preview"),
            source: wgpu::ShaderSource::Wgsl(include_str!("terrain.wgsl").into()),
        });
        let vertex_layout = wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<Vertex>() as u64,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &VERTEX_ATTRIBUTES,
        };
        let make_pipeline = |vertex, entry, extra_blend: bool| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("terrain depth shaded"),
                layout: Some(&pipeline_layout),
                vertex: wgpu::VertexState {
                    module: &shader,
                    entry_point: Some(vertex),
                    compilation_options: Default::default(),
                    buffers: std::slice::from_ref(&vertex_layout),
                },
                primitive: Default::default(),
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: crate::terrain::DEPTH_FORMAT,
                    depth_write_enabled: Some(!extra_blend),
                    depth_compare: Some(if extra_blend {
                        wgpu::CompareFunction::LessEqual
                    } else {
                        wgpu::CompareFunction::Less
                    }),
                    stencil: Default::default(),
                    bias: Default::default(),
                }),
                multisample: Default::default(),
                fragment: Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point: Some(entry),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        format,
                        blend: extra_blend.then_some(wgpu::BlendState::ALPHA_BLENDING),
                        write_mask: wgpu::ColorWrites::COLOR,
                    })],
                }),
                multiview_mask: None,
                cache: None,
            })
        };
        let pipeline = make_pipeline(
            "vs_main",
            if view.map.terrain_texture.is_some() {
                "fs_terrain"
            } else {
                "fs_main"
            },
            false,
        );
        let extra_blend_pipeline = make_pipeline("vs_static", "fs_extra_blend", true);
        // drawBridges' detailAlphaShader: LEQUAL with depth writes, SRCALPHA/INVSRCALPHA,
        // alpha testing and no culling; static terrain light and the cloud stage.
        let bridge_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("map bridges"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_static"),
                compilation_options: Default::default(),
                buffers: std::slice::from_ref(&vertex_layout),
            },
            primitive: Default::default(),
            depth_stencil: Some(wgpu::DepthStencilState {
                format: crate::terrain::DEPTH_FORMAT,
                depth_write_enabled: Some(true),
                depth_compare: Some(wgpu::CompareFunction::LessEqual),
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_bridge"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::COLOR,
                })],
            }),
            multiview_mask: None,
            cache: None,
        });
        // W3DBibBuffer's SC_ALPHA_DETAIL: PASS_ALWAYS without depth writes, alpha
        // blended, two-sided, outside the shroud.
        let bib_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("faction bibs"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_bib"),
                compilation_options: Default::default(),
                buffers: std::slice::from_ref(&vertex_layout),
            },
            primitive: Default::default(),
            depth_stencil: Some(wgpu::DepthStencilState {
                format: crate::terrain::DEPTH_FORMAT,
                depth_write_enabled: Some(false),
                depth_compare: Some(wgpu::CompareFunction::Always),
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_bib"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::COLOR,
                })],
            }),
            multiview_mask: None,
            cache: None,
        });
        // drawScorches: _PresetAlphaShader, after the extra blends and before shroud.
        let scorch_pipeline = make_pipeline("vs_scorch", "fs_scorch", true);
        // TerrainTracksRenderObjClassSystem::flush: _PresetAlphaShader, PRELIT_DIFFUSE.
        let track_pipeline = make_pipeline("vs_track", "fs_track", true);
        // WaterTracksRenderSystem::flush: _PresetAlphaShader without culling,
        // PRELIT_DIFFUSE with white vertices, then the shroud.
        let wave_pipeline = make_pipeline("vs_wave", "fs_track", true);
        // renderShadows: volumes counted in the stencil without color or depth writes,
        // in two passes over every volume: camera-facing faces increment (D3DCULL_CW,
        // INCR), then the others decrement (D3DCULL_CCW, DECRSAT). A single two-sided
        // pass would lose decrements saturated at zero before their increment, leaving
        // ground seen through an airborne volume shaded. renderStencilShadows then
        // multiplies the frame by the shadow color where the count is at least 1.
        let volume_layout = wgpu::VertexBufferLayout {
            array_stride: 12,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &wgpu::vertex_attr_array![0 => Float32x3],
        };
        // Bits 4-6 hold an occluded player color, bit 7 a potential occluder: the
        // volumes count in bits 0-3 only where no player color is stored (the
        // original's GREATEREQUAL against the potential occluder bit).
        // With eight colors the clear pass leaves only the MSB on occluded player
        // pixels (stencil mask 0x80808080): the volumes count where it is clear.
        let face = |pass_op, eight| wgpu::StencilFaceState {
            compare: if eight {
                wgpu::CompareFunction::NotEqual
            } else {
                wgpu::CompareFunction::Equal
            },
            fail_op: wgpu::StencilOperation::Keep,
            depth_fail_op: wgpu::StencilOperation::Keep,
            pass_op,
        };
        let volume_pass = |cull, op, eight| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("shadow volumes"),
                layout: Some(&pipeline_layout),
                vertex: wgpu::VertexState {
                    module: &shader,
                    entry_point: Some("vs_volume"),
                    compilation_options: Default::default(),
                    buffers: std::slice::from_ref(&volume_layout),
                },
                primitive: wgpu::PrimitiveState {
                    front_face: crate::shadow::FRONT_FACE,
                    cull_mode: Some(cull),
                    ..Default::default()
                },
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: DEPTH_FORMAT,
                    depth_write_enabled: Some(false),
                    depth_compare: Some(wgpu::CompareFunction::LessEqual),
                    stencil: wgpu::StencilState {
                        front: face(op, eight),
                        back: face(op, eight),
                        read_mask: if eight { 0x80 } else { OCCLUDED_BITS },
                        write_mask: SHADOW_BITS,
                    },
                    bias: Default::default(),
                }),
                multisample: Default::default(),
                fragment: Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point: Some("fs_volume"),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        format,
                        blend: None,
                        write_mask: wgpu::ColorWrites::empty(),
                    })],
                }),
                multiview_mask: None,
                cache: None,
            })
        };
        let volume_pipelines = [false, true].map(|eight| {
            [
                volume_pass(
                    wgpu::Face::Back,
                    wgpu::StencilOperation::IncrementWrap,
                    eight,
                ),
                volume_pass(
                    wgpu::Face::Front,
                    wgpu::StencilOperation::DecrementClamp,
                    eight,
                ),
            ]
        });
        // renderStenciledPlayerColor(0, 0, TRUE) once eight colors show: pixels whose
        // stencil is above the bare occluder bit (an occluded player color) keep only
        // that bit, every other pixel is cleared, and nothing is drawn.
        let clear = wgpu::StencilFaceState {
            compare: wgpu::CompareFunction::Less,
            fail_op: wgpu::StencilOperation::Zero,
            depth_fail_op: wgpu::StencilOperation::Replace,
            pass_op: wgpu::StencilOperation::Replace,
        };
        let occluded_clear_pipeline =
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("behind building stencil clear"),
                layout: Some(&pipeline_layout),
                vertex: wgpu::VertexState {
                    module: &shader,
                    entry_point: Some("vs_shadow"),
                    compilation_options: Default::default(),
                    buffers: &[],
                },
                primitive: Default::default(),
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: DEPTH_FORMAT,
                    depth_write_enabled: Some(false),
                    depth_compare: Some(wgpu::CompareFunction::Never),
                    stencil: wgpu::StencilState {
                        front: clear,
                        back: clear,
                        read_mask: 0xff,
                        write_mask: 0xff,
                    },
                    bias: Default::default(),
                }),
                multisample: Default::default(),
                fragment: Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point: Some("fs_volume"),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        format,
                        blend: None,
                        write_mask: wgpu::ColorWrites::empty(),
                    })],
                }),
                multiview_mask: None,
                cache: None,
            });
        let shaded = wgpu::StencilFaceState {
            compare: wgpu::CompareFunction::LessEqual,
            fail_op: wgpu::StencilOperation::Keep,
            depth_fail_op: wgpu::StencilOperation::Keep,
            pass_op: wgpu::StencilOperation::Keep,
        };
        let shadow_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("stencil shadows"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_shadow"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            primitive: Default::default(),
            depth_stencil: Some(wgpu::DepthStencilState {
                format: DEPTH_FORMAT,
                depth_write_enabled: Some(false),
                depth_compare: Some(wgpu::CompareFunction::Always),
                stencil: wgpu::StencilState {
                    front: shaded,
                    back: shaded,
                    read_mask: SHADOW_BITS,
                    write_mask: 0,
                },
                bias: Default::default(),
            }),
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_shadow"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: Some(wgpu::BlendState {
                        color: wgpu::BlendComponent {
                            src_factor: wgpu::BlendFactor::Dst,
                            dst_factor: wgpu::BlendFactor::Zero,
                            operation: wgpu::BlendOperation::Add,
                        },
                        alpha: wgpu::BlendComponent::OVER,
                    }),
                    write_mask: wgpu::ColorWrites::COLOR,
                })],
            }),
            multiview_mask: None,
            cache: None,
        });
        // renderStenciledPlayerColor: a screen quad of each occluded player's color
        // (alpha 0.5, blended) where the stencil holds that color and the occluder bit.
        let equal = wgpu::StencilFaceState {
            compare: wgpu::CompareFunction::Equal,
            fail_op: wgpu::StencilOperation::Keep,
            depth_fail_op: wgpu::StencilOperation::Keep,
            pass_op: wgpu::StencilOperation::Keep,
        };
        let occluded_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("behind building markers"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_occluded"),
                compilation_options: Default::default(),
                buffers: &[wgpu::VertexBufferLayout {
                    array_stride: 16,
                    step_mode: wgpu::VertexStepMode::Instance,
                    attributes: &wgpu::vertex_attr_array![0 => Float32x4],
                }],
            },
            primitive: Default::default(),
            depth_stencil: Some(wgpu::DepthStencilState {
                format: DEPTH_FORMAT,
                depth_write_enabled: Some(false),
                depth_compare: Some(wgpu::CompareFunction::Always),
                stencil: wgpu::StencilState {
                    front: equal,
                    back: equal,
                    read_mask: 0xff,
                    write_mask: 0,
                },
                bias: Default::default(),
            }),
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_occluded"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::COLOR,
                })],
            }),
            multiview_mask: None,
            cache: None,
        });
        let occluded_colors = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("behind building marker colors"),
            size: (MAX_OCCLUDED_COLORS * 16) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let volume_vertices = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("shadow volume vertices"),
            size: (VOLUME_VERTICES * 12) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        // flushDecals' SHADOW_DECAL: _PresetMultiplicativeShader (dst * texture).
        let decal_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("decal shadows"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_static"),
                compilation_options: Default::default(),
                buffers: std::slice::from_ref(&vertex_layout),
            },
            primitive: Default::default(),
            depth_stencil: Some(wgpu::DepthStencilState {
                format: crate::terrain::DEPTH_FORMAT,
                depth_write_enabled: Some(false),
                depth_compare: Some(wgpu::CompareFunction::LessEqual),
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_decal"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: Some(wgpu::BlendState {
                        color: wgpu::BlendComponent {
                            src_factor: wgpu::BlendFactor::Zero,
                            dst_factor: wgpu::BlendFactor::Src,
                            operation: wgpu::BlendOperation::Add,
                        },
                        alpha: wgpu::BlendComponent::OVER,
                    }),
                    write_mask: wgpu::ColorWrites::COLOR,
                })],
            }),
            multiview_mask: None,
            cache: None,
        });
        let alpha_decal_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("terrain decals"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_static"),
                compilation_options: Default::default(),
                buffers: std::slice::from_ref(&vertex_layout),
            },
            primitive: Default::default(),
            depth_stencil: Some(wgpu::DepthStencilState {
                format: crate::terrain::DEPTH_FORMAT,
                depth_write_enabled: Some(false),
                depth_compare: Some(wgpu::CompareFunction::LessEqual),
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_alpha_decal"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::COLOR,
                })],
            }),
            multiview_mask: None,
            cache: None,
        });
        // drawTrees' detailAlphaShader: LEQUAL with depth writes, SRCALPHA/INVSRCALPHA
        // and alpha testing (in fs_tree), modulated by the shroud.
        let tree_layout = wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<crate::tree::Vertex>() as u64,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &crate::tree::VERTEX_ATTRIBUTES,
        };
        let tree_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("map trees"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_tree"),
                compilation_options: Default::default(),
                buffers: std::slice::from_ref(&tree_layout),
            },
            primitive: Default::default(),
            depth_stencil: Some(wgpu::DepthStencilState {
                format: crate::terrain::DEPTH_FORMAT,
                depth_write_enabled: Some(true),
                depth_compare: Some(wgpu::CompareFunction::LessEqual),
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_tree"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::COLOR,
                })],
            }),
            multiview_mask: None,
            cache: None,
        });
        let mut shared = crate::model::Shared::default();
        let model = model.map(|(m, plan)| {
            crate::model::Gpu::new(
                device,
                queue,
                format,
                (&layout, &texture_layout),
                &shader,
                &mut shared,
                (m, plan),
                (
                    &view.house_colors,
                    view.primary_units
                        .as_ref()
                        .and_then(|u| u.first())
                        .and_then(|u| view.occlusion.get(u))
                        .copied()
                        .unwrap_or(0),
                ),
            )
        });
        Self {
            belt: wgpu::util::StagingBelt::new(device.clone(), 1 << 20),
            particles: crate::particles::Gpu::new(
                device,
                queue,
                format,
                &layout,
                &view.particle_images,
            ),
            fog_counts: view.fog.size(),
            fog_revision: view.fog.revision,
            fog_texture,
            static_models: view
                .static_models
                .iter()
                .map(|m| {
                    crate::model::Gpu::new(
                        device,
                        queue,
                        format,
                        (&layout, &texture_layout),
                        &shader,
                        &mut shared,
                        (&m.model, &m.plan),
                        (
                            &view.house_colors,
                            view.occlusion.get(&m.unit).copied().unwrap_or(0),
                        ),
                    )
                })
                .collect(),
            props: view
                .props
                .kinds
                .iter()
                .map(|m| {
                    crate::model::Gpu::new(
                        device,
                        queue,
                        format,
                        (&layout, &texture_layout),
                        &shader,
                        &mut shared,
                        (&m.model, &m.plan),
                        (&[], 0),
                    )
                })
                .collect(),
            sky_box: view.sky_box.as_ref().map(|s| {
                crate::model::Gpu::new(
                    device,
                    queue,
                    format,
                    (&layout, &texture_layout),
                    &shader,
                    &mut shared,
                    (&s.kind.model, &s.kind.plan),
                    (&[], 0),
                )
            }),
            water: crate::water::Gpu::new(
                device,
                queue,
                format,
                (&layout, &texture_layout),
                (
                    &view.water,
                    &view.map.terrain,
                    view.map
                        .terrain_texture
                        .as_ref()
                        .map_or(&[], |a| a.cell_flips.as_slice()),
                ),
            ),
            terrain_identity: None,
            model,
            cloud_uniform,
            pulse_uniform,
            scorch_pipeline,
            scorch_bind,
            scorch_vertices,
            scorch_indices,
            scorch_count: 0,
            scorch_revision: 0,
            sway_uniform,
            bridge_pipeline,
            bridge_vertices,
            bridge_indices,
            bridge_draws,
            tree_pipeline,
            tree_vertices,
            tree_indices,
            tree_draws,
            tree_revision: view.forest.revision,
            track_pipeline,
            wave_pipeline,
            wave_vertices,
            wave_indices,
            wave_count: 0,
            bib_pipeline,
            bib_vertices,
            bib_count: 0,
            track_vertices,
            track_indices,
            track_binds,
            track_draws: vec![],
            track_revision: None,
            decal_pipeline,
            alpha_decal_pipeline,
            decal_vertices,
            decal_indices,
            decal_binds,
            decal_draws: vec![],
            volume_pipelines,
            occluded_clear_pipeline,
            shadow_pipeline,
            occluded_pipeline,
            occluded_colors,
            volume_vertices,
            written: Default::default(),
            volume_count: 0,
            road_vertices,
            road_indices,
            road_draws,
            texture_bind,
            empty_bind,
            pipeline,
            extra_blend_pipeline,
            vertices: vertex_buffer,
            indices: index_buffer,
            uniform,
            lights: lights(&view.map.terrain),
            bind_group,
            count: indices.len() as u32,
            base_count: view.plan.base_index_count as u32,
            show_grid: view.show_grid,
            depth: Self::depth(device, width, height),
        }
    }
    fn depth(device: &wgpu::Device, width: u32, height: u32) -> wgpu::TextureView {
        device
            .create_texture(&wgpu::TextureDescriptor {
                label: Some("terrain depth"),
                size: wgpu::Extent3d {
                    width,
                    height,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: crate::terrain::DEPTH_FORMAT,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
                view_formats: &[],
            })
            .create_view(&Default::default())
    }
    pub fn resize(&mut self, device: &wgpu::Device, width: u32, height: u32) {
        self.depth = Self::depth(device, width, height);
    }
    pub fn draw(
        &mut self,
        encoder: &mut wgpu::CommandEncoder,
        context: (&wgpu::Device, &wgpu::Queue),
        (view, target): (&wgpu::TextureView, Option<&wgpu::Texture>),
        camera: &Camera,
        model_frame: ModelFrame<'_>,
        laps: &mut crate::perf::Laps,
    ) {
        laps.lap("encode");
        let (device, queue) = context;
        let ModelFrame {
            cloud_offset,
            pulses,
            scorches: (scorch_revision, marks),
            heights,
            flips,
            sway,
            forest,
            props,
            sky_box,
            water_frame,
            water,
            soft_water,
            tracks,
            waves,
            bibs,
            decals,
            volumes,
            particles: (particle_vertices, particle_batches),
            extra_vertices,
            extra_revisions,
            extra_regions,
            fog,
            instances,
            extra,
            terrain,
            vertices: animation_vertices,
        } = model_frame;
        queue.write_buffer(&self.cloud_uniform, 0, bytemuck::cast_slice(&cloud_offset));
        queue.write_buffer(&self.pulse_uniform, 0, bytemuck::cast_slice(&pulses));
        queue.write_buffer(&self.sway_uniform, 0, bytemuck::cast_slice(&sway));
        write_changed(queue, &self.decal_vertices, &mut self.written.0, &decals.0);
        write_changed(queue, &self.decal_indices, &mut self.written.1, &decals.1);
        self.decal_draws = decals.2;
        write_changed(queue, &self.volume_vertices, &mut self.written.2, &volumes);
        self.volume_count = volumes.len() as u32;
        if self.track_revision != Some(tracks.revision) {
            let (v, i, draws) = tracks.mesh();
            let v: Vec<Vertex> = v
                .iter()
                .map(|(p, uv, a)| Vertex {
                    position: [p[0], p[2], p[1]],
                    normal: [0.0, 1.0, 0.0],
                    uv: *uv,
                    blend_uv: *uv,
                    blend_alpha: *a,
                    classification: -1.0,
                    local_light: [0.0; 3],
                })
                .collect();
            queue.write_buffer(&self.track_vertices, 0, bytemuck::cast_slice(&v));
            queue.write_buffer(&self.track_indices, 0, bytemuck::cast_slice(&i));
            self.track_draws = draws;
            self.track_revision = Some(tracks.revision);
        }
        // W3DBibBuffer::addBib: corners 0..3 with UVs (0,1) (1,1) (1,0) (0,0),
        // triangles 0 1 2 and 0 2 3.
        const BIB_UV: [[f32; 2]; 4] = [[0.0, 1.0], [1.0, 1.0], [1.0, 0.0], [0.0, 0.0]];
        let v: Vec<Vertex> = bibs
            .iter()
            .take(MAX_BIBS)
            .flat_map(|c| [0, 1, 2, 0, 2, 3].map(|k| (c[k], BIB_UV[k])))
            .map(|(p, uv)| Vertex {
                position: [p[0], p[2], p[1]],
                normal: [0.0, 1.0, 0.0],
                uv,
                blend_uv: uv,
                blend_alpha: 1.0,
                classification: -1.0,
                local_light: [0.0; 3],
            })
            .collect();
        queue.write_buffer(&self.bib_vertices, 0, bytemuck::cast_slice(&v));
        self.bib_count = v.len() as u32;
        self.wave_count = 0;
        if !waves.is_empty() && self.water.shows_waves(soft_water) {
            let (v, i) = waves.mesh(|x, y| water.and_then(|w| w.height(x, y)));
            let v: Vec<Vertex> = v
                .iter()
                .map(|(p, uv, a)| Vertex {
                    position: [p[0], p[2], p[1]],
                    normal: [0.0, 1.0, 0.0],
                    uv: *uv,
                    blend_uv: *uv,
                    blend_alpha: *a,
                    classification: -1.0,
                    local_light: [0.0; 3],
                })
                .collect();
            queue.write_buffer(&self.wave_vertices, 0, bytemuck::cast_slice(&v));
            queue.write_buffer(&self.wave_indices, 0, bytemuck::cast_slice(&i));
            self.wave_count = i.len() as u32;
        }
        if forest.revision != self.tree_revision && forest.types.len() == self.tree_draws.len() {
            let (vertices, indices, ranges) = forest.mesh();
            queue.write_buffer(&self.tree_vertices, 0, bytemuck::cast_slice(&vertices));
            queue.write_buffer(&self.tree_indices, 0, bytemuck::cast_slice(&indices));
            for ((_, range), new) in self.tree_draws.iter_mut().zip(ranges) {
                *range = new;
            }
            self.tree_revision = forest.revision;
        }
        if scorch_revision != self.scorch_revision {
            let (vertices, indices) = crate::scorch::mesh(marks, heights, flips);
            let vertices: Vec<Vertex> = vertices
                .iter()
                .map(|v| Vertex {
                    position: [v.position[0], v.position[2], v.position[1]],
                    normal: [0.0, 1.0, 0.0],
                    uv: v.uv,
                    blend_uv: [0.0; 2],
                    blend_alpha: 0.0,
                    classification: -1.0,
                    local_light: [0.0; 3],
                })
                .collect();
            queue.write_buffer(&self.scorch_vertices, 0, bytemuck::cast_slice(&vertices));
            queue.write_buffer(&self.scorch_indices, 0, bytemuck::cast_slice(&indices));
            self.scorch_count = indices.len() as u32;
            self.scorch_revision = scorch_revision;
        }
        if let Some(t) = &terrain {
            for range in t.upload(self.terrain_identity) {
                let vertices: Vec<_> = t.vertices[range.clone()]
                    .iter()
                    .map(|v| Vertex {
                        classification: if t.grid { v.classification } else { -1.0 },
                        ..*v
                    })
                    .collect();
                let offset = (range.start * size_of::<Vertex>()) as u64;
                queue.write_buffer(&self.vertices, offset, bytemuck::cast_slice(&vertices));
            }
            self.terrain_identity = Some((t.revision, t.grid));
            self.show_grid = t.grid;
        }
        if fog.revision != self.fog_revision && fog.size() == self.fog_counts {
            write_fog(queue, &self.fog_texture, fog);
            self.fog_revision = fog.revision;
        }
        self.water
            .update(queue, (water_frame, soft_water), heights, flips, water);
        let writer = &mut crate::model::Writer {
            belt: &mut self.belt,
            encoder,
        };
        for (m, instances) in self.props.iter_mut().zip(&props) {
            m.update_instances(writer, instances);
        }
        if let Some(m) = self.sky_box.as_mut() {
            m.update_instances(writer, &sky_box);
        }
        for (m, instances) in self.static_models.iter_mut().zip(extra) {
            m.update_instances(writer, instances);
        }
        for (((m, vertices), revision), regions) in self
            .static_models
            .iter_mut()
            .zip(&extra_vertices)
            .zip(extra_revisions)
            .zip(extra_regions)
        {
            if let Some(vertices) = vertices {
                m.update_pose(device, writer, vertices, revision, regions);
            }
        }
        queue.write_buffer(
            &self.uniform,
            0,
            bytemuck::cast_slice(&camera.uniform(&self.lights)),
        );
        if let Some(model) = &mut self.model {
            model.update_instances(writer, instances);
            if let Some(vertices) = animation_vertices {
                model.update_pose(device, writer, vertices, None, (&[], 0));
            }
        }
        self.belt.finish();
        self.particles.upload(device, queue, particle_vertices);
        // Visibility_Check only sees the render objects the camera does not cull.
        let occluded = occluded_colors(
            (self.static_models.iter().zip(extra))
                .flat_map(|(m, is)| is.iter().filter(move |i| m.sees(i, camera)))
                .chain(
                    (self.model.iter())
                        .flat_map(|m| instances.iter().filter(move |i| m.sees(i, camera))),
                ),
        );
        let colors: Vec<[f32; 4]> = occluded.iter().map(|(_, c)| *c).collect();
        queue.write_buffer(&self.occluded_colors, 0, bytemuck::cast_slice(&colors));
        laps.lap("upload");
        // Smudges need the scene rendered to a texture (ScreenDefaultFilter).
        let smudge_target = target.filter(|_| particle_batches.iter().any(|b| b.smudge));
        let depth_store = if smudge_target.is_some() {
            wgpu::StoreOp::Store
        } else {
            wgpu::StoreOp::Discard
        };
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("stock height terrain"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Load,
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: &self.depth,
                depth_ops: Some(wgpu::Operations {
                    load: wgpu::LoadOp::Clear(1.0),
                    store: depth_store,
                }),
                stencil_ops: Some(wgpu::Operations {
                    load: wgpu::LoadOp::Clear(0),
                    store: wgpu::StoreOp::Discard,
                }),
            }),
            ..Default::default()
        });
        // The tactical view's viewport: the display's top rows (`W3DView::setHeight`).
        pass.set_viewport(0.0, 0.0, camera.screen[0], camera.view_pixels(), 0.0, 1.0);
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(1, &self.empty_bind, &[]);
        pass.set_bind_group(2, &self.texture_bind, &[]);
        pass.set_bind_group(0, &self.bind_group, &[]);
        pass.set_vertex_buffer(0, self.vertices.slice(..));
        pass.set_index_buffer(self.indices.slice(..), wgpu::IndexFormat::Uint32);
        pass.draw_indexed(0..self.base_count, 0, 0..1);
        if !self.show_grid && self.count > self.base_count {
            // renderExtraBlendTiles follows the primary terrain passes, with
            // SRCALPHA/INVSRCALPHA, LESSEQUAL and depth writes disabled.
            pass.set_pipeline(&self.extra_blend_pipeline);
            pass.draw_indexed(self.base_count..self.count, 0, 0..1);
        }
        if !self.show_grid && !self.road_draws.is_empty() {
            // drawRoads: RoadShader2Stage (texture, static light, cloud and noise),
            // alpha blended without depth writes, by stacking order.
            pass.set_pipeline(&self.extra_blend_pipeline);
            pass.set_vertex_buffer(0, self.road_vertices.slice(..));
            pass.set_index_buffer(self.road_indices.slice(..), wgpu::IndexFormat::Uint32);
            for (bind, range) in &self.road_draws {
                pass.set_bind_group(2, bind, &[]);
                pass.draw_indexed(range.clone(), 0, 0..1);
            }
            pass.set_bind_group(2, &self.texture_bind, &[]);
        }
        if !self.show_grid && self.scorch_count > 0 {
            pass.set_pipeline(&self.scorch_pipeline);
            pass.set_bind_group(2, &self.scorch_bind, &[]);
            pass.set_vertex_buffer(0, self.scorch_vertices.slice(..));
            pass.set_index_buffer(self.scorch_indices.slice(..), wgpu::IndexFormat::Uint32);
            pass.draw_indexed(0..self.scorch_count, 0, 0..1);
            pass.set_bind_group(2, &self.texture_bind, &[]);
        }
        if !self.show_grid && !self.bridge_draws.is_empty() {
            pass.set_pipeline(&self.bridge_pipeline);
            pass.set_vertex_buffer(0, self.bridge_vertices.slice(..));
            pass.set_index_buffer(self.bridge_indices.slice(..), wgpu::IndexFormat::Uint32);
            for (bind, range) in &self.bridge_draws {
                pass.set_bind_group(2, bind, &[]);
                pass.draw_indexed(range.clone(), 0, 0..1);
            }
            pass.set_bind_group(2, &self.texture_bind, &[]);
        }
        // W3DBibBuffer::renderBibs follows the bridges and waypoints.
        if !self.show_grid
            && self.bib_count != 0
            && let Some(bind) = self.track_binds.get(BIB_TEXTURE)
        {
            pass.set_pipeline(&self.bib_pipeline);
            pass.set_bind_group(2, bind, &[]);
            pass.set_vertex_buffer(0, self.bib_vertices.slice(..));
            pass.draw(0..self.bib_count, 0..1);
            pass.set_bind_group(2, &self.texture_bind, &[]);
        }
        if !self.show_grid && !self.track_draws.is_empty() {
            pass.set_pipeline(&self.track_pipeline);
            pass.set_vertex_buffer(0, self.track_vertices.slice(..));
            pass.set_index_buffer(self.track_indices.slice(..), wgpu::IndexFormat::Uint32);
            for (name, range) in &self.track_draws {
                if let Some(bind) = self.track_binds.get(name) {
                    pass.set_bind_group(2, bind, &[]);
                    pass.draw_indexed(range.clone(), 0, 0..1);
                }
            }
            pass.set_bind_group(2, &self.texture_bind, &[]);
        }
        if !self.show_grid && !self.decal_draws.is_empty() {
            pass.set_vertex_buffer(0, self.decal_vertices.slice(..));
            pass.set_index_buffer(self.decal_indices.slice(..), wgpu::IndexFormat::Uint32);
            for (name, range, alpha) in &self.decal_draws {
                if let Some(bind) = self.decal_binds.get(name) {
                    pass.set_pipeline(if *alpha {
                        &self.alpha_decal_pipeline
                    } else {
                        &self.decal_pipeline
                    });
                    pass.set_bind_group(2, bind, &[]);
                    pass.draw_indexed(range.clone(), 0, 0..1);
                }
            }
            pass.set_bind_group(2, &self.texture_bind, &[]);
        }
        if !self.show_grid {
            self.water.draw_shores(&mut pass);
            pass.set_bind_group(1, &self.empty_bind, &[]);
        }
        if !self.show_grid && !self.tree_draws.is_empty() {
            pass.set_pipeline(&self.tree_pipeline);
            pass.set_vertex_buffer(0, self.tree_vertices.slice(..));
            pass.set_index_buffer(self.tree_indices.slice(..), wgpu::IndexFormat::Uint32);
            for (bind, range) in &self.tree_draws {
                pass.set_bind_group(2, bind, &[]);
                pass.draw_indexed(range.clone(), 0, 0..1);
            }
            pass.set_bind_group(2, &self.texture_bind, &[]);
        }
        for (m, instances) in self.props.iter().zip(&props) {
            m.draw(&mut pass, instances, false, camera);
        }
        // flushOccludedObjectsIntoStencil (UseBehindBuildingMarker): the potential
        // occludees by player, writing its color index, then the other objects, then
        // the potential occluders setting the occluder bit, then each player's marker.
        let primary_posed = animation_vertices
            .is_some_and(|v| v.len() > self.model.as_ref().map_or(0, |m| m.vertex_count()));
        let mut models: Vec<(&crate::model::Gpu, &[Instance], bool)> = self
            .static_models
            .iter()
            .zip(extra)
            .zip(&extra_vertices)
            .map(|((m, instances), vertices)| {
                // Never index past the pose regions uploaded this frame.
                let count = match vertices {
                    Some(v) => instances.len().min(v.len() / m.vertex_count().max(1)),
                    None => instances.len(),
                };
                (m, &instances[..count], vertices.is_some())
            })
            .collect();
        if let Some(m) = &self.model {
            models.push((m, instances, primary_posed));
        }
        for &(m, instances, posed) in models.iter().filter(|(m, ..)| m.occlusion == OCCLUDEE) {
            for (k, (p, _)) in occluded.iter().enumerate() {
                pass.set_stencil_reference(occluded_stencil(k));
                m.draw_where(&mut pass, instances, posed, camera, |i| {
                    i.occlusion == [OCCLUDEE, *p, 0, 0]
                });
                m.draw_translucent_stencil(&mut pass, instances, posed, camera, |i| {
                    i.occlusion == [OCCLUDEE, *p, 1, 0]
                });
            }
            pass.set_stencil_reference(0);
            m.draw_where(&mut pass, instances, posed, camera, |i| {
                i.occlusion[0] != OCCLUDEE || !occluded.iter().any(|(p, _)| *p == i.occlusion[1])
            });
        }
        for &(m, instances, posed) in models.iter().filter(|(m, ..)| m.occlusion == 0) {
            m.draw(&mut pass, instances, posed, camera);
        }
        // A ghost or translucent structure is no occluder: it clears the bit instead.
        for &(m, instances, posed) in models.iter().filter(|(m, ..)| m.occlusion == OCCLUDER) {
            pass.set_stencil_reference(0xff);
            m.draw_where(&mut pass, instances, posed, camera, |i| {
                i.occlusion[0] == OCCLUDER
            });
            pass.set_stencil_reference(0);
            m.draw_where(&mut pass, instances, posed, camera, |i| {
                i.occlusion[0] != OCCLUDER
            });
        }
        // `numVisiblePlayerColors >= 8 && m_useShadowVolumes`.
        let eight = occluded.len() >= MAX_OCCLUDED_COLORS;
        if !occluded.is_empty() {
            pass.set_pipeline(&self.occluded_pipeline);
            pass.set_vertex_buffer(0, self.occluded_colors.slice(..));
            for k in 0..occluded.len() {
                pass.set_stencil_reference(occluded_stencil(k) | 0x80);
                pass.draw(0..3, k as u32..k as u32 + 1);
            }
            if eight && self.volume_count > 0 {
                pass.set_pipeline(&self.occluded_clear_pipeline);
                pass.set_stencil_reference(0x80);
                pass.draw(0..3, 0..1);
            }
        }
        pass.set_stencil_reference(0);
        // flushTranslucentObjects: stealth's translucent and heat vision copies.
        for ((m, instances), vertices) in self.static_models.iter().zip(extra).zip(&extra_vertices)
        {
            let count = match vertices {
                Some(v) => instances.len().min(v.len() / m.vertex_count().max(1)),
                None => instances.len(),
            };
            m.draw_copies(&mut pass, &instances[..count], vertices.is_some(), camera);
        }
        if let Some(m) = &self.model {
            m.draw_copies(
                &mut pass,
                instances,
                animation_vertices
                    .is_some_and(|v| v.len() > self.model.as_ref().unwrap().vertex_count()),
                camera,
            );
        }
        if !self.show_grid && self.volume_count > 0 {
            pass.set_bind_group(0, &self.bind_group, &[]);
            pass.set_bind_group(1, &self.empty_bind, &[]);
            pass.set_bind_group(2, &self.texture_bind, &[]);
            pass.set_vertex_buffer(0, self.volume_vertices.slice(..));
            if eight {
                pass.set_stencil_reference(0x80);
            }
            for pipeline in &self.volume_pipelines[usize::from(eight)] {
                pass.set_pipeline(pipeline);
                pass.draw(0..self.volume_count, 0..1);
            }
            pass.set_pipeline(&self.shadow_pipeline);
            pass.set_stencil_reference(1);
            pass.draw(0..3, 0..1);
        }
        if !self.show_grid {
            pass.set_bind_group(0, &self.bind_group, &[]);
            pass.set_bind_group(2, &self.texture_bind, &[]);
            self.water.draw(&mut pass);
            if let Some(m) = &self.sky_box {
                m.draw(&mut pass, &sky_box, false, camera);
                pass.set_bind_group(0, &self.bind_group, &[]);
            }
            // W3DWater::render flushes the shore waves after the sky box.
            if self.wave_count != 0
                && let Some(bind) = self.track_binds.get(crate::waves::TEXTURE)
            {
                pass.set_bind_group(1, &self.empty_bind, &[]);
                pass.set_pipeline(&self.wave_pipeline);
                pass.set_bind_group(2, bind, &[]);
                pass.set_vertex_buffer(0, self.wave_vertices.slice(..));
                pass.set_index_buffer(self.wave_indices.slice(..), wgpu::IndexFormat::Uint32);
                pass.draw_indexed(0..self.wave_count, 0, 0..1);
                pass.set_bind_group(2, &self.texture_bind, &[]);
            }
        }
        // W3DParticleSystemManager renders after the scene's objects.
        pass.set_bind_group(0, &self.bind_group, &[]);
        self.particles.draw(&mut pass, particle_batches);
        drop(pass);
        // W3DSmudgeManager::render after the particles: the smudges resample the scene
        // drawn so far, depth tested against it.
        if let Some(target) = smudge_target {
            self.particles.copy_background(device, encoder, target);
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("heat smudges"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Load,
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &self.depth,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Load,
                        store: wgpu::StoreOp::Discard,
                    }),
                    stencil_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Load,
                        store: wgpu::StoreOp::Discard,
                    }),
                }),
                ..Default::default()
            });
            pass.set_viewport(0.0, 0.0, camera.screen[0], camera.view_pixels(), 0.0, 1.0);
            pass.set_bind_group(0, &self.bind_group, &[]);
            self.particles.draw_smudges(&mut pass, particle_batches);
        }
    }
}

#[cfg(test)]
mod tests {
    /// Source-derived playerIndexToColorIndex: color indices 1-8 with their four bits
    /// flipped, shifted into bits 3-6; only the eighth reaches the volume count bits.
    #[test]
    fn occluded_colors_flip_their_index_bits_and_the_eighth_takes_bit_three() {
        let refs: Vec<u32> = (0..super::MAX_OCCLUDED_COLORS)
            .map(super::occluded_stencil)
            .collect();
        assert_eq!(refs, [0x40, 0x20, 0x60, 0x10, 0x50, 0x30, 0x70, 0x08]);
        assert!(refs[..7].iter().all(|r| r & super::SHADOW_BITS == 0));
    }
    /// Synthetic CollisionMath: a ray hits a triangle from either side within it,
    /// and a box from outside at its near face.
    #[test]
    fn pick_rays_hit_two_sided_triangles_and_box_faces() {
        let tri = [[0.0, 0.0, 0.0], [2.0, 0.0, 0.0], [0.0, 0.0, 2.0]];
        assert_eq!(
            super::ray_triangle([0.5, 3.0, 0.5], [0.0, -1.0, 0.0], tri),
            Some(3.0)
        );
        assert_eq!(
            super::ray_triangle([0.5, -2.0, 0.5], [0.0, 1.0, 0.0], tri),
            Some(2.0)
        );
        assert_eq!(
            super::ray_triangle([1.5, 3.0, 1.5], [0.0, -1.0, 0.0], tri),
            None
        );
        assert_eq!(
            super::ray_triangle([0.5, 3.0, 0.5], [0.0, 1.0, 0.0], tri),
            None
        );
        let axes = [[1.0, 0.0, 0.0], [0.0, 2.0, 0.0], [0.0, 0.0, 3.0]];
        let nearest = |eye: [f32; 3], dir: [f32; 3]| {
            super::box_triangles([10.0, 0.0, 0.0], axes)
                .filter_map(|t| super::ray_triangle(eye, dir, t))
                .reduce(f32::min)
        };
        assert_eq!(super::box_triangles([0.0; 3], axes).count(), 12);
        assert_eq!(nearest([10.0, 10.0, 0.0], [0.0, -1.0, 0.0]), Some(8.0));
        assert_eq!(nearest([0.0, 0.0, 0.0], [1.0, 0.0, 0.0]), Some(9.0));
        assert_eq!(nearest([10.0, 10.0, 3.5], [0.0, -1.0, 0.0]), None);
    }
    use super::*;
    #[test]
    fn fog_border_texels_are_shrouded_outside_the_cells() {
        let fog = Fog {
            pixels: vec![255, 127],
            counts: [2, 1],
            lo: [100.0, 200.0],
            inv: 1.0 / 40.0,
            ..Fog::default()
        };
        let s = 0;
        assert_eq!(padded_fog(&fog), [s, s, s, s, s, 255, 127, s, s, s, s, s]);
        let t = fog_transform(&fog);
        let uv = |x: f32, y: f32| [(x - t[0]) * t[2], (y - t[1]) * t[3]];
        // The first cell's centre lands on texel (1, 1)'s centre.
        assert_eq!(uv(120.0, 220.0), [1.5 / 4.0, 1.5 / 3.0]);
        // A smaller active grid inside the largest boundary's texture: the
        // extra texels hold the border level.
        let small = Fog {
            capacity: [3, 1],
            ..fog.clone()
        };
        assert_eq!(
            padded_fog(&small),
            [s, s, s, s, s, s, 255, 127, s, s, s, s, s, s, s]
        );
        let t = fog_transform(&small);
        assert!(((120.0 - t[0]) * t[2] - 1.5 / 5.0).abs() < 1e-6);
        let empty = Fog::default();
        assert!(padded_fog(&empty).iter().all(|&p| p == FOG_CLEAR));
    }
    fn center_height(plan: &Plan, cell: usize) -> f32 {
        let triangles = &plan.indices[cell * 6..cell * 6 + 6];
        let edge: Vec<_> = triangles[..3]
            .iter()
            .filter(|i| triangles[3..].contains(i))
            .map(|&i| plan.vertices[i as usize].position)
            .collect();
        assert_eq!(edge.len(), 2);
        (edge[0][1] + edge[1][1]) * 0.5
    }
    /// Source-derived synthetic: updateVB's two-cell normal baseline survives
    /// boundary clamping, and the static IB's 0–2 diagonal crosses this saddle.
    #[test]
    fn terrain_saddle_and_boundary_normals_follow_heightmap_vb() {
        let heights = HeightMap {
            width: 2,
            height: 2,
            border: 0,
            boundaries: vec![],
            samples: vec![0, 32, 16, 64],
            blend: None,
            polygons: None,
            world: Default::default(),
        };
        let plan = prepare(&heights, None);
        assert_eq!(center_height(&plan, 0), 20.0);
        assert_eq!(plan.vertices[0].normal, [-1.0, 1.0, -0.5]);
        assert_eq!(plan.vertices[2].normal, [-1.5, 1.0, -1.0]);
    }
    /// Synthetic light on local stock terrain: the active mesh and model light
    /// environment receive it without a GPU/window. Installed maps contain no
    /// standard light objects; their presence is not claimed as stock evidence.
    #[test]
    fn map_lights_reach_stock_terrain_and_model_lighting() {
        use rgenerals_assets::map::objects::{Dict, MapObject, Value};
        let Some(install) = rgenerals_assets::install::local() else {
            return;
        };
        let mut session = rgenerals_scenario::Session::default();
        let vfs = session.mount(&install).unwrap();
        let (mut heights, _) = rgenerals_assets::map::decode(
            &vfs.read("maps/tournament desert/tournament desert.map")
                .unwrap(),
        )
        .unwrap();
        let base = prepare(&heights, None);
        let index = base.vertices.len() / 2;
        let vertex = base.vertices[index];
        let position = [
            vertex.position[0],
            vertex.position[2],
            vertex.position[1] + 20.0,
        ];
        heights.world.objects.push(MapObject {
            position,
            angle: 0.0,
            flags: 0,
            name: "SyntheticMapLight".into(),
            properties: Dict(vec![
                ("lightHeightAboveTerrain".into(), Value::Real(0.0)),
                ("lightAmbientColor".into(), Value::Int(0x102030)),
                ("lightDiffuseColor".into(), Value::Int(0x999999)),
                ("lightInnerRadius".into(), Value::Real(30.0)),
                ("lightOuterRadius".into(), Value::Real(90.0)),
            ]),
        });
        let plan = prepare(&heights, None);
        for (i, ambient) in [16.0 / 255.0, 32.0 / 255.0, 48.0 / 255.0]
            .into_iter()
            .enumerate()
        {
            assert!(plan.vertices[index].local_light[i] >= vertex.local_light[i] + ambient);
        }
        assert!(
            plan.vertices
                .iter()
                .all(|v| v.local_light.iter().all(|c| c.is_finite()))
        );
        let standard = crate::light::map_lights(&heights);
        let environment = crate::light::environment(
            &[[0.0; 4]; 7],
            vertex.position,
            1.0,
            crate::light::SceneLights {
                standard: &standard,
                dynamic: &[],
            },
            1.0,
            false,
            [0.0; 3],
        );
        assert_eq!(environment[1], [0.6, 0.6, 0.6, 0.0]);
        assert_eq!(
            environment[5],
            [position[0], position[2], position[1], 90.0]
        );
    }
    /// Source-derived/local integration: rotating whole stock vertices changes
    /// the diagonal on nonplanar cells, including their height and blend edges.
    #[test]
    fn stock_terrain_blend_flips_preserve_original_slopes() {
        let Some(install) = rgenerals_assets::install::local() else {
            return;
        };
        let mut session = rgenerals_scenario::Session::default();
        let vfs = session.mount(&install).unwrap();
        let map = rgenerals_assets::map::load(vfs, "maps/tournament desert/tournament desert.map")
            .unwrap();
        let atlas = map.terrain_texture.as_ref().unwrap();
        let plan = prepare(&map.terrain, Some(atlas));
        let width = map.terrain.width as usize;
        let mut nonplanar = [0; 2];
        for (cell, &flip) in atlas.cell_flips.iter().enumerate() {
            let sample = cell / (width - 1) * width + cell % (width - 1);
            let h = &map.terrain.samples;
            let diagonal_02 = u16::from(h[sample]) + u16::from(h[sample + width + 1]);
            let diagonal_13 = u16::from(h[sample + 1]) + u16::from(h[sample + width]);
            if diagonal_02 != diagonal_13 {
                nonplanar[usize::from(flip)] += 1;
                let expected = if flip { diagonal_13 } else { diagonal_02 };
                assert_eq!(
                    center_height(&plan, cell),
                    f32::from(expected) * HEIGHT_SCALE * 0.5
                );
            }
            for (vertex, corner) in plan.vertices[cell * 4..cell * 4 + 4]
                .iter()
                .zip(rgenerals_assets::map::tiles::upload_order(flip))
            {
                assert_eq!(vertex.uv, atlas.cell_uvs[cell][corner]);
                assert_eq!(vertex.blend_uv, atlas.cell_blend_uvs[cell][corner]);
                assert_eq!(vertex.blend_alpha, atlas.cell_blend_alpha[cell][corner]);
            }
        }
        assert!(
            nonplanar.into_iter().all(|n| n > 0),
            "both diagonals must affect real slopes"
        );
    }
    /// Source-derived/local integration: renderExtraBlendTiles retains sparse
    /// cells, original corner geometry/lighting and each layer's own rotation.
    #[test]
    fn stock_extra_blends_preserve_corner_geometry_and_alpha() {
        let Some(install) = rgenerals_assets::install::local() else {
            return;
        };
        let mut session = rgenerals_scenario::Session::default();
        let vfs = session.mount(&install).unwrap();
        let map = rgenerals_assets::map::load(vfs, "maps/tournament desert/tournament desert.map")
            .unwrap();
        let atlas = map.terrain_texture.as_ref().unwrap();
        let plan = prepare(&map.terrain, Some(atlas));
        let base_cells = atlas.cell_flips.len();
        assert_eq!(
            atlas.macro_noise.as_ref().unwrap().image.decoded_mip_count,
            7
        );
        assert_eq!(atlas.clouds.as_ref().unwrap().image.decoded_mip_count, 6);
        assert_eq!(atlas.extra_blend_cells, 463);
        assert_eq!(atlas.extra_blends.len(), 463);
        assert_eq!(plan.extra_blend_cells, 463);
        assert_eq!(plan.base_index_count, base_cells * 6);
        assert_eq!(plan.indices.len(), (base_cells + 463) * 6);
        assert_eq!(plan.vertices.len(), (base_cells + 463) * 4);
        for (i, extra) in atlas.extra_blends.iter().enumerate() {
            let primary_order =
                rgenerals_assets::map::tiles::upload_order(atlas.cell_flips[extra.cell]);
            let extra_order = rgenerals_assets::map::tiles::upload_order(extra.overlay.flip);
            for (slot, corner) in extra_order.into_iter().enumerate() {
                let primary_slot = primary_order.iter().position(|&c| c == corner).unwrap();
                let original = &plan.vertices[extra.cell * 4 + primary_slot];
                let overlay = &plan.vertices[(base_cells + i) * 4 + slot];
                assert_eq!(overlay.position, original.position);
                assert_eq!(overlay.normal, original.normal);
                assert_eq!(overlay.uv, extra.overlay.uv[corner]);
                assert_eq!(
                    overlay.blend_alpha,
                    f32::from(extra.overlay.alpha[corner]) / 255.0
                );
            }
            let width = map.terrain.width as usize;
            let sample = extra.cell / (width - 1) * width + extra.cell % (width - 1);
            let h = &map.terrain.samples;
            let pair = if extra.overlay.flip {
                [h[sample + 1], h[sample + width]]
            } else {
                [h[sample], h[sample + width + 1]]
            };
            assert_eq!(
                center_height(&plan, base_cells + i),
                f32::from(u16::from(pair[0]) + u16::from(pair[1])) * HEIGHT_SCALE * 0.5
            );
        }
        let mut view = View::new(map, None);
        let mut player = crate::playback::tests::playback();
        player.single_step();
        let [x, y, ..] = player.clouds.offset;
        assert_eq!(view.frame(&player, &[], &[]).cloud_offset, [x, y, 1.0, 1.0]);
        // The detail options turn the cloud and light map stages off.
        view.display.cloud_map = false;
        view.display.light_map = false;
        assert_eq!(view.frame(&player, &[], &[]).cloud_offset, [x, y, 0.0, 0.0]);
    }

    /// Local integration: stock GameData enables AdjustCliffTextures, so Tournament
    /// Desert's steep cells take the original stretch fix and height diagonals.
    /// Retexturing flattened rows matches a fresh build from the flattened heights.
    #[test]
    fn stock_cliff_uvs_follow_heights_after_flattening() {
        use rgenerals_assets::map::tiles;
        let Some(install) = rgenerals_assets::install::local() else {
            return;
        };
        let mut session = rgenerals_scenario::Session::default();
        let vfs = session.mount(&install).unwrap();
        let mut map =
            rgenerals_assets::map::load(vfs, "maps/tournament desert/tournament desert.map")
                .unwrap();
        let atlas = map.terrain_texture.as_ref().unwrap();
        assert!(atlas.adjust_cliffs);
        let (w, h) = (map.terrain.width as usize, map.terrain.height as usize);
        let blend = map.terrain.blend.as_ref().unwrap();
        let unadjusted = |sample: usize| {
            let tile = blend.indices[sample];
            tiles::uv(
                tile,
                blend.positions[tile as usize >> 2],
                blend.atlas_height,
                false,
            )
        };
        let cells = (0..h - 1).flat_map(|y| (0..w - 1).map(move |x| (y * (w - 1) + x, y * w + x)));
        let stretched: Vec<usize> = cells
            .clone()
            .filter(|&(cell, sample)| atlas.cell_uvs[cell] != unadjusted(sample))
            .map(|(cell, _)| cell)
            .collect();
        eprintln!(
            "stretched {} reported {} flipped {}",
            stretched.len(),
            atlas.stretched_cells,
            atlas.flipped_cells
        );
        assert_eq!(stretched.len(), atlas.stretched_cells);
        assert!(!stretched.is_empty());
        let mut plan = prepare(&map.terrain, Some(atlas));
        let before = plan.vertices.clone();
        // Unchanged heights retexture to the same vertices.
        fn relief(samples: &[u8], width: usize) -> tiles::Relief<'_> {
            tiles::Relief {
                samples,
                width,
                adjust_cliffs: true,
            }
        }
        plan.retexture(blend, relief(&map.terrain.samples, w), 0..h - 1);
        let bytes = |v: &[Vertex]| bytemuck::cast_slice::<Vertex, u8>(v).to_vec();
        assert!(bytes(&plan.vertices) == bytes(&before));

        // Flatten a 6x6 sample block on the first stretched cell to its lowest height.
        let (cx, cy) = (stretched[0] % (w - 1), stretched[0] / (w - 1));
        let (xs, ys) = (
            cx.saturating_sub(2)..(cx + 4).min(w),
            cy.saturating_sub(2)..(cy + 4).min(h),
        );
        let low = ys
            .clone()
            .flat_map(|y| xs.clone().map(move |x| y * w + x))
            .map(|i| map.terrain.samples[i])
            .min()
            .unwrap();
        for y in ys.clone() {
            for x in xs.clone() {
                map.terrain.samples[y * w + x] = low;
            }
        }
        let blend = map.terrain.blend.as_ref().unwrap();
        let flattened = tiles::load(vfs, &map.terrain, blend).unwrap();
        let fresh = prepare(&map.terrain, Some(&flattened));
        plan.retexture(
            blend,
            relief(&map.terrain.samples, w),
            ys.start.saturating_sub(1)..ys.end.min(h - 1),
        );
        let texture = |v: &Vertex| (v.uv, v.blend_uv, v.blend_alpha);
        assert!(
            plan.vertices
                .iter()
                .map(texture)
                .eq(fresh.vertices.iter().map(texture)),
            "retextured rows differ from a fresh build"
        );
        assert_eq!(plan.flips, fresh.flips);
        assert_eq!(plan.extras, fresh.extras);
        assert!(
            plan.vertices
                .iter()
                .map(texture)
                .ne(before.iter().map(texture)),
            "flattening must change a cliff cell's texture"
        );
    }

    /// Synthetic, source-derived updateNoise1 rates/wrapping and W3DDisplay's
    /// paused/repeated-frame suppression; playback pacing stays outside World.
    #[test]
    fn clouds_follow_unfrozen_client_frames_and_restart() {
        let close = |actual: [f32; 4], expected: [f32; 2]| {
            for (a, e) in actual.into_iter().zip(expected) {
                assert!((a - e).abs() < 0.0001, "{a} != {e}");
            }
            assert_eq!(actual[2..], [0.0; 2]);
        };
        let mut clouds = Clouds::default();
        for _ in 0..3000 {
            clouds.step();
        }
        close(clouds.offset, [-0.98, -0.97]); // 99 seconds of W3D sync time.
        let mut player = crate::playback::tests::playback();
        player.toggle_pause();
        player.advance(std::time::Duration::from_secs(1), 1);
        assert_eq!(player.clouds.offset, [0.0; 4]);
        player.single_step();
        close(player.clouds.offset, [-0.00066, -0.00099]);
        let offset = player.clouds.offset;
        player.advance(std::time::Duration::from_secs(1), 1);
        assert_eq!(player.clouds.offset, offset);
        player.toggle_pause();
        player.faster();
        player.advance(std::time::Duration::from_millis(100), 1);
        // At 2x, playback caps a redraw at four accepted ticks and drops backlog.
        assert_eq!(player.world.tick(), 5);
        close(player.clouds.offset, [-0.00330, -0.00495]);
        player.advance(std::time::Duration::ZERO, 1);
        assert_eq!(player.world.tick(), 5);
        close(player.clouds.offset, [-0.00330, -0.00495]);
        player.restart();
        assert_eq!(player.clouds.offset, [0.0; 4]);
        player.single_step();
        close(player.clouds.offset, [-0.00066, -0.00099]);
    }
    /// Synthetic: yaw, pitch and roll preserve the game-to-view basis change.
    #[test]
    fn model_rotation_keeps_pitch_and_roll() {
        let mut transform = rgenerals_sim::matrix::Matrix::from_yaw([100.0, 200.0, 300.0], 0.7);
        transform.in_place_pre_rotate_y(-0.6);
        let columns = view_rotation(transform);
        for game in [
            [1.0, 0.0, 0.0],
            [0.0, 1.0, 0.0],
            [0.0, 0.0, 1.0],
            [2.0, -3.0, 4.0],
        ] {
            let input = [game[0], game[2], game[1]];
            let output: [f32; 3] =
                std::array::from_fn(|i| (0..3).map(|j| columns[j][i] * input[j]).sum());
            let expected = transform.rotate_vector(game);
            for (actual, expected) in
                output
                    .into_iter()
                    .zip([expected[0], expected[2], expected[1]])
            {
                assert!((actual - expected).abs() < 1e-5);
            }
        }
        assert!(
            columns[0][1].abs() > 0.1,
            "the missile nose must pitch vertically"
        );
    }
    /// Synthetic, source-derived format/filter: each box-filtered level stores
    /// five-bit colors and one-bit alpha before filtering the following level.
    #[test]
    fn atlas_mips_keep_packed_precision() {
        let mut rgba = vec![0u8; 4 * 4 * 4];
        for (i, p) in rgba.chunks_mut(4).enumerate() {
            let v = i as u8;
            let opaque = matches!(i, 0 | 2 | 3 | 8 | 9 | 12 | 10 | 11 | 14 | 15);
            p.copy_from_slice(&[(v << 3) | (v >> 2), 255, 0, if opaque { 255 } else { 0 }]);
        }
        let mips = atlas_mips(4, 4, &rgba);
        let sizes: Vec<_> = mips.iter().map(|m| (m.0, m.1)).collect();
        assert_eq!(sizes, [(4, 4), (2, 2), (1, 1)]);
        assert_eq!(mips[0].2, rgba);
        assert_eq!(
            mips[1].2,
            [
                24, 255, 0, 0, 41, 255, 0, 255, 90, 255, 0, 255, 107, 255, 0, 255
            ]
        );
        assert_eq!(mips[2].2, [66, 255, 0, 255]);
        assert_eq!(atlas_mips(1, 1, &[255; 4]), [(1, 1, vec![255; 4])]);
    }
    /// Source-derived: independent GlobalData flags, original stage-1 quirk,
    /// and RoadShaderPixelShader's separate default min/mag for extra blends.
    #[test]
    fn terrain_sampler_modes_follow_original_stage_rules() {
        use wgpu::{AddressMode as A, FilterMode as F, MipmapFilterMode as M};
        for (bilinear, trilinear, min_mag, mip) in [
            (false, false, F::Nearest, M::Nearest),
            (true, false, F::Linear, M::Nearest),
            (false, true, F::Linear, M::Linear),
            (true, true, F::Linear, M::Linear),
        ] {
            let [base, primary, extra] = atlas_samplers(rgenerals_assets::map::tiles::Filtering {
                bilinear,
                trilinear,
            });
            for sampler in [&base, &primary] {
                assert_eq!((sampler.min_filter, sampler.mag_filter), (min_mag, min_mag));
                assert_eq!(
                    (sampler.address_mode_u, sampler.address_mode_v),
                    (A::ClampToEdge, A::ClampToEdge)
                );
            }
            assert_eq!(base.mipmap_filter, mip);
            assert_eq!(primary.mipmap_filter, M::Linear);
            assert_eq!((extra.min_filter, extra.mag_filter), (F::Linear, F::Linear));
            assert_eq!(extra.mipmap_filter, mip);
            assert_eq!(
                (extra.address_mode_u, extra.address_mode_v),
                (A::Repeat, A::Repeat)
            );
        }
    }
    /// Local integration: original atlas levels retain packed color precision
    /// and a wrapped class border through the smallest level, without a GPU.
    #[test]
    fn stock_atlas_mips_keep_packed_precision_and_wrapped_borders() {
        let Some(install) = rgenerals_assets::install::local() else {
            return;
        };
        let mut session = rgenerals_scenario::Session::default();
        let vfs = session.mount(&install).unwrap();
        let map = rgenerals_assets::map::load(vfs, "maps/tournament desert/tournament desert.map")
            .unwrap();
        let atlas = map.terrain_texture.as_ref().unwrap();
        assert_eq!(
            atlas.filtering,
            rgenerals_assets::map::tiles::Filtering {
                bilinear: true,
                trilinear: true
            }
        );
        let mips = atlas_mips(atlas.width as u32, atlas.height as u32, &atlas.rgba);
        assert_eq!(
            mips.iter().map(|m| (m.0, m.1)).collect::<Vec<_>>(),
            [(2048, 1024), (1024, 512), (512, 256)]
        );
        let classes = &map.terrain.blend.as_ref().unwrap().classes;
        assert!(!classes.is_empty());
        for (level, (width, _, rgba)) in mips.iter().enumerate() {
            for p in rgba.as_chunks::<4>().0 {
                for &v in &p[..3] {
                    assert_eq!(v, ((v >> 3) << 3) | ((v >> 3) >> 2));
                }
                assert!(p[3] == 0 || p[3] == 255);
            }
            let pixel = |x: usize, y: usize| &rgba[(y * *width as usize + x) * 4..][..4];
            for class in classes {
                let [x, y] = class.origin.map(|v| v >> level);
                let side = (class.width * 64) >> level;
                let border = 4 >> level;
                for d in 0..border {
                    for offset in 0..side {
                        assert_eq!(
                            pixel(x - border + d, y + offset),
                            pixel(x + side - border + d, y + offset)
                        );
                        assert_eq!(pixel(x + side + d, y + offset), pixel(x + d, y + offset));
                    }
                    for offset in 0..side + 2 * border {
                        assert_eq!(
                            pixel(x - border + offset, y - border + d),
                            pixel(x - border + offset, y + side - border + d)
                        );
                        assert_eq!(
                            pixel(x - border + offset, y + side + d),
                            pixel(x - border + offset, y + d)
                        );
                    }
                }
            }
        }
    }
    /// Source-derived findBestInfo over AmericaPowerPlant's states: DAMAGED picks _D,
    /// REALLYDAMAGED and RUBBLE both match the one REALLYDAMAGED RUBBLE state, NIGHT
    /// variants win only with NIGHT, and ignored flags do not count.
    #[test]
    fn condition_models_match_most_flags_then_fewest_extra() {
        let s = |f: &[&str], m: &str| rgenerals_sim::objects::ConditionModel {
            flags: vec![f.iter().map(|x| x.to_string()).collect()],
            model: m.to_owned(),
            ..Default::default()
        };
        let mut draw = rgenerals_sim::objects::DrawData {
            model: "ABPWRPLANT".into(),
            condition_models: vec![
                s(&[], "ABPWRPLANT"),
                s(&["DAMAGED"], "ABPWRPLANT_D"),
                s(&["REALLYDAMAGED", "RUBBLE"], "ABPWRPLANT_E"),
                s(&["POWER_PLANT_UPGRADED"], "ABPWRPLANT"),
                s(&["DAMAGED", "POWER_PLANT_UPGRADED"], "ABPWRPLANT_D"),
                s(&["NIGHT"], "ABPWRPLANT_N"),
                s(&["DAMAGED", "NIGHT"], "ABPWRPLANT_DN"),
            ],
            ..Default::default()
        };
        let pick = |d: &rgenerals_sim::objects::DrawData, f: &[&str]| {
            condition_model(d, f).map(str::to_owned)
        };
        assert_eq!(pick(&draw, &[]).as_deref(), Some("ABPWRPLANT"));
        assert_eq!(pick(&draw, &["DAMAGED"]).as_deref(), Some("ABPWRPLANT_D"));
        assert_eq!(
            pick(&draw, &["REALLYDAMAGED"]).as_deref(),
            Some("ABPWRPLANT_E")
        );
        assert_eq!(pick(&draw, &["RUBBLE"]).as_deref(), Some("ABPWRPLANT_E"));
        assert_eq!(
            pick(&draw, &["DAMAGED", "NIGHT"]).as_deref(),
            Some("ABPWRPLANT_DN")
        );
        assert_eq!(
            pick(&draw, &["DAMAGED", "POWER_PLANT_UPGRADED"]).as_deref(),
            Some("ABPWRPLANT_D")
        );
        draw.ignore_conditions = vec!["DAMAGED".into()];
        assert_eq!(pick(&draw, &["DAMAGED"]).as_deref(), Some("ABPWRPLANT"));
        assert_eq!(
            condition_key("AmericaPowerPlant", "ABPWRPLANT_D"),
            "AmericaPowerPlant:@abpwrplant_d"
        );
    }
    /// Local integration: the stock power plant's W3DModelDraw states parse in order,
    /// with its REALLYDAMAGED RUBBLE line as one flag set and NIGHT variants.
    #[test]
    fn stock_power_plant_condition_models_parse() {
        let Some(install) = rgenerals_assets::install::local() else {
            return;
        };
        let mut session = rgenerals_scenario::Session::default();
        let vfs = session.mount(&install).unwrap();
        let scenario = serde_json::json!({
            "schema_version": 2, "rules": rgenerals_sim::RULES,
            "seed": 1, "tick_limit": 10,
            "terrain": {"map": "maps/tournament desert/tournament desert.map", "active_boundary": 0},
            "objects": [{"id": 1, "player": 1, "unit": "AmericaPowerPlant", "position": [600.0, 600.0, 40.0],
                "module_tags": null, "aim_inputs": {"relative_angle": 0.0, "aim_delta": 0.0, "preventing_aim": false}}],
            "messages": [],
            "construction": {"players": [{"player": 1, "money": 0}], "shroud_disabled": true},
        });
        let prepared = rgenerals_scenario::load_value(vfs, scenario).unwrap();
        let draw = prepared
            .templates
            .iter()
            .find(|t| t.name == "AmericaPowerPlant")
            .unwrap()
            .draw
            .clone()
            .unwrap();
        let has = |flags: &[&str], model: &str| {
            draw.condition_models.iter().any(|state| {
                state.model.eq_ignore_ascii_case(model)
                    && state
                        .flags
                        .iter()
                        .any(|s| s.iter().map(String::as_str).eq(flags.iter().copied()))
            })
        };
        assert!(
            has(&["DAMAGED"], "ABPWRPLANT_D"),
            "{:?}",
            draw.condition_models
        );
        assert!(has(&["REALLYDAMAGED", "RUBBLE"], "ABPWRPLANT_E"));
        assert!(has(&["NIGHT"], "ABPWRPLANT_N"));
        assert_eq!(
            condition_model(&draw, &["DAMAGED"])
                .map(str::to_ascii_lowercase)
                .as_deref(),
            Some("abpwrplant_d")
        );
        assert!(rgenerals_assets::w3d::load(vfs, "art/w3d/abpwrplant_d.w3d").is_ok());
    }
    /// Source-derived hierarchy propagation, using locally loaded mesh data.
    #[test]
    fn hide_show_subobjects_follow_descendants_and_order() {
        let Some(install) = rgenerals_assets::install::local() else {
            return;
        };
        let mut session = rgenerals_scenario::Session::default();
        let vfs = session.mount(&install).unwrap();
        let mut model = rgenerals_assets::w3d::load(vfs, "art/w3d/abpwrplant_d.w3d").unwrap();
        model.meshes = (0..5)
            .map(|_| {
                rgenerals_assets::w3d::load(vfs, "art/w3d/abpwrplant_d.w3d")
                    .unwrap()
                    .meshes
                    .remove(0)
            })
            .collect();
        model.parents = vec![None, Some(0), Some(1), Some(2)];
        for (mesh, (name, bone)) in model.meshes.iter_mut().zip([
            ("TEST.Parent", 1),
            ("TEST.Child", 2),
            ("TEST.Grandchild", 3),
            ("TEST.Sibling", 1),
            ("TEST.Root", 0),
        ]) {
            mesh.name = name.into();
            mesh.bone = bone;
        }
        assert_eq!(
            hidden_mask(&model, &[("PARENT".into(), true)], false),
            0b00111
        );
        assert_eq!(
            hidden_mask(
                &model,
                &[("test.parent".into(), true), ("child".into(), false),],
                false
            ),
            0b00001
        );
        assert_eq!(hidden_mask(&model, &[("missing".into(), true)], false), 0);
        assert_eq!(
            hidden_mask(&model, &[("root".into(), true)], false),
            0b11111
        );
    }
    #[test]
    fn terrain_shader_vertex_and_atlas_bindings_validate_headlessly() {
        let module = naga::front::wgsl::parse_str(include_str!("terrain.wgsl")).unwrap();
        naga::valid::Validator::new(
            naga::valid::ValidationFlags::all(),
            naga::valid::Capabilities::all(),
        )
        .validate(&module)
        .unwrap();
        let vertex = module
            .entry_points
            .iter()
            .find(|e| e.name == "vs_main")
            .unwrap();
        assert_eq!(vertex.function.arguments.len(), 7);
        for (arg, attribute) in vertex.function.arguments.iter().zip(VERTEX_ATTRIBUTES) {
            assert!(
                matches!(arg.binding,Some(naga::Binding::Location{location,..}) if location==attribute.shader_location)
            );
            let scalar = match module.types[arg.ty].inner {
                naga::TypeInner::Vector { size, scalar } => {
                    assert_eq!(
                        size,
                        if matches!(attribute.shader_location, 2 | 3) {
                            naga::VectorSize::Bi
                        } else {
                            naga::VectorSize::Tri
                        }
                    );
                    scalar
                }
                naga::TypeInner::Scalar(scalar) => {
                    assert!(matches!(attribute.shader_location, 4 | 5));
                    scalar
                }
                _ => panic!("terrain vertex input"),
            };
            assert_eq!(scalar.width, 4);
            assert_eq!(scalar.kind, naga::ScalarKind::Float);
        }
        assert_eq!(size_of::<Vertex>(), 60);
        assert_eq!(
            VERTEX_ATTRIBUTES.map(|v| v.offset),
            [
                std::mem::offset_of!(Vertex, position) as u64,
                std::mem::offset_of!(Vertex, normal) as u64,
                std::mem::offset_of!(Vertex, uv) as u64,
                std::mem::offset_of!(Vertex, blend_uv) as u64,
                std::mem::offset_of!(Vertex, blend_alpha) as u64,
                std::mem::offset_of!(Vertex, classification) as u64,
                std::mem::offset_of!(Vertex, local_light) as u64
            ]
        );
        let bindings = module
            .global_variables
            .iter()
            .filter_map(|(_, v)| v.binding.as_ref())
            .filter(|b| b.group == 2)
            .map(|b| b.binding)
            .collect::<Vec<_>>();
        let mut bindings = bindings;
        bindings.sort();
        assert_eq!(bindings, [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14]);
    }
}
