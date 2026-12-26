//! Volume shadows: `W3DVolumetricShadow` (W3DShadowGeometry welding and neighbors,
//! buildSilhouette, constructVolume, updateMeshVolume's extrusion) and
//! `W3DVolumetricShadowManager::renderShadows`' stencil passes.
use rgenerals_assets::map::objects::Light;

type V3 = [f32; 3];
fn sub(a: V3, b: V3) -> V3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn add(a: V3, b: V3) -> V3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}
fn scale(a: V3, s: f32) -> V3 {
    [a[0] * s, a[1] * s, a[2] * s]
}
fn dot(a: V3, b: V3) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn cross(a: V3, b: V3) -> V3 {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}
fn length(a: V3) -> f32 {
    dot(a, a).sqrt()
}

/// `SUN_DISTANCE_FROM_GROUND`, `SHADOW_EXTRUSION_BUFFER`, `AIRBORNE_UNIT_GROUND_DELTA`.
const SUN_DISTANCE: f32 = 10000.0;
pub const EXTRUSION_BUFFER: f32 = 0.1;
const AIRBORNE_DELTA: f32 = 2.0;
/// W3D_MESH_FLAG_CAST_SHADOW and the SKIN geometry type.
const CAST_SHADOW: u32 = 0x8000;
const SKIN: u32 = 0x0002_0000;
const GEOMETRY_TYPE: u32 = 0x00FF_0000;
/// `W3DShadowManager`'s default shadow color (ARGB).
pub const DEFAULT_COLOR: u32 = 0x7fa0_a0a0;

/// `W3DShadowManager::setTimeOfDay`: the sun 10000 units back along the first object
/// light's direction.
pub fn sun(objects: &[Light; 3]) -> V3 {
    let p = objects[0].light_pos;
    let l = length(p);
    if l > 0.0 {
        scale(p, -SUN_DISTANCE / l)
    } else {
        [0.0, 0.0, SUN_DISTANCE]
    }
}

/// Unit polygon normals (zero for degenerate polygons).
fn polygon_normals(vertices: &[V3], polygons: &[[u32; 3]]) -> Vec<V3> {
    polygons
        .iter()
        .map(|p| {
            let [a, b, c] = p.map(|v| vertices[v as usize]);
            let n = cross(sub(b, a), sub(c, a));
            let l = length(n);
            if l > 0.0 { scale(n, 1.0 / l) } else { n }
        })
        .collect()
}

