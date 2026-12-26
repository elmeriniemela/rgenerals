//! Map road bridges: Roads.ini `Bridge` templates and W3DBridge's section layout
//! (`W3DBridge::load`, `getBridgeInfo`, `getIndicesNVertices`). The layout feeds both
//! TerrainLogic's bridge rectangle and the client's bridge mesh.
use rgenerals_assets::{
    data::{Catalog, Value},
    map::objects::MapObject,
    vfs::VirtualFileSystem,
    w3d::LoadedModel,
};

/// MapObject FLAG_BRIDGE_POINT1 / FLAG_BRIDGE_POINT2.
pub const BRIDGE_POINT1: i32 = 0x10;
pub const BRIDGE_POINT2: i32 = 0x20;
/// W3DBridgeBuffer's BRIDGE_FLOAT_AMT above the height map.
pub const FLOAT: f32 = 0.25;
/// W3DBridgeBuffer MAX_BRIDGE_VERTEX, MAX_BRIDGE_INDEX and MAX_BRIDGES.
pub const MAX_VERTICES: usize = 12000;
pub const MAX_INDICES: usize = 2 * MAX_VERTICES;
pub const MAX_BRIDGES: usize = 200;

/// TerrainRoadType's bridge fields.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Template {
    pub name: String,
    pub scale: f32,
    /// BODY_PRISTINE, DAMAGED, REALLYDAMAGED and RUBBLE model and texture names.
    pub models: [String; 4],
    pub textures: [String; 4],
    /// `RadarColor` (TerrainRoadType's default black).
    pub radar_color: [i32; 3],
}
/// TheTerrainRoads->findBridge's list (exact names).
pub fn templates(catalog: &Catalog) -> Vec<Template> {
    catalog
        .of_kind("Bridge")
        .map(|b| {
            let mut t = Template {
                name: b.name().to_owned(),
                scale: 1.0,
                ..Default::default()
            };
            for e in &b.fields {
                let text = || match &e.value {
                    Value::Str(s) => s.clone(),
                    Value::Strings(v) | Value::Tokens(v) => v.first().cloned().unwrap_or_default(),
                    _ => String::new(),
                };
                match e.token.as_str() {
                    "BridgeScale" => t.scale = e.value.real().unwrap_or(1.0),
                    "BridgeModelName" => t.models[0] = text(),
                    "BridgeModelNameDamaged" => t.models[1] = text(),
                    "BridgeModelNameReallyDamaged" => t.models[2] = text(),
                    "BridgeModelNameBroken" => t.models[3] = text(),
                    "Texture" => t.textures[0] = text(),
                    "TextureDamaged" => t.textures[1] = text(),
                    "TextureReallyDamaged" => t.textures[2] = text(),
                    "TextureBroken" => t.textures[3] = text(),
                    "RadarColor" => {
                        if let Value::Ints(c) = &e.value
                            && let [r, g, b, ..] = c[..]
                        {
                            t.radar_color = [r, g, b];
                        }
                    }
                    _ => {}
                }
            }
            t
        })
        .collect()
}

