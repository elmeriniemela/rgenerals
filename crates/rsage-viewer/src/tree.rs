//! Map trees and bushes: `W3DTreeDraw` and `W3DTreeBuffer` (addTree, addTreeType,
//! doLighting, loadTreesInVertexAndIndexBuffers, updateSway and Trees.nvv's sway).
use rsage_assets::data::{Catalog, Value};
use rsage_assets::map::objects::Light;
use std::collections::HashMap;
use std::f32::consts::PI;

/// `MAX_TREES`, `MAX_TREE_VERTEX` and `MAX_TREE_INDEX` (one buffer, `MAX_BUFFERS`).
const MAX_TREES: usize = 4000;
const MAX_VERTICES: usize = 30000;
const MAX_INDICES: usize = 60000;
/// `MAX_SWAY_TYPES` and `NUM_SWAY_ENTRIES`.
pub const SWAY_TYPES: usize = 10;
const SWAY_ENTRIES: usize = 100;
/// Sway constants for the shader: type 0 holds no sway (`c8`), then types 1..=10.
pub type SwayUniform = [[f32; 4]; SWAY_TYPES + 1];

/// `W3DTreeDrawModuleData`'s ModelName and TextureName.
#[derive(Debug, Clone, PartialEq)]
pub struct TreeDraw {
    pub model: String,
    pub texture: String,
}
impl TreeDraw {
    fn parse(fields: &[rsage_assets::data::Entry]) -> Self {
        let mut d = TreeDraw {
            model: String::new(),
            texture: String::new(),
        };
        for e in fields {
            let text = || match &e.value {
                Value::Str(s) => s.clone(),
                v => crate::particles::tokens(v)
                    .first()
                    .cloned()
                    .unwrap_or_default(),
            };
            match e.token.as_str() {
                "ModelName" => d.model = text(),
                "TextureName" => d.texture = text(),
                _ => {}
            }
        }
        d
    }
}

/// `ScriptEngine`'s BreezeInfo (its defaults; the breeze script action is not ported).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Breeze {
    pub direction: f32,
    pub intensity: f32,
    pub lean: f32,
    pub period: u32,
    pub randomness: f32,
}
impl Default for Breeze {
    fn default() -> Self {
        Breeze {
            direction: PI / 3.0,
            intensity: 0.07 * PI / 4.0,
            lean: 0.07 * PI / 4.0,
            period: 30 * 5,
            randomness: 0.2,
        }
    }
}

/// `updateSway`'s table and per-type step and factor.
#[derive(Debug, Clone, PartialEq)]
pub struct Sway {
    offsets: Vec<[f32; 3]>,
    step: [f32; SWAY_TYPES],
    factor: [f32; SWAY_TYPES],
}
impl Sway {
    fn new(info: &Breeze, rng: &mut crate::particles::Random) -> Self {
        let (dx, dy) = (info.direction.sin(), info.direction.cos());
        let offsets = (0..SWAY_ENTRIES)
            .map(|i| {
                let f = (i as f32 * 2.0 * PI / (SWAY_ENTRIES as f32 + 1.0)).cos();
                let angle = info.lean + info.intensity * f;
                [dx * angle.sin(), dy * angle.sin(), angle.cos() - 1.0]
            })
            .collect();
        let delta = info.randomness * 0.5;
        let mut step = [0.0; SWAY_TYPES];
        let mut factor = [0.0; SWAY_TYPES];
        for i in 0..SWAY_TYPES {
            step[i] = (SWAY_ENTRIES as f32 / info.period as f32
                * rng.real(1.0 - delta, 1.0 + delta))
            .max(0.0);
            factor[i] = rng.real(1.0 - delta, 1.0 + delta);
        }
        Sway {
            offsets,
            step,
            factor,
        }
    }
    /// drawTrees after `frames` unpaused frames: each type's offset advances by its
    /// step and wraps by NUM_SWAY_ENTRIES - 1, then lerps the table.
    pub fn uniform(&self, frames: u32) -> SwayUniform {
        let mut out = [[0.0; 4]; SWAY_TYPES + 1];
        let span = (SWAY_ENTRIES - 1) as f32;
        for i in 0..SWAY_TYPES {
            let offset = (f64::from(frames) * f64::from(self.step[i]) % f64::from(span)) as f32;
            let lo = offset.floor() as usize;
            if lo + 1 < SWAY_ENTRIES {
                let f2 = offset - lo as f32;
                let (a, b) = (self.offsets[lo], self.offsets[lo + 1]);
                let s = [0, 1, 2].map(|k| ((1.0 - f2) * a[k] + f2 * b[k]) * self.factor[i]);
                out[i + 1] = [s[0], s[1], s[2], 0.0];
            }
        }
        out
    }
}