/// One `W3DShadowGeometryMesh`: welded vertices, polygons on them, polygon normals and
/// up to three neighbors (`buildPolygonNeighbors`).
#[derive(Debug, Clone, Default)]
pub struct Mesh {
    pub vertices: Vec<V3>,
    pub polygons: Vec<[u32; 3]>,
    normals: Vec<V3>,
    neighbors: Vec<Vec<(usize, [u32; 2])>>,
    /// The model mesh (`LoadedModel::meshes` index) this geometry follows.
    pub mesh: usize,
    /// Per welded vertex, the first source vertex welded into it.
    source: Vec<u32>,
}
impl Mesh {
    /// `initFromHLOD`'s welding of exactly coincident vertices, then the neighbors.
    pub fn new(positions: &[V3], triangles: &[[u32; 3]]) -> Self {
        let mut parent = vec![u32::MAX; positions.len()];
        let mut vertices = vec![];
        let mut source = vec![];
        let mut index = vec![0u32; positions.len()];
        for j in 0..positions.len() {
            if parent[j] != u32::MAX {
                index[j] = index[parent[j] as usize];
                continue;
            }
            parent[j] = j as u32;
            index[j] = vertices.len() as u32;
            vertices.push(positions[j]);
            source.push(j as u32);
            for k in j + 1..positions.len() {
                if parent[k] == u32::MAX && positions[k] == positions[j] {
                    parent[k] = j as u32;
                }
            }
        }
        let polygons: Vec<[u32; 3]> = triangles
            .iter()
            .map(|t| t.map(|v| index[v as usize]))
            .collect();
        let normals = polygon_normals(&vertices, &polygons);
        let mut neighbors = vec![vec![]; polygons.len()];
        for i in 0..polygons.len() {
            for j in 0..polygons.len() {
                if i == j || neighbors[i].len() >= 3 {
                    continue;
                }
                let (p, q) = (polygons[i], polygons[j]);
                let mut first: Option<(usize, usize)> = None;
                let mut edge = None;
                let mut skip = false;
                'scan: for a in 0..3 {
                    for (b, &qb) in q.iter().enumerate() {
                        if p[a] != qb {
                            continue;
                        }
                        match (first, edge) {
                            (None, _) => first = Some((a, b)),
                            (Some((a0, b0)), None) => {
                                // The shared edge must run opposite ways in the two polygons.
                                let dir = |d: i32| (d < 0) ^ (d.abs() & 2 != 0);
                                if dir(a as i32 - a0 as i32) != dir(b as i32 - b0 as i32) {
                                    if (dot(normals[i], normals[j]) + 1.0).abs() <= 0.01 {
                                        continue;
                                    }
                                    edge = Some([p[a0], p[a]]);
                                }
                            }
                            (Some(_), Some(_)) => {
                                skip = true;
                                break 'scan;
                            }
                        }
                    }
                }
                if let (false, Some(e)) = (skip, edge) {
                    neighbors[i].push((j, e));
                }
            }
        }
        Mesh {
            vertices,
            polygons,
            normals,
            neighbors,
            mesh: 0,
            source,
        }
    }
    /// This geometry's vertices and polygon normals in an animated pose of its model
    /// mesh (`positions` in source vertex order), as the original's shadow follows the
    /// mesh's current transform.
    pub fn posed(&self, positions: &[V3]) -> Option<(Vec<V3>, Vec<V3>)> {
        let vertices = self
            .source
            .iter()
            .map(|&i| positions.get(i as usize).copied())
            .collect::<Option<Vec<V3>>>()?;
        let normals = polygon_normals(&vertices, &self.polygons);
        Some((vertices, normals))
    }
    /// `buildSilhouette` on the stored (bind) pose.
    #[cfg(test)]
    pub fn silhouette(&self, light: V3) -> Vec<[u32; 2]> {
        self.silhouette_of(&self.vertices, &self.normals, light)
    }
    /// `buildSilhouette`: edges between polygons facing the light and polygons that do
    /// not, oriented by the lit polygon, plus a lit polygon's edges without a
    /// neighbor.
    fn silhouette_of(&self, vertices: &[V3], normals: &[V3], light: V3) -> Vec<[u32; 2]> {
        let visible: Vec<bool> = self
            .polygons
            .iter()
            .zip(normals)
            .map(|(p, n)| dot(sub(vertices[p[0] as usize], light), *n) < 0.0)
            .collect();
        let mut processed = vec![false; self.polygons.len()];
        let mut edges = vec![];
        let edge_of = |lit: usize, other: usize| -> [u32; 2] {
            let shared = self.neighbors[lit]
                .iter()
                .find(|(n, _)| *n == other)
                .map_or([0; 2], |(_, e)| *e);
            let p = self.polygons[lit];
            if p[0] != shared[0] && p[0] != shared[1] {
                [p[1], p[2]]
            } else if p[1] != shared[0] && p[1] != shared[1] {
                [p[2], p[0]]
            } else {
                [p[0], p[1]]
            }
        };
        for i in 0..self.polygons.len() {
            let mut neighborless = false;
            for slot in 0..3 {
                let other = self.neighbors[i].get(slot).map(|(n, _)| *n);
                if other.is_some_and(|o| processed[o]) {
                    continue;
                }
                if visible[i] {
                    match other {
                        None => neighborless = true,
                        Some(o) if !visible[o] => edges.push(edge_of(i, o)),
                        _ => {}
                    }
                } else if let Some(o) = other.filter(|&o| visible[o]) {
                    edges.push(edge_of(o, i));
                }
            }
            if neighborless {
                // addNeighborlessEdges: this polygon's edges no neighbor shares.
                let p = self.polygons[i];
                for k in 0..3 {
                    let (s, e) = (p[k], p[(k + 1) % 3]);
                    let shared = self.neighbors[i]
                        .iter()
                        .any(|(_, n)| (n[0] == s && n[1] == e) || (n[1] == s && n[0] == e));
                    if !shared {
                        edges.push([s, e]);
                    }
                }
            }
            processed[i] = true;
        }
        edges
    }
}

/// One shadow caster type: its shadow meshes (posed in model space) and settings.
#[derive(Debug, Clone, Default)]
pub struct Caster {
    pub meshes: Vec<Mesh>,
    /// `setShadowLengthScale`: tan(ShadowSizeX degrees), 0 for no clamp.
    pub length_scale: f32,
}
impl Caster {
    /// `W3DShadowGeometry::initFromHLOD`: every mesh except skins and alpha or
    /// translucent meshes without CAST_SHADOW.
    pub fn new(model: &rgenerals_assets::w3d::LoadedModel, size_x: f32) -> Self {
        let meshes = model
            .meshes
            .iter()
            .enumerate()
            .filter(|(_, m)| m.attributes & GEOMETRY_TYPE != SKIN)
            .filter(|(_, m)| {
                !m.material.as_ref().is_some_and(blended) || m.attributes & CAST_SHADOW != 0
            })
            .map(|(i, m)| Mesh {
                mesh: i,
                ..Mesh::new(&m.positions, &m.triangles)
            })
            .collect();
        Caster {
            meshes,
            length_scale: if size_x != 0.0 {
                (size_x / 180.0 * std::f32::consts::PI).tan()
            } else {
                0.0
            },
        }
    }
}