/// A model's left, span and right sections (`W3DBridge::load`): the last sub-object
/// whose name starts with `<model>.BRIDGE_LEFT`, `.BRIDGE_SPAN` or `.BRIDGE_RIGHT`,
/// with its posed X extents and the left section's Y extent.
#[derive(Clone, Debug, PartialEq)]
pub struct Layout {
    pub left: usize,
    pub span: Option<usize>,
    pub right: Option<usize>,
    /// SECTIONAL_BRIDGE; false is FIXED_BRIDGE.
    pub sectional: bool,
    pub left_x: [f32; 2],
    pub span_x: [f32; 2],
    pub right_x: [f32; 2],
    pub y: [f32; 2],
    pub length: f32,
    pub scale: f32,
}
pub fn layout(model: &LoadedModel, name: &str, scale: f32) -> Option<Layout> {
    let find = |part: &str| {
        let prefix = format!("{name}.{part}").to_ascii_lowercase();
        model
            .meshes
            .iter()
            .rposition(|m| m.name.to_ascii_lowercase().starts_with(&prefix))
    };
    let left = find("BRIDGE_LEFT")?;
    let (span, right) = (find("BRIDGE_SPAN"), find("BRIDGE_RIGHT"));
    let extent = |mesh: usize, axis: usize| {
        model.meshes[mesh]
            .positions
            .iter()
            .fold([f32::MAX, -f32::MAX], |[lo, hi], p| {
                [lo.min(p[axis]), hi.max(p[axis])]
            })
    };
    let left_x = extent(left, 0);
    let y = extent(left, 1);
    let mut sectional = span.is_some() && right.is_some();
    let (span_x, right_x) = match (span, right) {
        (Some(s), Some(r)) if sectional => (extent(s, 0), extent(r, 0)),
        _ => ([left_x[1]; 2], [left_x[1]; 2]),
    };
    let length = (right_x[1] - left_x[0]).max(1.0);
    if sectional {
        // Sections must meet within 5% of the length.
        let error = 0.05 * length;
        if left_x[1] > span_x[0] + error || right_x[0] < span_x[1] - error {
            sectional = false;
        }
    }
    Some(Layout {
        left,
        span,
        right,
        sectional,
        left_x,
        span_x,
        right_x,
        y,
        length,
        scale,
    })
}

/// BridgeInfo: the end centers and the four corners at the model's Y extents.
pub use rgenerals_sim::bridge::Info;
impl Layout {
    /// W3DBridge::getBridgeInfo.
    pub fn info(&self, from: [f32; 3], to: [f32; 3]) -> Info {
        let (dx, dy) = (to[0] - from[0], to[1] - from[1]);
        let len = (dx * dx + dy * dy).sqrt();
        let n = if len > 0.0 {
            [-dy / len, dx / len]
        } else {
            [0.0, 0.0]
        };
        let at = |p: [f32; 3], d: f32| [p[0] + n[0] * d, p[1] + n[1] * d, p[2]];
        let (max, min) = (self.y[1] * self.scale, self.y[0] * self.scale);
        Info {
            from,
            to,
            width: (self.y[1] - self.y[0]) * self.scale,
            from_left: at(from, max),
            from_right: at(from, min),
            to_left: at(to, max),
            to_right: at(to, min),
        }
    }
}