/// One tree vertex: viewer-space position (game x, z, y), lit color, UV, then the
/// sway type, the darkening scale and the tree base height (Trees.nvv's v1).
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Vertex {
    pub position: [f32; 3],
    pub color: [f32; 3],
    pub uv: [f32; 2],
    pub sway: [f32; 3],
}
pub const VERTEX_ATTRIBUTES: [wgpu::VertexAttribute; 4] =
    wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3, 2 => Float32x2, 3 => Float32x3];

/// A tree type's mesh (`addTreeType`: the HLOD's first sub-object, offset by its
/// bone, with its vertex material's emissive).
#[derive(Debug, Clone, Default)]
pub struct Mesh {
    pub positions: Vec<[f32; 3]>,
    pub normals: Vec<[f32; 3]>,
    pub uvs: Vec<[f32; 2]>,
    pub colors: Vec<[u8; 4]>,
    pub triangles: Vec<[u32; 3]>,
    pub emissive: [f32; 3],
}

/// `W3DTreeBuffer::doLighting`: the first light's ambient plus emissive, each light's
/// clamped N.L diffuse, clamped, then times the vertex color.
pub fn light(
    normal: [f32; 3],
    lights: &[Light; 3],
    emissive: [f32; 3],
    color: [u8; 4],
) -> [f32; 3] {
    let mut s = [0, 1, 2].map(|k| lights[0].ambient[k] + emissive[k]);
    for l in lights {
        let p = l.light_pos;
        let len = (p[0] * p[0] + p[1] * p[1] + p[2] * p[2]).sqrt();
        let shade = if len > 0.0 {
            (-(p[0] * normal[0] + p[1] * normal[1] + p[2] * normal[2]) / len).clamp(0.0, 1.0)
        } else {
            0.0
        };
        for (c, d) in s.iter_mut().zip(l.diffuse) {
            *c += shade * d;
        }
    }
    let c = [color[0], color[1], color[2]];
    [0, 1, 2].map(|k| s[k].clamp(0.0, 1.0) * f32::from(c[k]) / 255.0)
}

/// A loaded tree type: its mesh and TextureName image.
pub type TypeData = (Mesh, Option<rsage_assets::texture::Image>);

/// One `TTree`.
#[derive(Debug, Clone, PartialEq)]
pub struct Tree {
    pub kind: usize,
    pub location: [f32; 3],
    pub angle: f32,
    pub scale: f32,
    pub sway: u32,
}