/// `MeshClass::Load_W3D`'s `Is_Alpha() || Is_Translucent()` from the shaders the
/// first pass's polygons use (later passes are ignored): alpha testing, or blending
/// (a source blend other than ONE or a nonzero destination blend) without it.
fn blended(material: &rgenerals_assets::w3d::Material) -> bool {
    let used = |s: &[u8; 16]| s[12] == 1 || s[3] != 0 || s[7] != 1;
    if material.triangle_shader_ids.is_empty() {
        used(&material.shader)
    } else {
        material
            .triangle_shader_ids
            .iter()
            .any(|&i| used(&material.shaders[i]))
    }
}

/// `MeshClass::Load_W3D`'s `Is_Alpha` alone: some first-pass polygon blends (a
/// source blend other than ONE or a nonzero destination blend) without alpha testing.
pub fn alpha(material: &rgenerals_assets::w3d::Material) -> bool {
    let used = |s: &[u8; 16]| s[12] != 1 && (s[3] != 0 || s[7] != 1);
    if material.triangle_shader_ids.is_empty() {
        used(&material.shader)
    } else {
        material
            .triangle_shader_ids
            .iter()
            .any(|&i| used(&material.shaders[i]))
    }
}

/// Per ThingTemplate index: its `Shadow = SHADOW_VOLUME` caster, from the template's
/// draw model and ShadowSizeX (`W3DVolumetricShadowManager::addShadow`), shared per
/// model and size.
pub fn casters(
    catalog: &rgenerals_assets::data::Catalog,
    templates: &[rgenerals_sim::objects::ThingTemplate],
    model: &mut dyn FnMut(&str) -> Option<rgenerals_assets::w3d::LoadedModel>,
) -> Vec<Option<std::sync::Arc<Caster>>> {
    let things = rgenerals_assets::data::Things::build(catalog).ok();
    let mut cache: std::collections::HashMap<(String, u32), Option<std::sync::Arc<Caster>>> =
        Default::default();
    templates
        .iter()
        .map(|t| {
            let thing = things.as_ref()?.get(&t.name)?;
            let field = |k: &str| thing.fields.iter().find(|(n, _)| n == k).map(|(_, v)| v);
            let shadow = field("Shadow")
                .map(crate::particles::tokens)
                .unwrap_or_default();
            if !shadow.iter().any(|s| s == "SHADOW_VOLUME") {
                return None;
            }
            let size_x = field("ShadowSizeX")
                .and_then(|v| crate::particles::reals(v).first().copied())
                .unwrap_or(0.0);
            let name = t.draw.as_ref()?.model.to_ascii_lowercase();
            cache
                .entry((name.clone(), size_x.to_bits()))
                .or_insert_with(|| {
                    model(&name).map(|m| std::sync::Arc::new(Caster::new(&m, size_x)))
                })
                .clone()
        })
        .collect()
}

/// Per static model: pose-following shadow geometry for the animated models of
/// SHADOW_VOLUME templates (`W3DVolumetricShadowManager::addShadow` builds the shadow
/// from the drawn render object, condition models included).
pub fn slot_casters(
    view: &crate::terrain::View,
    templates: &[rgenerals_sim::objects::ThingTemplate],
) -> Vec<Option<Caster>> {
    view.static_models
        .iter()
        .map(|m| {
            let unit = m.unit.split(":@").next().unwrap_or(&m.unit);
            let casts = templates
                .iter()
                .position(|t| t.name == unit)
                .is_some_and(|t| view.casters.get(t).is_some_and(Option::is_some));
            (casts && m.anim.is_some()).then(|| Caster::new(&m.model, 0.0))
        })
        .collect()
}

/// `updateMeshVolume`'s light: the sun raised to the caster's minimum elevation.
pub fn caster_light(sun: V3, length_scale: f32) -> V3 {
    let mut l = sun;
    if length_scale != 0.0 {
        let z = (l[0] * l[0] + l[1] * l[1]).sqrt() * length_scale;
        if z > l[2] {
            l[2] = z;
        }
    }
    l
}

/// The shadow volume side triangles of one caster at world transform `m` (rows of a
/// rigid 3x4 transform): per mesh, `updateMeshVolume`'s extrusion long enough for the
/// box's top corners to reach `floor_z`, `buildSilhouette` against the light in mesh
/// space, and `constructVolume`'s quads (edge, its extrusion, the next point).
#[cfg(test)]
pub fn volume(caster: &Caster, m: &[[f32; 4]; 3], light: V3, floor_z: f32, out: &mut Vec<V3>) {
    volume_posed(caster, None, m, light, floor_z, out);
}

/// One actor's animated model state: each model mesh's posed positions (source
/// vertex order, model space) and whether it is hidden (`Is_Not_Hidden_At_All`).
pub struct Posed<'a> {
    pub positions: Vec<&'a [V3]>,
    pub hidden: Vec<bool>,
}

/// `volume` with the meshes in `pose` (`W3DVolumetricShadow::Update` uses each mesh's
/// current transform and skips hidden meshes); without one, the bind pose.
#[cfg(test)]
pub fn volume_posed(
    caster: &Caster,
    pose: Option<&Posed>,
    m: &[[f32; 4]; 3],
    light: V3,
    floor_z: f32,
    out: &mut Vec<V3>,
) {
    let start = out.len();
    volume_in_object(caster, pose, m, light, floor_z, out);
    for p in &mut out[start..] {
        *p = place(m, *p);
    }
}

