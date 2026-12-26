//! W3DTerrainVisual::addProp, W3DPropDraw and W3DPropBuffer: static map scenery.
use rgenerals_assets::{data::Catalog, map::objects::MapObject, vfs::VirtualFileSystem};
use std::{collections::HashMap, sync::Arc};

/// The draw module this file ports.
pub const DRAW: &str = "W3DPropDraw";

pub struct Kind {
    pub model: rgenerals_assets::w3d::LoadedModel,
    pub plan: crate::model::Plan,
}
#[derive(Clone, Debug)]
pub struct Prop {
    pub kind: usize,
    pub position: [f32; 3],
    pub angle: f32,
    pub scale: f32,
    pub deleted: bool,
}
#[derive(Clone, Default)]
pub struct Props {
    pub kinds: Arc<Vec<Kind>>,
    pub objects: Vec<Prop>,
}
impl Props {
    pub fn load(
        catalog: &Catalog,
        vfs: &VirtualFileSystem,
        (objects, props): (&[MapObject], rgenerals_scenario::map_objects::MapProps),
        ground: &dyn Fn(f32, f32) -> f32,
        (night, snow): (bool, bool),
    ) -> Self {
        let mut out = Self::default();
        let Ok(things) = rgenerals_assets::data::Things::build(catalog) else {
            return out;
        };
        let mut kinds = vec![];
        let mut index = HashMap::new();
        for o in objects.iter().filter(|o| o.flags & (2 | 4 | 16 | 32) == 0) {
            let Some(t) = things.get(&o.name) else {
                continue;
            };
            if props.skips(t.is_kind_of("SHRUBBERY")) {
                continue;
            }
            let Some(name) = model_name(t, night, snow, props.fluff_to_props) else {
                continue;
            };
            if out.objects.len() >= 4000 {
                continue;
            }
            let key = name.to_ascii_lowercase();
            let kind = if let Some(&k) = index.get(&key) {
                k
            } else {
                if kinds.len() >= 64 {
                    continue;
                }
                let Ok(model) = rgenerals_assets::w3d::load(vfs, &format!("art/w3d/{key}.w3d"))
                else {
                    continue;
                };
                let plan = crate::model::prepare(&model);
                let k = kinds.len();
                kinds.push(Kind { model, plan });
                index.insert(key, k);
                k
            };
            let scale = t
                .fields
                .iter()
                .find(|(k, _)| k == "Scale")
                .and_then(|(_, v)| crate::particles::reals(v).first().copied())
                .unwrap_or(1.0);
            out.objects.push(Prop {
                kind,
                position: [
                    o.position[0],
                    o.position[1],
                    o.position[2] + ground(o.position[0], o.position[1]),
                ],
                angle: o.angle,
                scale,
                deleted: false,
            });
        }
        out.kinds = Arc::new(kinds);
        out
    }
    pub fn reset(&mut self) {
        for p in &mut self.objects {
            p.deleted = false;
        }
    }
    pub fn clear(&mut self, notice: &rgenerals_sim::objects::Notice) {
        for p in &mut self.objects {
            // Original uses the unscaled model sphere, even for scaled props.
            if clears(notice, p.position, self.kinds[p.kind].model.sphere.1) {
                p.deleted = true;
            }
        }
    }
}

/// startNewGame puts props, and with `fluff` (forceFluffToProp) removable, non-fence
/// fluff, into the prop buffer. W3DTerrainVisual::addProp selects its model for the
/// weather (SNOW) and the time of day (NIGHT).
fn model_name(
    t: &rgenerals_assets::data::ThingTemplate,
    night: bool,
    snow: bool,
    fluff: bool,
) -> Option<String> {
    if !t.is_kind_of("OPTIMIZED_TREE")
        && (t.is_kind_of("PROP")
            || (fluff
                && t.is_kind_of("CLEARED_BY_BUILD")
                && t.field("FenceWidth")
                    .and_then(|v| crate::particles::reals(v).first().copied())
                    .unwrap_or(0.0)
                    == 0.0))
    {
        let draw = rgenerals_scenario::templates::draw(t).ok()??;
        let flags: Vec<&str> = [(snow, "SNOW"), (night, "NIGHT")]
            .into_iter()
            .filter_map(|(on, flag)| on.then_some(flag))
            .collect();
        return crate::draw_state::matched(&draw, &flags)
            .map(|i| draw.condition_models[i].model.clone())
            .filter(|m| !m.is_empty());
    }
    t.draws
        .iter()
        .find(|d| d.module.name == DRAW)?
        .module
        .fields
        .iter()
        .find(|e| e.token == "ModelName")
        .and_then(|e| crate::particles::tokens(&e.value).first().cloned())
}