/// Every type's draw data and texture, the placed trees, and the sway.
#[derive(Debug, Default)]
pub struct Forest {
    /// Per type: its draw data, mesh and texture.
    pub types: Vec<(TreeDraw, Mesh, Option<rsage_assets::texture::Image>)>,
    pub trees: Vec<Tree>,
    pub sway: Option<Sway>,
}
impl Forest {
    /// `GameLogic::startNewGame`'s map objects with a W3DTreeDraw, in map order:
    /// OPTIMIZED_TREE ones only get a client drawable, others an object, and either
    /// reaches `W3DTreeDraw::reactToTransformChange` at the map location raised to the
    /// ground with its normalized angle (the origin is skipped). Then `addTree` (the
    /// template's asset Scale; instance fuzziness is not applied at load), `addTreeType`
    /// per new model and texture pair, and `updateSway` with the default breeze. Road
    /// and bridge pieces are not objects.
    pub fn load(
        catalog: &Catalog,
        objects: &[rsage_assets::map::objects::MapObject],
        ground: &dyn Fn(f32, f32) -> f32,
        mesh: &mut dyn FnMut(&TreeDraw) -> Option<TypeData>,
    ) -> Self {
        let mut forest = Forest::default();
        let Ok(things) = rsage_assets::data::Things::build(catalog) else {
            return forest;
        };
        let mut rng = crate::particles::Random(0x7EE5_5EED_D06B_00D5);
        let mut kinds: HashMap<(String, String), usize> = HashMap::new();
        for o in objects
            .iter()
            .filter(|o| o.flags & (0x2 | 0x4 | 0x10 | 0x20) == 0)
        {
            let Some(thing) = things.get(&o.name) else {
                continue;
            };
            let Some(module) = thing.draws.iter().find(|d| d.module.name == "W3DTreeDraw") else {
                continue;
            };
            let draw = TreeDraw::parse(&module.module.fields);
            let at = [
                o.position[0],
                o.position[1],
                o.position[2] + ground(o.position[0], o.position[1]),
            ];
            if (at[0] == 0.0 && at[1] == 0.0) || forest.trees.len() >= MAX_TREES {
                continue;
            }
            let key = (
                draw.model.to_ascii_lowercase(),
                draw.texture.to_ascii_lowercase(),
            );
            let kind = match kinds.get(&key) {
                Some(&k) => k,
                None => {
                    let Some((m, texture)) = mesh(&draw) else {
                        continue;
                    };
                    forest.types.push((draw, m, texture));
                    kinds.insert(key, forest.types.len() - 1);
                    forest.types.len() - 1
                }
            };
            let scale = thing
                .fields
                .iter()
                .find(|(k, _)| k == "Scale")
                .and_then(|(_, v)| crate::particles::reals(v).first().copied())
                .unwrap_or(1.0);
            forest.trees.push(Tree {
                kind,
                location: at,
                angle: o.angle,
                scale,
                sway: 0,
            });
        }
        // updateSway: every tree gets 1 + GameClientRandomValue(0, MAX_SWAY_TYPES - 1).
        for t in &mut forest.trees {
            t.sway = 1 + rng.int(0, SWAY_TYPES as i32 - 1) as u32;
        }
        forest.sway = Some(Sway::new(&Breeze::default(), &mut rng));
        forest
    }
    /// `loadTreesInVertexAndIndexBuffers`: per type, its trees' rotated, scaled and
    /// offset vertices with clamped UVs and doLighting colors, stopping at the
    /// original buffer limits. Each type's index range draws with its own texture.
    pub fn mesh(&self, lights: &[Light; 3]) -> (Vec<Vertex>, Vec<u32>, Vec<std::ops::Range<u32>>) {
        let (mut vertices, mut indices, mut ranges) = (vec![], vec![], vec![]);
        for (kind, (_, mesh, _)) in self.types.iter().enumerate() {
            let start = indices.len() as u32;
            for t in self.trees.iter().filter(|t| t.kind == kind) {
                let n = mesh.positions.len();
                if vertices.len() + n + 2 >= MAX_VERTICES
                    || indices.len() + 3 * mesh.triangles.len() + 6 >= MAX_INDICES
                {
                    break;
                }
                let base = vertices.len() as u32;
                let (sin, cos) = t.angle.sin_cos();
                for i in 0..n {
                    let p = mesh.positions[i];
                    let (x, y) = (p[0] * t.scale, p[1] * t.scale);
                    let world = [
                        x * cos - y * sin + t.location[0],
                        y * cos + x * sin + t.location[1],
                        p[2] * t.scale + t.location[2],
                    ];
                    let normal = mesh.normals.get(i).map_or([0.0, 0.0, 1.0], |n| {
                        [n[0] * cos - n[1] * sin, n[1] * cos + n[0] * sin, n[2]]
                    });
                    let color = mesh.colors.get(i).copied().unwrap_or([255; 4]);
                    let uv = mesh.uvs.get(i).copied().unwrap_or([0.0; 2]);
                    vertices.push(Vertex {
                        position: [world[0], world[2], world[1]],
                        color: light(normal, lights, mesh.emissive, color),
                        uv: uv.map(|c| c.clamp(0.0, 1.0)),
                        // pushAside is not ported, so DarkeningFactor scales by 1.
                        sway: [t.sway as f32, 1.0, t.location[2]],
                    });
                }
                for tri in &mesh.triangles {
                    indices.extend(tri.map(|v| base + v));
                }
            }
            ranges.push(start..indices.len() as u32);
        }
        (vertices, indices, ranges)
    }
}