/// A point in object space at world transform `m`.
pub fn place(m: &[[f32; 4]; 3], p: V3) -> V3 {
    [0, 1, 2].map(|i| m[i][0] * p[0] + m[i][1] * p[1] + m[i][2] * p[2] + m[i][3])
}

/// `updateMeshVolume`'s test whether a volume built at transform `built` still serves
/// at `now`: no row turned past `cosAngleToCare` (0.2 degrees; the rows' unnormalized
/// dot products, in the order the original tests them) and the object rose or sank
/// no more than `SHADOW_EXTRUSION_BUFFER`. The sun never moves within a lighting.
pub fn volume_holds(built: &[[f32; 4]; 3], now: &[[f32; 4]; 3]) -> bool {
    let care = (0.2 * std::f32::consts::PI / 180.0).cos();
    let turned = (0..3).any(|i| dot(row(built, i), row(now, i)).abs() < care);
    !turned && (now[2][3] - built[2][3]).abs() <= EXTRUSION_BUFFER
}
fn row(m: &[[f32; 4]; 3], i: usize) -> V3 {
    [m[i][0], m[i][1], m[i][2]]
}

/// `volume_posed` before the transform: `constructVolume`'s object-space volume,
/// which `updateMeshVolume` keeps while the object neither turns nor rises.
pub fn volume_in_object(
    caster: &Caster,
    pose: Option<&Posed>,
    m: &[[f32; 4]; 3],
    light: V3,
    floor_z: f32,
    out: &mut Vec<V3>,
) {
    let apply = |p: V3| place(m, p);
    // The inverse of the rigid transform: R^T (p - t).
    let t = [m[0][3], m[1][3], m[2][3]];
    let inv = |p: V3| {
        let d = sub(p, t);
        [0, 1, 2].map(|j| m[0][j] * d[0] + m[1][j] * d[1] + m[2][j] * d[2])
    };
    let light_obj = inv(light);
    for mesh in &caster.meshes {
        if mesh.vertices.is_empty() {
            continue;
        }
        let posed = match pose {
            Some(pose) => {
                if pose.hidden.get(mesh.mesh).copied().unwrap_or(false) {
                    continue;
                }
                pose.positions.get(mesh.mesh).and_then(|p| mesh.posed(p))
            }
            None => None,
        };
        let (vertices, normals) = match &posed {
            Some((v, n)) => (v.as_slice(), n.as_slice()),
            None => (mesh.vertices.as_slice(), mesh.normals.as_slice()),
        };
        let (mut lo, mut hi) = (apply(vertices[0]), apply(vertices[0]));
        for p in vertices.iter().map(|&p| apply(p)) {
            for k in 0..3 {
                lo[k] = lo[k].min(p[k]);
                hi[k] = hi[k].max(p[k]);
            }
        }
        let mut longest = 0.0f32;
        for corner in [
            [hi[0], hi[1]],
            [lo[0], hi[1]],
            [lo[0], lo[1]],
            [hi[0], lo[1]],
        ] {
            let c = [corner[0], corner[1], hi[2]];
            let ray = sub(c, light);
            let len = length(ray);
            if len == 0.0 {
                continue;
            }
            let unit = scale(ray, 1.0 / len);
            longest = longest.max(((c[2] - floor_z) / unit[2]).abs() / len);
        }
        for [s, e] in mesh.silhouette_of(vertices, normals, light_obj) {
            let (s, e) = (vertices[s as usize], vertices[e as usize]);
            let se = add(s, scale(sub(s, light_obj), longest));
            let ee = add(e, scale(sub(e, light_obj), longest));
            out.extend([s, se, e, e, se, ee]);
        }
    }
}

/// `Update`'s extrusion padding below the object's base: airborne objects reach the
/// terrain's lowest point, others use their stored padding.
pub fn floor_z(position: V3, ground: f32, min_height: f32, padding: f32) -> f32 {
    let offset = if (position[2] - ground).abs() >= AIRBORNE_DELTA {
        (position[2] - min_height).abs() + EXTRUSION_BUFFER
    } else {
        padding
    };
    position[2] - offset
}