/// One bridge vertex in game axes, with its texture UV.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Vertex {
    pub position: [f32; 3],
    pub normal: [f32; 3],
    pub uv: [f32; 2],
}
fn normalized(v: [f32; 3]) -> [f32; 3] {
    let l = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    if l > 0.0 { v.map(|c| c / l) } else { v }
}
/// The shared buffers W3DBridgeBuffer::loadBridgesInVertexAndIndexBuffers fills.
#[derive(Default, Debug)]
pub struct Mesh {
    pub vertices: Vec<Vertex>,
    pub indices: Vec<u32>,
}
impl Mesh {
    /// getModelVertices + getModelIndices for one section; false when the buffers
    /// would overflow (the section and the rest of the bridge are dropped).
    fn section(
        &mut self,
        model: &LoadedModel,
        mesh: Option<usize>,
        x_offset: f32,
        axes: [[f32; 3]; 3],
        start: [f32; 3],
    ) -> bool {
        let Some(m) = mesh.map(|m| &model.meshes[m]) else {
            return false;
        };
        let (base, count) = (self.vertices.len(), m.positions.len());
        if base + count + 2 >= MAX_VERTICES
            || self.indices.len() + 3 * m.triangles.len() + 6 >= MAX_INDICES
        {
            return false;
        }
        let [vec, normal, z] = axes;
        let uvs = m.material.as_ref().map_or(&[][..], |mat| &mat.uvs[..]);
        for (i, p) in m.positions.iter().enumerate() {
            let along = |a: [f32; 3], b: [f32; 3], c: [f32; 3], v: [f32; 3]| {
                std::array::from_fn(|k| v[0] * a[k] + v[1] * b[k] + v[2] * c[k])
            };
            let local: [f32; 3] = along(vec, normal, z, [p[0] + x_offset, p[1], p[2]]);
            self.vertices.push(Vertex {
                position: std::array::from_fn(|k| local[k] + start[k]),
                normal: normalized(along(vec, normal, z, m.normals[i])),
                uv: uvs.get(i).copied().unwrap_or_default(),
            });
        }
        self.indices
            .extend(m.triangles.iter().flat_map(|t| t.map(|i| base as u32 + i)));
        true
    }
    /// W3DBridge::getIndicesNVertices: a fixed bridge stretches its left section from
    /// `from` to `to`; a sectional one repeats the span to fill the length.
    /// Returns the bridge's index range (`m_firstIndex`, `m_numPolygons`): the sections
    /// written before an overflow stay drawn.
    pub fn add(
        &mut self,
        layout: &Layout,
        model: &LoadedModel,
        from: [f32; 3],
        to: [f32; 3],
    ) -> std::ops::Range<u32> {
        let start = self.indices.len() as u32;
        self.add_sections(layout, model, from, to);
        start..self.indices.len() as u32
    }
    fn add_sections(&mut self, layout: &Layout, model: &LoadedModel, from: [f32; 3], to: [f32; 3]) {
        let mut vec = std::array::from_fn::<_, 3, _>(|k| to[k] - from[k]);
        let len2 = vec.iter().map(|v| v * v).sum::<f32>();
        if len2 < 1.0 {
            vec = normalized(vec);
        }
        let length = vec.iter().map(|v| v * v).sum::<f32>().sqrt();
        let n = normalized([-vec[1], vec[0], 0.0]);
        // The slope rotates about Y only, whatever the bridge's heading.
        let dz = (to[2] - from[2]) / length;
        let z = [-dz, 0.0, (1.0 - dz * dz).sqrt()];
        let s = layout.scale;
        let (normal, z) = (n.map(|c| c * s), z.map(|c| c * s));
        let x_offset = -layout.left_x[0];
        if layout.span.is_none() {
            let vec = vec.map(|c| c / layout.length);
            self.section(model, Some(layout.left), x_offset, [vec, normal, z], from);
            return;
        }
        let span = layout.right_x[0] - layout.left_x[1];
        let spans = if layout.sectional {
            let spannable = length - (layout.length - span);
            ((spannable + span / 2.0) / span).floor().max(0.0) as i32
        } else {
            1
        };
        let bridge = layout.length + (spans - 1) as f32 * span;
        let vec = vec.map(|c| c / bridge);
        let axes = [vec, normal, z];
        if !self.section(model, Some(layout.left), x_offset, axes, from) {
            return;
        }
        for i in 0..spans {
            if !self.section(model, layout.span, x_offset + i as f32 * span, axes, from) {
                return;
            }
        }
        self.section(
            model,
            layout.right,
            x_offset + (spans - 1) as f32 * span,
            axes,
            from,
        );
    }
}

/// A map road bridge: W3DBridgeBuffer::loadBridges pairs each BRIDGE_POINT1 object
/// with the next object when it is a BRIDGE_POINT2 one.
#[derive(Clone, Debug, PartialEq)]
pub struct Bridge {
    pub template: Template,
    pub layout: Layout,
    pub info: Info,
    /// The BRIDGE_POINT1 object's index (its properties go to GenericBridge).
    pub object: usize,
}
/// Each map bridge whose template and pristine model load, in map order
/// (`addBridge`, at most MAX_BRIDGES); `height` is the height map's.
pub fn load(
    catalog: &Catalog,
    vfs: &VirtualFileSystem,
    objects: &[MapObject],
    height: &dyn Fn(f32, f32) -> f32,
) -> Vec<(Bridge, LoadedModel)> {
    let templates = templates(catalog);
    let mut out = vec![];
    let mut i = 0;
    while i < objects.len() {
        let o = &objects[i];
        i += 1;
        if o.flags & BRIDGE_POINT1 == 0 {
            continue;
        }
        let Some(o2) = objects.get(i) else {
            break;
        };
        if o2.flags & BRIDGE_POINT2 == 0 {
            continue;
        }
        i += 1;
        if out.len() >= MAX_BRIDGES {
            continue;
        }
        let at = |p: [f32; 3]| [p[0], p[1], height(p[0], p[1]) + FLOAT];
        let (from, to) = (at(o.position), at(o2.position));
        let Some(template) = templates.iter().find(|t| t.name == o.name) else {
            continue;
        };
        let name = &template.models[0];
        let Ok(model) =
            rgenerals_assets::w3d::load(vfs, &format!("art/w3d/{}.w3d", name.to_ascii_lowercase()))
        else {
            continue;
        };
        let Some(layout) = layout(&model, name, template.scale) else {
            continue;
        };
        let info = layout.info(from, to);
        out.push((
            Bridge {
                template: template.clone(),
                layout,
                info,
                object: i - 2,
            },
            model,
        ));
    }
    out
}