/// `addTreeType` for one ModelName/TextureName pair: the model's first mesh as posed
/// (the HLOD's first sub-object with its bone offset) and `updateTexture`'s image.
pub fn load_type(vfs: &rsage_assets::vfs::VirtualFileSystem, draw: &TreeDraw) -> Option<TypeData> {
    let model = rsage_assets::w3d::load(
        vfs,
        &format!("art/w3d/{}.w3d", draw.model.to_ascii_lowercase()),
    )
    .ok()?;
    let posed = model.meshes.first()?;
    let material = posed.material.as_ref();
    let mesh = Mesh {
        positions: posed.positions.clone(),
        normals: posed.normals.clone(),
        uvs: material.map(|m| m.uvs.clone()).unwrap_or_default(),
        colors: material.map(|m| m.colors.clone()).unwrap_or_default(),
        triangles: posed.triangles.clone(),
        emissive: material.map_or([0.0; 3], |m| m.emissive.map(|c| f32::from(c) / 255.0)),
    };
    let texture = rsage_assets::texture::load_mipmapped(vfs, &draw.texture)
        .ok()
        .map(|t| t.image);
    Some((mesh, texture))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sun() -> [Light; 3] {
        let mut l = [Light::default(); 3];
        l[0] = Light {
            ambient: [0.2, 0.2, 0.2],
            diffuse: [0.5, 0.6, 0.7],
            light_pos: [0.0, 0.0, -2.0],
        };
        l
    }

    /// Source-derived doLighting: ambient plus emissive plus clamped N.L diffuse
    /// against the normalized light direction, clamped, then times the vertex color.
    #[test]
    fn tree_lighting_adds_emissive_clamps_then_applies_vertex_color() {
        let up = light([0.0, 0.0, 1.0], &sun(), [0.1, 0.0, 0.0], [255; 4]);
        assert!((up[0] - 0.8).abs() < 1e-6 && (up[2] - 0.9).abs() < 1e-6);
        let side = light([1.0, 0.0, 0.0], &sun(), [0.0; 3], [255, 128, 0, 255]);
        assert!((side[0] - 0.2).abs() < 1e-6);
        assert!((side[1] - 0.2 * 128.0 / 255.0).abs() < 1e-6);
        assert_eq!(side[2], 0.0);
        let bright = light([0.0, 0.0, 1.0], &sun(), [1.0; 3], [255; 4]);
        assert_eq!(bright, [1.0; 3]);
    }

    /// Source-derived updateSway/drawTrees: type 0 never sways; a type starts on the
    /// table's first entry (lean plus intensity along the breeze direction) times its
    /// factor, and the offset wraps by NUM_SWAY_ENTRIES - 1.
    #[test]
    fn tree_sway_follows_the_breeze_table_and_wraps() {
        let mut rng = crate::particles::Random(1);
        let sway = Sway::new(&Breeze::default(), &mut rng);
        let u = sway.uniform(0);
        assert_eq!(u[0], [0.0; 4]);
        let b = Breeze::default();
        let angle = b.lean + b.intensity;
        let f = sway.factor[0];
        assert!((u[1][0] - b.direction.sin() * angle.sin() * f).abs() < 1e-6);
        assert!((u[1][1] - b.direction.cos() * angle.sin() * f).abs() < 1e-6);
        assert!((u[1][2] - (angle.cos() - 1.0) * f).abs() < 1e-6);
        // Steps are 100 / 150 frames, +-10%.
        assert!(sway.step.iter().all(|s| (0.6..=0.74).contains(s)));
        let period = (99.0 / sway.step[0]).round() as u32;
        let back = sway.uniform(period);
        assert!((back[1][0] - u[1][0]).abs() < 2e-3);
        // Midway through the cycle the lean reverses towards lean - intensity.
        let half = sway.uniform(period / 2);
        assert!(half[1][0].abs() < u[1][0].abs());
    }

    /// Local integration: Tournament Desert's W3DTreeDraw objects load as tree
    /// types with their meshes, TextureName images and the original buffer limits.
    #[test]
    fn stock_tournament_desert_trees_and_bushes_load_with_textures() {
        let Some(profile) = rsage_assets::profile::local() else {
            return;
        };
        let mut session = rsage_scenario::Session::default();
        let vfs = session.mount(&profile).unwrap();
        let scenario = serde_json::json!({
            "schema_version": 2, "rules": rsage_sim::RULES,
            "content_fingerprint": vfs.fingerprint, "seed": 1, "tick_limit": 10,
            "terrain": {"map": "maps/tournament desert/tournament desert.map", "active_boundary": 0},
            "objects": [], "messages": [], "map_objects": true,
            "skirmish": {"money": 10000, "players": [
                {"player": 1, "template": "FactionAmerica", "start": 1},
                {"player": 2, "template": "FactionAmerica", "start": 2, "ai": true}]},
        });
        let prepared = rsage_scenario::load_value(vfs, scenario).unwrap();
        let catalog = Catalog::load(vfs).unwrap();
        let core = prepared.initial.core();
        let map = rsage_assets::map::load(vfs, prepared.map.as_ref().unwrap()).unwrap();
        let ground = |x: f32, y: f32| {
            core.terrain()
                .and_then(|t| t.sample(x, y).ok())
                .map_or(0.0, |s| s.height)
        };
        let forest = Forest::load(&catalog, &map.terrain.world.objects, &ground, &mut |d| {
            load_type(vfs, d)
        });
        // TreeDogwood3/8/1/4, TreeMaple06, palms, bushes and the arbor vitae.
        assert!(forest.trees.len() > 300, "{}", forest.trees.len());
        let names: Vec<&str> = forest.types.iter().map(|t| t.0.model.as_str()).collect();
        assert!(names.contains(&"PTDogwod03"), "{names:?}");
        assert!(names.contains(&"PTBush11"), "{names:?}");
        for (draw, mesh, image) in &forest.types {
            assert!(image.is_some(), "{} texture", draw.texture);
            assert!(!mesh.triangles.is_empty() && mesh.uvs.len() == mesh.positions.len());
        }
        assert!(forest.trees.iter().all(|t| (1..=10).contains(&t.sway)));
        let lights = *map
            .terrain
            .world
            .lighting
            .as_ref()
            .unwrap()
            .current()
            .unwrap()
            .1;
        let (v, i, ranges) = forest.mesh(&lights);
        assert!(v.len() < MAX_VERTICES && i.len() < MAX_INDICES);
        assert_eq!(ranges.len(), forest.types.len());
        assert_eq!(ranges.last().unwrap().end as usize, i.len());
        assert!(i.iter().all(|&k| (k as usize) < v.len()));
        // Trees stand on the ground: their lowest vertices sit near the base height.
        let t = &forest.trees[0];
        let near: Vec<&Vertex> = v
            .iter()
            .filter(|p| (p.position[0] - t.location[0]).hypot(p.position[2] - t.location[1]) < 30.0)
            .collect();
        assert!(
            near.iter()
                .any(|p| (p.position[1] - t.location[2]).abs() < 3.0)
        );
        assert!(
            v.iter()
                .all(|p| p.color.iter().all(|c| (0.0..=1.0).contains(c)))
        );
    }
}