/// `updateOptimalExtrusionPadding` for an immobile caster: rays from its box's top
/// corners toward the ground, sampled every two cells, find the lowest terrain the
/// shadow reaches (within 5 below the base); a cliff edge instead clamps the sun
/// elevation (returned as a new length scale). Returns (padding, length scale).
pub fn padding(
    lo: V3,
    hi: V3,
    position: V3,
    light: V3,
    length_scale: f32,
    height: &dyn Fn(f32, f32) -> f32,
) -> (f32, f32) {
    const MAX_EXTRUSION: f32 = 512.0 * 10.0;
    const UNDER_OBJECT: f32 = 5.0;
    const SAMPLING: f32 = 20.0;
    let clamp_angle = 80.0f32.to_radians();
    let mut scale_out = length_scale;
    let light = caster_light(light, length_scale);
    let mut base = position[2];
    let mut last_valid = position;
    for corner in [
        [hi[0], hi[1]],
        [lo[0], hi[1]],
        [lo[0], lo[1]],
        [hi[0], lo[1]],
    ] {
        let c = [corner[0], corner[1], hi[2]];
        let ray = sub(c, light);
        let len = length(ray);
        if len == 0.0 {
            continue;
        }
        let unit = scale(ray, 1.0 / len);
        // Cast_Ray against the terrain, marched in half-cell steps.
        let mut contact = None;
        let mut d = 0.0;
        while d <= MAX_EXTRUSION {
            let p = add(c, scale(unit, d));
            if p[2] <= height(p[0], p[1]) {
                contact = Some(p);
                break;
            }
            d += 5.0;
        }
        let Some(contact) = contact else {
            continue;
        };
        let shadow = [contact[0] - c[0], contact[1] - c[1], 0.0];
        let steps = (length(shadow) / SAMPLING).ceil().max(1.0) as i32;
        let step = 1.0 / steps as f32;
        let mut t = step;
        for j in 0..steps {
            let p = [c[0] + shadow[0] * t, c[1] + shadow[1] * t];
            let h = height(p[0], p[1]);
            if h < position[2] - UNDER_OBJECT {
                if j == 0 {
                    base = h;
                    scale_out = clamp_angle.tan();
                    break;
                }
                let r = sub(c, last_valid);
                let mut angle = (r[2] / length(r)).asin();
                if angle >= std::f32::consts::FRAC_PI_2 || angle <= 0.0 {
                    angle = clamp_angle;
                }
                scale_out = scale_out.max(angle.tan());
                break;
            }
            if h < base {
                base = h;
                last_valid = [p[0], p[1], base];
            }
            t += step;
        }
    }
    (position[2] - base + EXTRUSION_BUFFER, scale_out)
}

/// The winding that faces the camera for the volume triangles built here (game
/// right-handed space mapped to game client axes), so front faces increment the stencil
/// and back faces decrement it (`renderShadows`' CW then CCW passes).
pub const FRONT_FACE: wgpu::FrontFace = wgpu::FrontFace::Ccw;