/// TerrainLogic's bridge list for a map, in creation order: the road bridges
/// A bridge's radar color and whether it is a road bridge.
pub type RadarBridge = ([i32; 3], bool);
/// `W3DBridgeBuffer::loadBridges` pairs at map load, then each landmark (IsBridge)
/// map object's box (`GameLogic::startNewGame`, `addLandmarkBridgeToLogic`) when the
/// world creates map objects. Each comes with W3DRadar's color for it:
/// `TheTerrainRoads->findBridge(getBridgeTemplateName())`'s RadarColor, white for a
/// landmark, whose template name (its object's) names no Roads.ini bridge; and
/// whether it is a road bridge, whose immortal GenericBridge object is not created.
pub fn logical(
    store: &crate::templates::Store,
    vfs: &VirtualFileSystem,
    map: &str,
    terrain: &rgenerals_sim::terrain::Terrain,
    landmarks: bool,
) -> rgenerals_assets::Result<Vec<(rgenerals_sim::bridge::Bridge, RadarBridge)>> {
    let (decoded, _) = rgenerals_assets::map::decode(&vfs.read(map)?)?;
    let objects = &decoded.world.objects;
    let height = |x: f32, y: f32| terrain.sample(x, y).map_or(0.0, |s| s.height);
    let mut out: Vec<_> = load(&store.catalog, vfs, objects, &height)
        .into_iter()
        .map(|(b, _)| {
            (
                rgenerals_sim::bridge::Bridge::new(b.info),
                (b.template.radar_color, true),
            )
        })
        .collect();
    let placed = if landmarks {
        self::landmarks(store, objects)?
    } else {
        vec![]
    };
    for o in placed {
        let g = store.geometry(&o.name)?;
        let pos = [
            o.position[0],
            o.position[1],
            o.position[2] + height(o.position[0], o.position[1]),
        ];
        let angle = crate::map_objects::normalize_angle(o.angle);
        out.push((
            rgenerals_sim::bridge::Bridge::new(Info::landmark(pos, angle, g.major, g.minor)),
            ([255; 3], false),
        ));
    }
    Ok(out)
}
/// The KINDOF_WALK_ON_TOP_OF_WALL map objects as `Pathfinder::addWallPiece`
/// records them, in map order.
pub fn walls(
    store: &crate::templates::Store,
    objects: &[MapObject],
) -> rgenerals_assets::Result<Vec<rgenerals_sim::terrain::WallPiece>> {
    let flags = crate::map_objects::FLAG_BRIDGE_FLAGS | crate::map_objects::FLAG_ROAD_FLAGS;
    let mut out = vec![];
    for o in objects.iter().filter(|o| o.flags & flags == 0) {
        if store.spawn_class(&o.name)?.is_some_and(|c| c.wall) {
            let g = store.geometry(&o.name)?;
            let sphere = g.shape == rgenerals_sim::partition::Shape::Sphere;
            out.push(rgenerals_sim::terrain::WallPiece {
                position: [o.position[0], o.position[1]],
                angle: crate::map_objects::normalize_angle(o.angle),
                major: g.major,
                minor: if sphere { g.major } else { g.minor },
                boxed: g.shape == rgenerals_sim::partition::Shape::Box,
            });
        }
    }
    Ok(out)
}
/// The landmark bridge map objects (IsBridge templates, not road/bridge points).
pub fn landmarks<'a>(
    store: &crate::templates::Store,
    objects: &'a [MapObject],
) -> rgenerals_assets::Result<Vec<&'a MapObject>> {
    let flags = crate::map_objects::FLAG_BRIDGE_FLAGS | crate::map_objects::FLAG_ROAD_FLAGS;
    let mut out = vec![];
    for o in objects.iter().filter(|o| o.flags & flags == 0) {
        if store.spawn_class(&o.name)?.is_some_and(|c| c.bridge) {
            out.push(o);
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Local integration: Roads.ini's KandaharBridge model splits into its three
    /// sections; a 300-unit bridge repeats the span twice and fills `from`..`to`, and
    /// BridgeInfo's corners sit at the scaled model Y extents.
    #[test]
    fn kandahar_bridge_repeats_its_span_to_fill_the_length() {
        let Some(install) = rgenerals_assets::install::local() else {
            return;
        };
        let mut session = crate::Session::default();
        let vfs = session.mount(&install).unwrap();
        let catalog = Catalog::load(vfs).unwrap();
        let template = templates(&catalog)
            .into_iter()
            .find(|t| t.name == "KandaharBridge")
            .unwrap();
        assert_eq!(
            (template.models[0].as_str(), template.textures[0].as_str()),
            ("CBWBridgeKH", "CBWBridgeKH.tga")
        );
        let model = rgenerals_assets::w3d::load(vfs, "art/w3d/cbwbridgekh.w3d").unwrap();
        let layout = layout(&model, "CBWBridgeKH", template.scale).unwrap();
        assert!(layout.sectional);
        let (from, to) = ([100.0, 100.0, 10.0], [400.0, 100.0, 10.0]);
        let info = layout.info(from, to);
        assert!((info.width - 142.192).abs() < 0.01, "{info:?}");
        assert!((info.from_left[1] - (100.0 + 71.86)).abs() < 0.01);
        assert!((info.to_right[1] - (100.0 - 70.332)).abs() < 0.01);
        let mut mesh = Mesh::default();
        let range = mesh.add(&layout, &model, from, to);
        let count = |m: Option<usize>| model.meshes[m.unwrap()].positions.len();
        let (left, span, right) = (
            count(Some(layout.left)),
            count(layout.span),
            count(layout.right),
        );
        assert_eq!(mesh.vertices.len(), left + 2 * span + right);
        assert_eq!(range, 0..mesh.indices.len() as u32);
        let xs = mesh.vertices.iter().map(|v| v.position[0]);
        let (lo, hi) = xs.fold((f32::MAX, f32::MIN), |(lo, hi), x| (lo.min(x), hi.max(x)));
        assert!(
            (lo - 100.0).abs() < 0.01 && (hi - 400.0).abs() < 0.01,
            "{lo} {hi}"
        );
        assert!(
            mesh.indices
                .iter()
                .all(|&i| (i as usize) < mesh.vertices.len())
        );
    }

    /// Local integration: Winding River's four bridge-point pairs become four
    /// KandaharBridge road bridges floating 0.25 above the height map.
    #[test]
    fn winding_river_bridges_pair_their_points() {
        let Some(install) = rgenerals_assets::install::local() else {
            return;
        };
        let mut session = crate::Session::default();
        let vfs = session.mount(&install).unwrap();
        let catalog = Catalog::load(vfs).unwrap();
        let path = "maps/winding river/winding river.map";
        let terrain = crate::terrain::load(vfs, path, 0).unwrap();
        let (map, _) = rgenerals_assets::map::decode(&vfs.read(path).unwrap()).unwrap();
        let height = |x: f32, y: f32| terrain.sample(x, y).unwrap().height;
        let bridges = load(&catalog, vfs, &map.world.objects, &height);
        assert_eq!(bridges.len(), 4);
        for (b, _) in &bridges {
            assert_eq!(b.template.name, "KandaharBridge");
            let [x, y, z] = b.info.from;
            assert_eq!(z, height(x, y) + FLOAT);
            assert_eq!(
                map.world.objects[b.object + 1].flags & BRIDGE_POINT2,
                BRIDGE_POINT2
            );
        }
    }
}