/// Both terrain buffers build a cylinder of height 5*r, radius 2*r and angle 0.
pub fn clears(notice: &rgenerals_sim::objects::Notice, at: [f32; 3], radius: f32) -> bool {
    let rgenerals_sim::objects::Notice::ClearScenery {
        position,
        geometry,
        height,
        angle,
    } = *notice
    else {
        return false;
    };
    rgenerals_sim::construction::collides(
        position,
        geometry,
        height,
        angle,
        at,
        rgenerals_sim::partition::Geometry {
            shape: rgenerals_sim::partition::Shape::Cylinder,
            small: false,
            major: 2.0 * radius,
            minor: 2.0 * radius,
        },
        5.0 * radius,
        0.0,
    )
}

#[cfg(test)]
mod tests {
    /// Local integration: installed map props and trees follow BuildAssistant's
    /// client notice when a stock dozer places a plant, and restart restores them.
    #[test]
    fn tournament_desert_props_load_and_construction_clears_scenery() {
        let Some(install) = rgenerals_assets::install::local() else {
            return;
        };
        let mut session = rgenerals_scenario::Session::default();
        let vfs = session.mount(&install).unwrap();
        let fixture = serde_json::json!({
            "schema_version": 2, "rules": rgenerals_sim::RULES, "seed": 1, "tick_limit": 32,
            "terrain": {"map": "maps/tournament desert/tournament desert.map", "active_boundary": 0},
            // Shroud off leaves fog: keep the site within the dozer's sight.
            "objects": [{"id": 1, "player": 1, "unit": "AmericaVehicleDozer", "position": [450., 500., 40.],
                "module_tags": null, "aim_inputs": {"relative_angle": 0., "aim_delta": 0., "preventing_aim": false}}],
            "messages": [
                {"tick": 0, "player": 1, "message": {"type": "create_selected_group", "new_group": true, "objects": [1]}},
                {"tick": 30, "player": 1, "message": {"type": "dozer_construct", "unit": "AmericaPowerPlant", "position": [600., 500., 40.], "angle": 0.}}],
            "construction": {"players": [{"player": 1, "money": 10000}], "shroud_disabled": true}
        });
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join(format!("../../target/scenery-{}.json", std::process::id()));
        std::fs::write(&path, serde_json::to_vec(&fixture).unwrap()).unwrap();
        let (mut player, view, catalog) = crate::present(vfs, &path).unwrap();
        std::fs::remove_file(path).unwrap();
        let things = rgenerals_assets::data::Things::build(&catalog).unwrap();
        let placed = view
            .map
            .terrain
            .world
            .objects
            .iter()
            .filter(|o| {
                things
                    .get(&o.name)
                    .is_some_and(|t| super::model_name(t, false, false, true).is_some())
            })
            .count();
        assert_eq!(
            player.props.objects.len(),
            placed,
            "every placed prop loads"
        );
        assert_ne!(placed, 0);
        for k in player.props.kinds.iter() {
            assert!(!k.plan.vertices.is_empty() && !k.plan.indices.is_empty());
            assert!(!k.model.textures.is_empty(), "{}", k.model.name);
            assert!(
                k.model.omitted_subobjects.is_empty(),
                "{}: {:?}",
                k.model.name,
                k.model.omitted_subobjects
            );
            assert!(k.model.sphere.1 > 0.0);
        }
        println!(
            "props: {} instances, {} kinds",
            placed,
            player.props.kinds.len()
        );
        player.props.objects.truncate(1);
        player.props.objects[0].position = [600., 500., 40.];
        let mut outside = player.props.objects[0].clone();
        outside.position = [1500., 1500., 40.];
        player.props.objects.push(outside);
        let mut above = player.props.objects[0].clone();
        above.position[2] = 1000.;
        player.props.objects.push(above);
        player.forest.trees.truncate(1);
        player.forest.trees[0].location = [600., 500., 40.];
        let revision = player.forest.revision;
        for _ in 0..30 {
            player.single_step();
        }
        assert!(!player.props.objects[0].deleted && !player.forest.trees[0].deleted);
        player.single_step();
        assert!(
            player
                .world
                .core()
                .notices()
                .iter()
                .any(|n| matches!(n, rgenerals_sim::objects::Notice::ClearScenery { .. }))
        );
        assert_eq!(
            player
                .props
                .objects
                .iter()
                .map(|p| p.deleted)
                .collect::<Vec<_>>(),
            [true, false, false]
        );
        assert!(player.forest.trees[0].deleted);
        assert!(player.forest.revision > revision);
        let checksum = player.world.core().checksum();
        player
            .props
            .clear(&rgenerals_sim::objects::Notice::ClearScenery {
                position: [600., 500., 40.],
                geometry: rgenerals_sim::partition::Geometry {
                    shape: rgenerals_sim::partition::Shape::Box,
                    small: false,
                    major: 30.,
                    minor: 30.,
                },
                height: 30.,
                angle: 0.,
            });
        assert_eq!(player.world.core().checksum(), checksum);
        player.restart();
        assert!(player.props.objects.iter().all(|p| !p.deleted));
        assert!(player.forest.trees.iter().all(|p| !p.deleted));
    }
}