/// `getShadowColor` as RGB.
pub fn color(argb: u32) -> [f32; 3] {
    [16, 8, 0].map(|s| ((argb >> s) & 0xff) as f32 / 255.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A closed unit cube, outward counter-clockwise (right-handed), 2 triangles a side
    /// with separate vertices per face as W3D exports them.
    pub(crate) fn cube(size: f32) -> (Vec<V3>, Vec<[u32; 3]>) {
        let h = size / 2.0;
        let faces: [[V3; 4]; 6] = [
            [[-h, -h, h], [h, -h, h], [h, h, h], [-h, h, h]],
            [[-h, h, -h], [h, h, -h], [h, -h, -h], [-h, -h, -h]],
            [[h, -h, -h], [h, h, -h], [h, h, h], [h, -h, h]],
            [[-h, -h, h], [-h, h, h], [-h, h, -h], [-h, -h, -h]],
            [[-h, h, h], [h, h, h], [h, h, -h], [-h, h, -h]],
            [[-h, -h, -h], [h, -h, -h], [h, -h, h], [-h, -h, h]],
        ];
        let (mut p, mut t) = (vec![], vec![]);
        for f in faces {
            let b = p.len() as u32;
            p.extend(f.map(|v| [v[0], v[1], v[2] + h]));
            t.extend([[b, b + 1, b + 2], [b, b + 2, b + 3]]);
        }
        (p, t)
    }

    /// Source-derived W3DShadowGeometry: a cube's 24 exported vertices weld to 8, every
    /// triangle finds its 3 neighbors, and a light above and to one side gives the
    /// closed 6-edge silhouette (4 lit faces' outline minus shared edges).
    #[test]
    fn cube_welds_finds_neighbors_and_a_closed_silhouette() {
        let (p, t) = cube(10.0);
        let m = Mesh::new(&p, &t);
        assert_eq!(m.vertices.len(), 8);
        assert!(m.neighbors.iter().all(|n| n.len() == 3));
        // Lit from +x, +y and +z: three faces lit, a 6-edge outline.
        let edges = m.silhouette([1000.0, 2000.0, 3000.0]);
        assert_eq!(edges.len(), 6, "{edges:?}");
        // Each silhouette vertex starts one edge and ends another (a closed loop).
        for [s, _] in &edges {
            assert_eq!(edges.iter().filter(|[_, e]| e == s).count(), 1);
        }
    }

    /// Source-derived updateMeshVolume/constructVolume: the side quads reach down to
    /// the floor under the top corners, away from the light.
    #[test]
    fn cube_volume_extrudes_away_from_the_light_to_the_floor() {
        let (p, t) = cube(10.0);
        let caster = Caster {
            meshes: vec![Mesh::new(&p, &t)],
            length_scale: 0.0,
        };
        let identity = [
            [1.0, 0.0, 0.0, 100.0],
            [0.0, 1.0, 0.0, 100.0],
            [0.0, 0.0, 1.0, 0.0],
        ];
        let light = [100.0 + 5000.0, 100.0, 5000.0];
        let mut tris = vec![];
        volume(&caster, &identity, light, -0.1, &mut tris);
        assert_eq!(tris.len(), 6 * 6);
        let far = tris.iter().fold(f32::MAX, |m, p| m.min(p[0]));
        // A 45-degree sun from +x: the top edge at height 10 lands ~10.1 west of the cube.
        assert!(far < 95.0 - 9.0 && far > 95.0 - 12.0, "{far}");
        // The bottom outline extrudes by the same factor, past the floor.
        assert!(tris.iter().any(|p| p[2] < -5.0));
        // ShadowSizeX clamps the sun's elevation (89 degrees: almost straight down).
        let high = caster_light(light, (89.0f32).to_radians().tan());
        assert!(high[2] > 5000.0 * 50.0);
    }

    /// The sun and the default shadow color.
    #[test]
    fn sun_sits_back_along_the_object_light_and_default_color() {
        let mut l = [Light::default(); 3];
        l[0].light_pos = [0.0, 3.0, -4.0];
        let s = sun(&l);
        assert!((s[1] + 6000.0).abs() < 1e-2 && (s[2] - 8000.0).abs() < 1e-2);
        assert!((color(DEFAULT_COLOR)[0] - 160.0 / 255.0).abs() < 1e-6);
        assert!(floor_z([0.0, 0.0, 50.0], 10.0, 5.0, 0.1) < 5.0);
        assert!((floor_z([0.0, 0.0, 10.5], 10.0, 5.0, 0.1) - 10.4).abs() < 1e-5);
    }

    /// The z-pass stencil count at a ground point seen from the camera: +1 for each
    /// camera-facing volume triangle (by FRONT_FACE in NDC) the eye-to-point segment
    /// crosses before it, -1 for each other one.
    fn stencil(tris: &[V3], camera: &crate::terrain::Camera, point: V3) -> i32 {
        crossings(tris, camera, point)
            .iter()
            .map(|&front| if front { 1 } else { -1 })
            .sum()
    }

    /// The volume triangles the eye-to-point segment crosses before it, in draw order:
    /// whether each faces the camera (by FRONT_FACE in NDC).
    fn crossings(tris: &[V3], camera: &crate::terrain::Camera, point: V3) -> Vec<bool> {
        let view = |p: V3| [p[0], p[2], p[1]];
        let [eye, _, _] = camera.basis();
        let target = view(point);
        let dir = sub(target, eye);
        let mut out = vec![];
        for t in tris.as_chunks::<3>().0 {
            let [a, b, c] = t.map(view);
            // Moller-Trumbore on the segment eye..target (excluding the end).
            let (e1, e2) = (sub(b, a), sub(c, a));
            let h = cross(dir, e2);
            let det = dot(e1, h);
            if det.abs() < 1e-9 {
                continue;
            }
            let f = 1.0 / det;
            let sv = sub(eye, a);
            let u = f * dot(sv, h);
            let q = cross(sv, e1);
            let v = f * dot(dir, q);
            let t = f * dot(e2, q);
            if u < 0.0 || v < 0.0 || u + v > 1.0 || t <= 0.0 || t >= 1.0 {
                continue;
            }
            let [pa, pb, pc] = [a, b, c].map(|p| camera.project(p).unwrap_or([0.0; 2]));
            // Pixel y runs down: flip to NDC before the winding test.
            let area = (pb[0] - pa[0]) * -(pc[1] - pa[1]) - -(pb[1] - pa[1]) * (pc[0] - pa[0]);
            let ccw = area > 0.0;
            out.push(ccw == (FRONT_FACE == wgpu::FrontFace::Ccw));
        }
        out
    }

    /// `renderShadows`' two passes: every increment, then saturating decrements.
    fn two_passes(fronts: &[bool]) -> u32 {
        let up = fronts.iter().filter(|&&f| f).count() as u32;
        let down = fronts.len() as u32 - up;
        up.saturating_sub(down)
    }

    /// Source-derived renderShadows order on the stock camera: a ground point seen
    /// through an airborne caster's volume (its side faces cross the view twice) stays
    /// unshaded after the increment pass and the decrement pass, while the point under
    /// the caster is shaded. One two-sided pass in triangle order can saturate a
    /// decrement at zero before its increment and shade the far ground.
    #[test]
    fn airborne_volume_shades_only_the_ground_beneath_it() {
        let Some(install) = rgenerals_assets::install::local() else {
            return;
        };
        let mut session = rgenerals_scenario::Session::default();
        let vfs = session.mount(&install).unwrap();
        let map = rgenerals_assets::map::load(vfs, "maps/tournament desert/tournament desert.map")
            .unwrap();
        let mut camera = crate::terrain::Camera::new(&map.terrain);
        let pos = [800.0, 800.0, 150.0];
        camera.set_look_at([pos[0], pos[1]]);
        let (p, t) = cube(20.0);
        let caster = Caster {
            meshes: vec![Mesh::new(&p, &t)],
            length_scale: 89.0f32.to_radians().tan(),
        };
        let m = [
            [1.0, 0.0, 0.0, pos[0]],
            [0.0, 1.0, 0.0, pos[1]],
            [0.0, 0.0, 1.0, pos[2]],
        ];
        let light = caster_light(
            [pos[0] + 3000.0, pos[1] - 2000.0, 6000.0],
            caster.length_scale,
        );
        let mut tris = vec![];
        volume(&caster, &m, light, -10.0, &mut tris);
        let under = [pos[0], pos[1], 0.0];
        assert_eq!(two_passes(&crossings(&tris, &camera, under)), 1);
        // Ground behind the column: the eye-to-ground segment enters and leaves the
        // column's sides.
        let [eye, _, _] = camera.basis();
        let eye = [eye[0], eye[2], eye[1]];
        let mid = [pos[0], pos[1], pos[2] * 0.5];
        let d = sub(mid, eye);
        let behind = add(eye, scale(d, -eye[2] / d[2]));
        let fronts = crossings(&tris, &camera, behind);
        assert_eq!(fronts.len(), 2, "{behind:?}");
        assert_eq!(two_passes(&fronts), 0);
        // In the reverse draw order a single saturating pass would leave it shaded.
        let single = fronts
            .iter()
            .rev()
            .fold(0u32, |c, &f| if f { c + 1 } else { c.saturating_sub(1) });
        assert_eq!(single, 1);
    }

    /// Local integration on Tournament Desert: a Crusader's volume under the map's
    /// morning sun, seen from the stock camera, counts at least +1 at a ground point its top
    /// shades and 0 on the sunlit side, so FRONT_FACE increments entering faces.
    #[test]
    fn stock_crusader_volume_counts_one_inside_its_shadow() {
        let Some(install) = rgenerals_assets::install::local() else {
            return;
        };
        let mut session = rgenerals_scenario::Session::default();
        let vfs = session.mount(&install).unwrap();
        let map = rgenerals_assets::map::load(vfs, "maps/tournament desert/tournament desert.map")
            .unwrap();
        let objects = *map
            .terrain
            .world
            .lighting
            .as_ref()
            .unwrap()
            .current()
            .unwrap()
            .1;
        let model = rgenerals_assets::w3d::load(vfs, "art/w3d/avleopard.w3d").unwrap();
        let caster = Caster::new(&model, 0.0);
        assert!(!caster.meshes.is_empty());
        let mut camera = crate::terrain::Camera::new(&map.terrain);
        let pos = [800.0, 800.0, 0.0];
        camera.set_look_at([pos[0], pos[1]]);
        let m = [
            [1.0, 0.0, 0.0, pos[0]],
            [0.0, 1.0, 0.0, pos[1]],
            [0.0, 0.0, 1.0, pos[2]],
        ];
        let light = sun(&objects);
        let mut tris = vec![];
        volume(&caster, &m, light, pos[2] - EXTRUSION_BUFFER, &mut tris);
        assert!(!tris.is_empty());
        let top = [pos[0], pos[1], model.bounds_max[2] * 0.8];
        let ray = sub(top, light);
        let shaded = add(top, scale(ray, -top[2] / ray[2]));
        let away = scale([ray[0], ray[1], 0.0], -60.0 / ray[0].hypot(ray[1]));
        let lit = add(pos, away);
        // Each of the Crusader's meshes casts its own volume; stencil >= 1 shades once.
        assert!(stencil(&tris, &camera, shaded) >= 1, "shaded {shaded:?}");
        assert_eq!(stencil(&tris, &camera, lit), 0, "lit {lit:?}");
    }

    /// Local integration: the stock Comanche's shadow follows its looping AVComanche
    /// animation (`mesh->Get_Transform()`), so the rotor's volume turns between frames
    /// while the chassis' stays put, and hiding the unbought rocket pods (its default
    /// HideSubObject) drops their volume.
    /// Source-derived: `updateMeshVolume` keeps a volume across any translation, a
    /// turn under 0.2 degrees and a rise up to `SHADOW_EXTRUSION_BUFFER`, and
    /// rebuilds it past either.
    #[test]
    fn volumes_rebuild_only_past_the_turn_and_rise_limits() {
        let at = |degrees: f32, [x, y, z]: V3| {
            let (s, c) = degrees.to_radians().sin_cos();
            [[c, -s, 0.0, x], [s, c, 0.0, y], [0.0, 0.0, 1.0, z]]
        };
        let built = at(30.0, [100.0, 50.0, 10.0]);
        assert!(volume_holds(&built, &at(30.0, [400.0, -20.0, 10.0])));
        assert!(volume_holds(&built, &at(30.1, [100.0, 50.0, 10.09])));
        assert!(!volume_holds(&built, &at(30.3, [100.0, 50.0, 10.0])));
        assert!(!volume_holds(&built, &at(30.0, [100.0, 50.0, 10.2])));
    }
    #[test]
    fn stock_comanche_rotor_shadow_turns_with_the_animation() {
        let Some(install) = rgenerals_assets::install::local() else {
            return;
        };
        let mut session = rgenerals_scenario::Session::default();
        let vfs = session.mount(&install).unwrap();
        let model = rgenerals_assets::w3d::load(vfs, "art/w3d/avcomanche.w3d").unwrap();
        let clip = rgenerals_assets::w3d::animation::load(vfs, "art/w3d/avcomanche.w3d", &model)
            .unwrap()
            .clip;
        let caster = Caster::new(&model, 89.0);
        let mesh = |name: &str| {
            let i = model
                .meshes
                .iter()
                .position(|m| m.name.ends_with(name))
                .unwrap();
            caster.meshes.iter().position(|m| m.mesh == i).unwrap()
        };
        let light = [5000.0, 3000.0, 8000.0];
        let m = [
            [1.0, 0.0, 0.0, 0.0],
            [0.0, 1.0, 0.0, 0.0],
            [0.0, 0.0, 1.0, 100.0],
        ];
        let at = |frame: f32, hidden: Vec<bool>, only: usize| {
            let pose = rgenerals_assets::w3d::animation::sample(&model, &clip, frame).unwrap();
            let posed = Posed {
                positions: pose.meshes.iter().map(|m| m.positions.as_slice()).collect(),
                hidden,
            };
            let single = Caster {
                meshes: vec![caster.meshes[only].clone()],
                length_scale: caster.length_scale,
            };
            let mut out = vec![];
            volume_posed(&single, Some(&posed), &m, light, -10.0, &mut out);
            out
        };
        let none = vec![false; model.meshes.len()];
        let rotor = mesh("PROPELLER01");
        let (a, b) = (at(0.0, none.clone(), rotor), at(5.0, none.clone(), rotor));
        assert!(!a.is_empty());
        assert_ne!(a, b, "the rotor's shadow turns");
        let chassis = mesh("CHASSIS");
        assert_eq!(
            at(0.0, none.clone(), chassis),
            at(5.0, none.clone(), chassis)
        );
        let pods = mesh("MISSILEUPGRADE");
        assert!(!at(0.0, none.clone(), pods).is_empty());
        let mut hidden = none;
        hidden[caster.meshes[pods].mesh] = true;
        assert!(at(0.0, hidden, pods).is_empty());
    }

    /// Local integration: stock Crusaders and Humvees are SHADOW_VOLUME casters (the
    /// Humvee's ShadowSizeX 45 clamps the sun to 45 degrees), Rangers use decals. The
    /// Comanche's chassis, blades and pods cast (their later passes blend, the first
    /// does not), as does its CAST_SHADOW rotor disc; only its additive muzzle flash is
    /// left out.
    #[test]
    fn stock_volume_casters_and_length_scales() {
        let Some(install) = rgenerals_assets::install::local() else {
            return;
        };
        let mut session = rgenerals_scenario::Session::default();
        let vfs = session.mount(&install).unwrap();
        let object = |id: u32, unit: &str, x: f32| {
            serde_json::json!({"id": id, "player": 1, "unit": unit, "position": [x, 600.0, 40.0],
                "module_tags": null, "aim_inputs": {"relative_angle": 0.0, "aim_delta": 0.0, "preventing_aim": false}})
        };
        let scenario = serde_json::json!({
            "schema_version": 2, "rules": rgenerals_sim::RULES,
            "seed": 1, "tick_limit": 10,
            "terrain": {"map": "maps/tournament desert/tournament desert.map", "active_boundary": 0},
            "objects": [object(1, "AmericaTankCrusader", 600.0), object(2, "AmericaVehicleHumvee", 700.0),
                object(3, "AmericaInfantryRanger", 800.0), object(4, "AmericaVehicleComanche", 900.0)],
            "messages": [],
            "construction": {"players": [{"player": 1, "money": 0}], "shroud_disabled": true},
        });
        let prepared = rgenerals_scenario::load_value(vfs, scenario).unwrap();
        let catalog = rgenerals_assets::data::Catalog::load(vfs).unwrap();
        let casters = casters(&catalog, &prepared.templates, &mut |m| {
            rgenerals_assets::w3d::load(vfs, &format!("art/w3d/{m}.w3d")).ok()
        });
        let index = |n: &str| prepared.templates.iter().position(|t| t.name == n).unwrap();
        let crusader = casters[index("AmericaTankCrusader")].clone().unwrap();
        assert!(crusader.meshes.len() > 3, "{}", crusader.meshes.len());
        assert!((crusader.length_scale - 1.0).abs() < 1e-5, "ShadowSizeX 45");
        let humvee = casters[index("AmericaVehicleHumvee")].clone().unwrap();
        assert!((humvee.length_scale - 1.0).abs() < 1e-5);
        assert!(casters[index("AmericaInfantryRanger")].is_none());
        let comanche = casters[index("AmericaVehicleComanche")].clone().unwrap();
        assert_eq!(comanche.meshes.len(), 7);
    }
}
