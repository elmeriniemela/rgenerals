//! Installed content decoding (local integration). Skips without the local game
//! data.
use crate::common::vfs;

const MAP: &str = "maps/tournament desert/tournament desert.map";

/// Tournament Desert's GlobalLighting (version 3): a MORNING map whose first terrain
/// light is warm and low; the two extra terrain lights are zero.
#[test]
fn map_global_lighting_decodes() {
    let Some(vfs) = vfs() else { return };
    let map = rgenerals_assets::map::load(vfs, MAP).unwrap();
    let lighting = map.terrain.world.lighting.as_ref().unwrap();
    assert_eq!(lighting.time_of_day, 1);
    let (terrain, objects) = lighting.current().unwrap();
    assert_eq!(terrain[0].ambient, [0.5, 0.39, 0.3]);
    assert_eq!(terrain[0].diffuse, [0.9, 0.71, 0.6]);
    assert_eq!(terrain[0].light_pos, [-0.96, 0.05, -0.29]);
    assert_eq!(terrain[1].diffuse, [0.0; 3]);
    assert_eq!(objects[0].diffuse, [0.9, 0.7, 0.6]);
    assert!(lighting.shadow_color.is_some());
}

/// Source-derived AnimatedParticleSysBoneClientUpdate: a template with it keeps its
/// first model draw's ParticleSysBone systems on the animated bones, as
/// ParticlesAttachedToAnimatedBones does. All 32 stock templates with the client
/// update (rocket pads, the train bridge, cinematic aircraft) also set the field.
#[test]
fn animated_bone_client_update_follows_animated_bones() {
    let Some(vfs) = vfs() else { return };
    let catalog = rgenerals_assets::data::Catalog::load(vfs).unwrap();
    let things = rgenerals_assets::data::Things::build(&catalog).unwrap();
    let mut updated = vec![];
    for t in &things.templates {
        let Ok(Some(draw)) = rgenerals_scenario::templates::draw(t) else {
            continue;
        };
        let client = t
            .client_updates
            .iter()
            .any(|m| m.module.name == rgenerals_scenario::templates::ANIMATED_BONE_UPDATE);
        let field = t.draws.iter().any(|m| {
            m.module
                .fields
                .iter()
                .any(|e| e.token == "ParticlesAttachedToAnimatedBones")
        });
        assert_eq!(draw.animated_particles, client || field, "{}", t.name);
        if client {
            updated.push(t.name.as_str());
        }
    }
    assert_eq!(updated.len(), 32, "{updated:?}");
    assert!(updated.contains(&"BaikonurRocketPad"));
}
