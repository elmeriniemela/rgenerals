//! Viewer presentation on installed content, headless. The default run checks one
//! short scenario; `--include-ignored` adds the full sweep for viewer changes. Each map scenario steps
//! through the real playback/presentation path and must keep the plain world's
//! per-tick checksums, pass its expectations and pose/place every unit as the
//! object conditions and partition say. Skips without RSAGE_PROFILE.
use crate::{input, playback, prepare, presentation, scene, terrain};
use rsage_assets::{profile::Profile, vfs::VirtualFileSystem};
use serde_json::{Value, json};
use std::{path::PathBuf, sync::OnceLock};

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn vfs() -> Option<&'static VirtualFileSystem> {
    static VFS: OnceLock<Option<VirtualFileSystem>> = OnceLock::new();
    let vfs = VFS
        .get_or_init(|| {
            let path = root().join(std::env::var_os("RSAGE_PROFILE")?);
            Some(VirtualFileSystem::mount(&Profile::load(&path).unwrap()).unwrap())
        })
        .as_ref();
    if vfs.is_none() {
        eprintln!("skipped: set RSAGE_PROFILE to run installed-content tests");
    }
    vfs
}

/// Geometry hash of every whole frame of a clip, from the asset sampler.
fn poses(
    vfs: &VirtualFileSystem,
    model: &rsage_assets::w3d::LoadedModel,
    path: &str,
) -> Vec<String> {
    let clip = rsage_assets::w3d::animation::load(vfs, path, model).unwrap();
    (0..clip.clip.frame_count)
        .map(|f| {
            rsage_assets::w3d::animation::sample(model, &clip.clip, f as f32)
                .unwrap()
                .geometry_sha256
        })
        .collect()
}

/// Original clip loop wrap (`advance_loop`) at binary32.
fn advance(frame: f32, delta: f32, frames: u32) -> f32 {
    let end = (frames - 1) as f32;
    let mut frame = frame + delta;
    if frame >= end {
        frame -= end;
    }
    if frame >= end { 0.0 } else { frame }
}

fn map_scenarios() -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = std::fs::read_dir(root().join("scenarios"))
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| {
            p.extension().is_some_and(|e| e == "json")
                && serde_json::from_slice::<Value>(&std::fs::read(p).unwrap()).unwrap()["terrain"]
                    .is_object()
        })
        .collect();
    out.sort();
    out
}

/// Worst drawn height of a ground unit's model foot above the drawn terrain mesh
/// under it (the mesh the viewer actually uploads), in world units.
fn float_above_mesh(
    view: &terrain::View,
    player: &playback::Playback,
    foot: f32,
    ground_ids: &[u32],
) -> f32 {
    let core = player.world.core().unwrap();
    let instances = view.instances(player);
    let mut worst = f32::MIN;
    for (inst, id) in instances.iter().zip(ground_ids) {
        let _ = core.object(*id).unwrap();
        let (x, y) = (inst.position[0], inst.position[2]);
        let mesh = view.mesh_height(x, y).unwrap();
        worst = worst.max(inst.position[1] - foot - mesh);
    }
    worst
}

/// Static vehicle preparation shares authoritative instance positions and yaw.
/// A scenario whose primary model is not specially presented: the viewer's playback stays
/// in lockstep with a plain world and the HUD draws every frame.
fn present_lockstep(vfs: &VirtualFileSystem, path: &std::path::Path) -> String {
    let (mut player, mut view) = prepare(vfs, path, true).unwrap();
    let mut plain = rsage_scenario::load_with_vfs(vfs, path).unwrap().initial;
    let classification = serde_json::to_value(&view.plan).unwrap()["classification_sha256"]
        .as_str()
        .unwrap()
        .to_owned();
    while !player.finished() {
        player.single_step();
        plain.step(|_| {});
        assert_eq!(player.world.checksum(), plain.checksum());
        view.update_actor_poses(&player).unwrap();
        let _ = scene::draw(&player, "dozer-repair.json");
    }
    assert!(player.passed());
    classification
}

fn present_dozer(vfs: &VirtualFileSystem, path: &std::path::Path) -> String {
    let (mut player, mut view) = prepare(vfs, path, true).unwrap();
    let mut plain = rsage_scenario::load_with_vfs(vfs, path).unwrap().initial;
    assert!(player.rifle.is_none());
    assert!(
        view.model
            .as_ref()
            .unwrap()
            .name
            .eq_ignore_ascii_case("AVCONSTDOZ_A")
    );
    let plan = view.model_plan.as_ref().unwrap();
    assert!(!plan.vertices.is_empty());
    assert!(
        plan.batches
            .iter()
            .any(|b| b.alpha_blended && !b.depth_write)
    );
    let classification = serde_json::to_value(&view.plan).unwrap()["classification_sha256"]
        .as_str()
        .unwrap()
        .to_owned();
    while !player.finished() {
        player.single_step();
        plain.step(|_| {});
        assert_eq!(player.world.checksum(), plain.checksum());
        view.update_actor_poses(&player).unwrap();
        assert!(view.animated_vertices().is_none());
        let _ = scene::draw(&player, "dozer-move-map.json");
        let core = player.world.core().unwrap();
        let o = core.object(143).unwrap();
        let instances = view.instances(&player);
        assert_eq!(instances.len(), 1);
        let foot = terrain::FOOT;
        assert_eq!(
            instances[0].position,
            [o.position[0], foot + o.position[2], o.position[1]]
        );
        let float = float_above_mesh(&view, &player, foot, &[143]);
        assert!(
            player.world.tick() < 3 || float.abs() < 3.0,
            "dozer drawn {float} above the terrain mesh"
        );
        assert_eq!(
            instances[0].yaw,
            -core.partition().unwrap().entry(143).unwrap().angle
        );
    }
    assert!(player.passed());
    player.restart();
    assert_eq!(player.world.tick(), 0);
    assert!(player.rifle.is_none() && view.animated_vertices().is_none());
    classification
}

/// Static Chinook preparation: instance positions keep the authoritative altitude.
fn present_chinook(vfs: &VirtualFileSystem, path: &std::path::Path) -> String {
    let (mut player, mut view) = prepare(vfs, path, true).unwrap();
    let mut plain = rsage_scenario::load_with_vfs(vfs, path).unwrap().initial;
    assert!(player.rifle.is_none());
    assert!(
        view.model
            .as_ref()
            .unwrap()
            .name
            .eq_ignore_ascii_case("AVCHINOOK")
    );
    assert!(!view.model_plan.as_ref().unwrap().vertices.is_empty());
    let classification = serde_json::to_value(&view.plan).unwrap()["classification_sha256"]
        .as_str()
        .unwrap()
        .to_owned();
    let mut highest = 0.0_f32;
    while !player.finished() {
        player.single_step();
        plain.step(|_| {});
        assert_eq!(player.world.checksum(), plain.checksum());
        view.update_actor_poses(&player).unwrap();
        assert!(view.animated_vertices().is_none());
        let _ = scene::draw(&player, "chinook-flight.json");
        let core = player.world.core().unwrap();
        let o = core.object(1).unwrap();
        let instances = view.instances(&player);
        assert_eq!(instances.len(), 1);
        let foot = terrain::FOOT;
        assert_eq!(
            instances[0].position,
            [o.position[0], foot + o.position[2], o.position[1]]
        );
        highest = highest.max(o.position[2]);
    }
    assert!(highest > 100.0, "the Chinook climbs to its hover height");
    assert!(player.passed());
    player.restart();
    assert_eq!(player.world.tick(), 0);
    classification
}

/// Supply gathering: the Chinook is the shared static model; the supply center's
/// W3D materials are unsupported, so it is simulated, noted and not drawn.
fn present_supply(vfs: &VirtualFileSystem, path: &std::path::Path) -> String {
    let (mut player, view) = prepare(vfs, path, true).unwrap();
    let mut plain = rsage_scenario::load_with_vfs(vfs, path).unwrap().initial;
    assert!(player.rifle.is_none());
    // The supply center itself is not drawn; death-effect templates and debris may be.
    assert!(
        view.static_models
            .iter()
            .all(|m| m.unit != "AmericaSupplyCenter")
    );
    assert!(
        view.model
            .as_ref()
            .unwrap()
            .name
            .eq_ignore_ascii_case("AVCHINOOK")
    );
    assert!(
        player
            .world
            .core()
            .unwrap()
            .boundaries()
            .iter()
            .any(|b| b.object == 1 && b.note.starts_with("viewer: this template's W3D model"))
    );
    let classification = serde_json::to_value(&view.plan).unwrap()["classification_sha256"]
        .as_str()
        .unwrap()
        .to_owned();
    while !player.finished() {
        player.single_step();
        plain.step(|_| {});
        assert_eq!(player.world.checksum(), plain.checksum());
        let core = player.world.core().unwrap();
        let chinook = core.object(3).unwrap();
        let instances = view.instances(&player);
        assert_eq!(instances.len(), 1);
        let foot = terrain::FOOT;
        assert_eq!(
            instances[0].position,
            [
                chinook.position[0],
                foot + chinook.position[2],
                chinook.position[1]
            ]
        );
        let _ = scene::draw(&player, "supply-gather.json");
    }
    assert!(player.passed());
    player.restart();
    assert_eq!(player.world.tick(), 0);
    classification
}

/// Step `paths` through the real playback/presentation path, in parallel, and
/// return each scenario's classification-overlay hash.
fn present(
    vfs: &VirtualFileSystem,
    paths: Vec<PathBuf>,
) -> std::collections::BTreeMap<String, String> {
    let loaded = rsage_assets::w3d::load(vfs, "art/w3d/airngr_skn.w3d").unwrap();
    let model = serde_json::to_value(&loaded).unwrap();
    let idle = poses(vfs, &loaded, crate::IDLE_CLIP);
    let fire = poses(vfs, &loaded, "art/w3d/airngr_ata.w3d");
    let run = poses(vfs, &loaded, "art/w3d/airngr_rna.w3d");
    let dying = poses(vfs, &loaded, "art/w3d/airngr_dta.w3d");
    // Original contiguous texture runs; the plan feeds the GPU buffers unchanged.
    let mut expected = vec![];
    let mut offset = 0;
    for mesh in model["meshes"].as_array().unwrap() {
        let mat = &mesh["material"];
        let ids: Vec<u64> = mat["triangle_texture_ids"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_u64().unwrap())
            .collect();
        let channel = |key: &str, last: f64| {
            let mut v: Vec<f32> = mat[key]
                .as_array()
                .unwrap()
                .iter()
                .map(|c| (c.as_f64().unwrap() / 255.0) as f32)
                .collect();
            v.push(last as f32);
            v
        };
        let mut first = 0;
        while first < ids.len() {
            let end = (first..ids.len())
                .find(|&i| ids[i] != ids[first])
                .unwrap_or(ids.len());
            expected.push(json!({
                "indices": {"start": offset, "end": offset + (end - first) * 3},
                "texture": mesh["texture_indices"][ids[first] as usize],
                "diffuse": channel("diffuse", mat["opacity"].as_f64().unwrap()),
                "emissive": channel("emissive", 0.0),
                "additive": mat["shader"][3] == 1,
                "depth_write": mat["shader"][1] != 0,
            }));
            offset += (end - first) * 3;
            first = end;
        }
    }
    expected.sort_by_key(|b| b["additive"].as_bool());
    let vertices: usize = loaded.meshes.iter().map(|m| m.vertex_count).sum();
    let foot = terrain::FOOT;
    // Scenarios are independent: check them in parallel, longest first.
    let check = |path: PathBuf| -> (String, String) {
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        if matches!(
            name.as_str(),
            "dozer-build-power.json" | "dozer-build-lifecycle.json" | "dozer-sell.json"
        ) {
            return (name, present_construction(vfs, &path));
        }
        if name == "dozer-repair.json" {
            return (name, present_lockstep(vfs, &path));
        }
        if name == "dozer-move-map.json" {
            return (name, present_dozer(vfs, &path));
        }
        if name == "chinook-flight.json" {
            return (name, present_chinook(vfs, &path));
        }
        if name == "supply-gather.json" {
            return (name, present_supply(vfs, &path));
        }
        let header: Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
        if header.get("presented").is_some() {
            return (name, present_production(vfs, &path));
        }
        let (mut player, mut view) = prepare(vfs, &path, true).unwrap();
        let mut plain = rsage_scenario::load_with_vfs(vfs, &path).unwrap().initial;
        assert_eq!(
            serde_json::to_value(&view.model_plan.as_ref().unwrap().batches).unwrap(),
            Value::Array(expected.clone())
        );
        let map = serde_json::to_value(&view.map).unwrap();
        let (plan, texture) = (
            serde_json::to_value(&view.plan).unwrap(),
            &map["terrain_texture"],
        );
        let cells = (map["summary"]["width"].as_u64().unwrap() - 1)
            * (map["summary"]["height"].as_u64().unwrap() - 1);
        assert!(plan["vertex_count"] == cells * 4 && plan["triangle_count"] == cells * 2);
        for key in [
            "cell_uv_sha256",
            "blend_uv_sha256",
            "blend_alpha_sha256",
            "flipped_cells",
            "custom_edge_cells",
        ] {
            assert_eq!(plan[key], texture[key], "{key}");
        }
        assert!(plan["pathfind_grid"]["water_polygons"].as_u64().unwrap() > 0);
        let classification = plan["classification_sha256"].as_str().unwrap().to_owned();

        let mut tracks = std::collections::BTreeMap::<u32, (bool, bool, bool, f32, f32)>::new();
        let mut any_fire = false;
        view.update_actor_poses(&player).unwrap();
        let _ = scene::draw(&player, &name);
        while !player.finished() {
            player.single_step();
            plain.step(|_| {});
            let tick = player.world.tick();
            assert_eq!(
                player.world.checksum(),
                plain.checksum(),
                "{name} tick {tick}"
            );
            view.update_actor_poses(&player).unwrap();
            let _ = scene::draw(&player, &name);
            let _ = view.camera.uniform();
            let shown: Vec<usize> = player
                .world
                .actors()
                .iter()
                .enumerate()
                .filter(|(_, a)| presentation::presented(player.map_objects, a))
                .filter(|(_, a)| {
                    let core = player.world.core().unwrap();
                    let template = core.object(a.id).unwrap().template;
                    view.primary_unit.as_deref() == Some(player.templates[template].name.as_str())
                })
                .map(|(i, _)| i)
                .collect();
            assert_eq!(view.actor_poses.len(), shown.len());
            assert_eq!(view.instances(&player).len(), shown.len());
            if name == "ranger-armor-targets.json" {
                let core = player.world.core().unwrap();
                // Death-effect templates and debris models are also presented.
                let units: Vec<_> = core
                    .objects()
                    .map(|o| player.templates[o.template].name.clone())
                    .collect();
                let drawn = |m: &&terrain::StaticModel| units.contains(&m.unit);
                assert_eq!(view.static_models.iter().filter(drawn).count(), 2);
                for (model, instances) in view
                    .static_models
                    .iter()
                    .zip(view.static_instances(&player))
                    .filter(|(m, _)| drawn(m))
                {
                    assert_eq!(instances.len(), 1, "{}", model.unit);
                    let target = player
                        .world
                        .actors()
                        .iter()
                        .find(|a| {
                            core.object(a.id)
                                .is_some_and(|o| player.templates[o.template].name == model.unit)
                        })
                        .unwrap();
                    let object = core.object(target.id).unwrap();
                    assert_eq!(
                        instances[0].position,
                        [
                            object.position[0],
                            object.position[2] + foot,
                            object.position[1]
                        ]
                    );
                }
            }
            // Instances sit at authoritative positions and facing.
            let core = player.world.core().unwrap();
            for (instance, &i) in view.instances(&player).iter().zip(&shown) {
                let entry = core
                    .partition()
                    .unwrap()
                    .entry(player.world.actors()[i].id)
                    .unwrap();
                let p = core.object(entry.id).unwrap().position;
                assert_eq!(instance.yaw, -entry.angle);
                let want = [p[0], p[2] + foot, p[1]];
                assert!(
                    instance
                        .position
                        .iter()
                        .zip(want)
                        .all(|(a, b)| (a - b).abs() < 1e-4),
                    "{name} tick {tick}"
                );
            }
            // Per-unit clips: USING_WEAPON_A wins over MOVING (speed-matched run).
            let conditions = player.world.conditions().unwrap();
            let ai = player.world.ai_views().unwrap();
            let physics = player.world.physics_report();
            for (index, (&i, pose)) in shown.iter().zip(&view.actor_poses).enumerate() {
                let actor = &player.world.actors()[i];
                let is_dying = conditions[i].dying;
                let firing = !is_dying && conditions[i].using_primary;
                let moving =
                    !is_dying && !firing && ai.iter().any(|o| o.id == actor.id && o.moving);
                let v = physics
                    .as_ref()
                    .and_then(|r| r.objects.iter().find(|o| o.id == actor.id))
                    .map_or([0.0; 3], |o| o.state.velocity);
                let speed = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
                let track = tracks
                    .entry(actor.id)
                    .or_insert((false, false, false, 0.0, 1.0));
                if (is_dying, firing, moving) != (track.0, track.1, track.2) {
                    (track.3, track.4) = (0.0, 1.0);
                } else if is_dying {
                    track.3 = (track.3 + 1.0).min(dying.len().saturating_sub(1) as f32);
                } else if moving {
                    if speed > 0.0 {
                        let desired = 30.0 / speed * (1000.0 / 30.0);
                        if desired > 0.0 {
                            track.4 = 56.0 * 1000.0 / 30.0 / desired;
                        }
                    }
                    track.3 = advance(track.3, track.4, 56);
                } else {
                    track.3 = advance(track.3, 1.0, if firing { 6 } else { 168 });
                }
                (track.0, track.1, track.2) = (is_dying, firing, moving);
                let frames = if is_dying {
                    dying.len()
                } else if moving {
                    56
                } else if firing {
                    6
                } else {
                    168
                };
                let mut sampled = track.3.round_ties_even() as usize;
                if sampled >= frames {
                    sampled = 0;
                }
                let (clip, hashes) = if is_dying {
                    ("art/w3d/airngr_dta.w3d", &dying)
                } else if firing {
                    ("art/w3d/airngr_ata.w3d", &fire)
                } else if moving {
                    ("art/w3d/airngr_rna.w3d", &run)
                } else {
                    (crate::IDLE_CLIP, &idle)
                };
                assert!(
                    pose.id == actor.id && pose.firing == firing && pose.clip == clip,
                    "{name} tick {tick}"
                );
                assert!(
                    pose.requested_frame == track.3 && pose.sampled_frame as usize == sampled,
                    "{name} tick {tick}"
                );
                assert_eq!(pose.vertex_offset as usize, index * vertices);
                assert_eq!(pose.geometry_sha256, hashes[sampled]);
                any_fire |= firing;
            }
        }
        assert!(player.passed(), "{name}");
        assert!(player.checksums.as_ref().unwrap().len() == player.scenario.tick_limit as usize);
        // USING_WEAPON_A starts with the attack, so a unit can show its fire clip
        // without completing a shot; every shot still shows it.
        assert!(
            any_fire
                || !player
                    .world
                    .actors()
                    .iter()
                    .any(|a| presentation::presented(player.map_objects, a) && a.shots > 0),
            "{name}"
        );
        for (shown, actual) in presentation::actors(&player).iter().zip(
            plain
                .actors()
                .iter()
                .filter(|a| presentation::presented(player.map_objects, a)),
        ) {
            assert_eq!(
                (shown.id, shown.health, shown.shots, shown.ammo),
                (actual.id, actual.health, actual.shots, actual.ammo)
            );
        }
        (name, classification)
    };
    std::thread::scope(|scope| {
        let workers: Vec<_> = paths
            .into_iter()
            .map(|p| scope.spawn(move || check(p)))
            .collect();
        workers.into_iter().map(|w| w.join().unwrap()).collect()
    })
}

/// Default smoke check: one short scenario that moves and fires.
#[test]
fn a_moving_and_firing_scenario_presents_the_shared_world_tick_by_tick() {
    let Some(vfs) = vfs() else { return };
    present(vfs, vec![root().join("scenarios/ranger-move-attack.json")]);
}

/// Full sweep; run when changing viewer or presentation code:
/// `RSAGE_PROFILE=artifacts/stock.json cargo test --profile checked -p rsage-viewer -- --include-ignored`
#[test]
#[ignore = "viewer change sweep: every map scenario, including the 9000-tick sandbox"]
fn every_map_scenario_presents_the_shared_world_tick_by_tick() {
    let Some(vfs) = vfs() else { return };
    let classification = present(vfs, map_scenarios());
    // Structure footprints repaint the static classification.
    assert_ne!(
        classification["ranger-move-map.json"],
        classification["ranger-move-route.json"]
    );
}

#[test]
fn classification_overlay_paints_the_pathfinder_grid() {
    let Some(vfs) = vfs() else { return };
    // A scenario on Tournament Desert without structures: cells come straight from the grid.
    let (_, view) = prepare(
        vfs,
        &root().join("scenarios/ranger-locomotor-goals.json"),
        true,
    )
    .unwrap();
    let grid = rsage_scenario::pathfinding::load(vfs, &view.map.path, 0).unwrap();
    let report =
        serde_json::to_value(rsage_scenario::pathfinding::inspect(&grid, &[], true, &[]).unwrap())
            .unwrap();
    let plan = serde_json::to_value(&view.plan).unwrap();
    assert_eq!(plan["pathfind_grid"], report["grid"]);
    let (gw, gh) = (
        report["grid"]["width"].as_i64().unwrap(),
        report["grid"]["height"].as_i64().unwrap(),
    );
    let cells = report["cells_x_major"].as_array().unwrap();
    let t = &view.map.terrain;
    let mut codes = vec![];
    for y in 0..t.height as i64 - 1 {
        for x in 0..t.width as i64 - 1 {
            let (gx, gy) = (x - t.border as i64, y - t.border as i64);
            let code = if (0..gw).contains(&gx) && (0..gh).contains(&gy) {
                cells[(gx * gh + gy) as usize].as_f64().unwrap() as f32
            } else {
                -1.0
            };
            codes.extend([code; 4]);
        }
    }
    assert_eq!(
        plan["classification_sha256"],
        rsage_assets::map::tiles::alpha_sha256(codes.into_iter())
    );
}

/// Scripted clicks go through camera projection and picking into GameMessages; the
/// exported session replays headlessly to the same checksums and messages.
/// `keep` names the replayed world indices (index t = after tick t + 1) to return.
fn scripted(
    vfs: &VirtualFileSystem,
    script: &str,
    keep: &[usize],
) -> (
    Vec<rsage_sim::objects::MessageRecord>,
    rsage_scenario::World,
    Vec<rsage_scenario::World>,
) {
    let source = root().join("scenarios/ranger-sandbox.json");
    let (mut player, view) = prepare(vfs, &source, true).unwrap();
    player.checker = rsage_scenario::expect::Checker::new(&[]);
    let entries: Vec<input::Scripted> = serde_json::from_slice(
        &std::fs::read(root().join("scenarios/inputs").join(script)).unwrap(),
    )
    .unwrap();
    while !player.finished() {
        let tick = player.world.tick();
        for entry in entries.iter().filter(|e| e.tick == tick) {
            input::script(&view, &mut player, entry).unwrap();
        }
        player.single_step();
    }
    let session = root().join("target/viewer").join(script);
    input::export(&source, &player, &session).unwrap();
    let mut replay = rsage_scenario::load_with_vfs(vfs, &session)
        .unwrap()
        .initial;
    let mut frames = vec![];
    for (index, checksum) in player.checksums.as_ref().unwrap().iter().enumerate() {
        replay.step(|_| {});
        assert_eq!(replay.checksum(), *checksum);
        if keep.contains(&index) {
            frames.push(replay.clone());
        }
    }
    let messages = player.world.core().unwrap().messages().to_vec();
    assert_eq!(replay.core().unwrap().messages(), messages.as_slice());
    (messages, replay, frames)
}

#[test]
#[ignore = "viewer change sweep: 9000-tick sandbox click session"]
fn scripted_sandbox_clicks_select_move_attack_and_replay() {
    let Some(vfs) = vfs() else { return };
    let (messages, replay, _) = scripted(vfs, "ranger-sandbox.json", &[]);
    let own: Vec<Value> = messages
        .iter()
        .filter(|m| m.player == 1)
        .map(|m| json!([m.tick, serde_json::to_value(&m.message).unwrap()]))
        .collect();
    let typed: Vec<(u64, String)> = own
        .iter()
        .map(|m| {
            (
                m[0].as_u64().unwrap(),
                m[1]["type"].as_str().unwrap().to_owned(),
            )
        })
        .collect();
    let want = [
        (30, "create_selected_group"),
        (31, "do_move_to"),
        (60, "create_selected_group"),
        (61, "do_attack_object"),
        (300, "create_selected_group"),
        (320, "do_stop"),
        (330, "do_attack_object"),
    ];
    assert_eq!(typed, want.map(|(t, s)| (t, s.to_owned())));
    let picked: Vec<Value> = own
        .iter()
        .map(|m| {
            m[1].get("objects")
                .or(m[1].get("target"))
                .cloned()
                .unwrap_or(Value::Null)
        })
        .collect();
    assert_eq!(
        picked,
        [
            json!([1]),
            Value::Null,
            json!([2]),
            json!(3),
            json!([1]),
            Value::Null,
            json!(4)
        ]
    );
    let position = &own[1][1]["position"];
    assert!((position[0].as_f64().unwrap() - 1100.0).abs() < 0.001);
    assert!((position[1].as_f64().unwrap() - 760.0).abs() < 0.001);
    let notes: Vec<&str> = replay
        .core()
        .unwrap()
        .boundaries()
        .iter()
        .map(|b| b.note)
        .collect();
    assert_eq!(
        notes,
        ["death: FX playback not ported (phase choice draws retained)"; 3]
    );
    assert!(
        [1, 3, 4]
            .into_iter()
            .all(|id| replay.core().unwrap().object(id).is_none())
    );
    assert_eq!(replay.actors()[0].id, 2);
    let ends: Vec<(f32, u32)> = replay
        .actors()
        .iter()
        .map(|a| (a.health, a.shots))
        .collect();
    // The surviving Ranger was promoted by its kills (its health is scaled by 1.2).
    assert_eq!(ends, [(43.000004, 51)]);
}

#[test]
#[ignore = "viewer change sweep: 9000-tick sandbox click session"]
fn shift_click_group_selection_moves_two_rangers() {
    let Some(vfs) = vfs() else { return };
    let (messages, _, frames) = scripted(vfs, "ranger-sandbox-group.json", &[33, 440]);
    let own: Vec<Value> = messages
        .iter()
        .filter(|m| m.player == 1)
        .map(|m| serde_json::to_value(&m.message).unwrap())
        .collect();
    assert_eq!(
        own[0],
        json!({"type": "create_selected_group", "new_group": true, "objects": [1]})
    );
    assert_eq!(
        own[1],
        json!({"type": "create_selected_group", "new_group": false, "objects": [2]})
    );
    assert_eq!(own[2]["type"], "do_move_to");
    // A click unprojects through the camera: equal up to float rounding.
    let click = [0, 1].map(|i| own[2]["position"][i].as_f64().unwrap());
    assert!((click[0] - 1150.0).abs() < 0.01 && (click[1] - 860.0).abs() < 0.01);
    let at = |t: usize| &frames[usize::from(t == 440)];
    let state = |t: usize, id: u32| {
        at(t)
            .ai_views()
            .unwrap()
            .into_iter()
            .find(|v| v.id == id)
            .unwrap()
            .state
    };
    assert!(state(33, 1) == Some("AI_MOVE_TO") && state(33, 2) == Some("AI_MOVE_TO"));
    assert!(state(440, 1) == Some("AI_IDLE") && state(440, 2) == Some("AI_IDLE"));
    let ends: Vec<[f32; 3]> = [1, 2]
        .map(|id| at(440).core().unwrap().object(id).unwrap().position)
        .to_vec();
    assert_ne!(ends[0][..2], ends[1][..2]);
    assert!(
        ends.iter()
            .all(|e| (e[0] - 1150.0).abs() < 40.0 && (e[1] - 860.0).abs() < 40.0),
        "{ends:?}"
    );
}

#[test]
#[ignore = "viewer change sweep: 9000-tick sandbox click session"]
fn ctrl_click_attack_moves_a_ranger() {
    let Some(vfs) = vfs() else { return };
    let (messages, _, frames) = scripted(vfs, "ranger-sandbox-attack-move.json", &[33]);
    let own: Vec<Value> = messages
        .iter()
        .filter(|m| m.player == 1)
        .map(|m| serde_json::to_value(&m.message).unwrap())
        .collect();
    assert_eq!(own[1]["type"], "do_attack_move_to");
    let click = [0, 1].map(|i| own[1]["position"][i].as_f64().unwrap());
    assert!((click[0] - 1100.0).abs() < 0.01 && (click[1] - 760.0).abs() < 0.01);
    let view = frames[0]
        .ai_views()
        .unwrap()
        .into_iter()
        .find(|v| v.id == 1);
    assert_eq!(view.unwrap().state, Some("AI_ATTACK_MOVE_TO"));
}

#[test]
#[ignore = "viewer change sweep: 9000-tick sandbox click session"]
fn alt_click_guards_a_point_with_a_ranger() {
    let Some(vfs) = vfs() else { return };
    let (messages, _, frames) = scripted(vfs, "ranger-sandbox-guard.json", &[33]);
    let own: Vec<Value> = messages
        .iter()
        .filter(|m| m.player == 1)
        .map(|m| serde_json::to_value(&m.message).unwrap())
        .collect();
    assert_eq!(own[1]["type"], "do_guard_position");
    assert_eq!(own[1]["mode"], 0);
    let view = frames[0]
        .ai_views()
        .unwrap()
        .into_iter()
        .find(|v| v.id == 1);
    assert_eq!(view.unwrap().state, Some("AI_GUARD"));
}

#[test]
fn supply_gathering_presents_the_shared_economy_headlessly() {
    let Some(vfs) = vfs() else { return };
    present_supply(vfs, &root().join("scenarios/supply-gather.json"));
}

/// Production: units created by recorded commands are presented at their shared
/// positions (`unit` is the produced template, `ids` its object IDs in order). A unit
/// that is not the scenario's primary model draws as a static model.
fn present_production(vfs: &VirtualFileSystem, path: &std::path::Path) -> String {
    let (mut player, mut view) = prepare(vfs, path, true).unwrap();
    let prepared = rsage_scenario::load_with_vfs(vfs, path).unwrap();
    let produced = prepared.presented;
    let mut plain = prepared.initial;
    let classification = serde_json::to_value(&view.plan).unwrap()["classification_sha256"]
        .as_str()
        .unwrap()
        .to_owned();
    let mut drawn = std::collections::BTreeSet::new();
    while !player.finished() {
        player.single_step();
        plain.step(|_| {});
        assert_eq!(player.world.checksum(), plain.checksum());
        view.update_actor_poses(&player).unwrap();
        let _ = scene::draw(&player, "production");
        // Instance N is posed by track N: tracks cover exactly the animated template's actors.
        if let Some(rifle) = &player.rifle {
            let core = player.world.core().unwrap();
            let want: Vec<u32> = player
                .world
                .actors()
                .iter()
                .filter(|a| presentation::presented(player.map_objects, a))
                .filter(|a| core.object(a.id).unwrap().template == rifle.template)
                .map(|a| a.id)
                .collect();
            let ids: Vec<u32> = rifle.tracks.iter().map(|t| t.id).collect();
            assert_eq!(ids, want, "tick {}", player.world.tick());
        }
        let groups = view.static_instances(&player);
        for group in &produced {
            let unit = &group.unit;
            let ids = &group.ids;
            let instances = match view.static_models.iter().position(|m| m.unit == *unit) {
                Some(m) => groups[m].clone(),
                None => view.instances(&player),
            };
            let core = player.world.core().unwrap();
            for &id in ids {
                let Some(o) = core.object(id) else { continue };
                assert_eq!(&core.templates()[o.template].name, unit);
                drawn.insert(id);
                // A detonated missile's or a transport rider's drawable is hidden.
                if core.missile(id).is_some_and(|m| m.hidden) || core.contained_by(id).is_some() {
                    assert!(instances.iter().all(|i| i.position
                        != [o.position[0], terrain::FOOT + o.position[2], o.position[1]]));
                    continue;
                }
                let at = [o.position[0], terrain::FOOT + o.position[2], o.position[1]];
                assert!(
                    instances.iter().any(|i| i.position == at),
                    "{unit} #{id} is not drawn at {at:?} on tick {}",
                    player.world.tick()
                );
            }
        }
    }
    assert!(player.passed());
    assert_eq!(
        drawn.len(),
        produced.iter().map(|g| g.ids.len()).sum::<usize>()
    );
    player.restart();
    view.update_actor_poses(&player).unwrap();
    classification
}

#[test]
fn produced_chinook_presents_as_a_static_model_at_its_shared_position_headlessly() {
    let Some(vfs) = vfs() else { return };
    present_production(vfs, &root().join("scenarios/supply-production.json"));
}

#[test]
fn the_scripted_skirmish_presents_both_players_units_headlessly() {
    let Some(vfs) = vfs() else { return };
    present_production(vfs, &root().join("scenarios/scripted-rush.json"));
}

#[test]
fn the_built_base_presents_its_produced_units_headlessly() {
    let Some(vfs) = vfs() else { return };
    present_production(vfs, &root().join("scenarios/base-expansion.json"));
}

#[test]
fn produced_rangers_humvee_and_crusader_present_at_their_shared_positions_headlessly() {
    let Some(vfs) = vfs() else { return };
    let (barracks, factory, tank) = (
        root().join("scenarios/barracks-production.json"),
        root().join("scenarios/war-factory-production.json"),
        root().join("scenarios/crusader-production.json"),
    );
    present_production(vfs, &barracks);
    present_production(vfs, &factory);
    present_production(vfs, &tank);
    present_production(vfs, &root().join("scenarios/crusader-shell-attack.json"));
    present_production(
        vfs,
        &root().join("scenarios/crusader-structure-attack.json"),
    );
    present_production(vfs, &root().join("scenarios/crusader-duel.json"));
    present_production(vfs, &root().join("scenarios/crusader-veterancy.json"));
}

#[test]
fn chinook_static_model_presents_the_shared_flight_headlessly() {
    let Some(vfs) = vfs() else { return };
    present_chinook(vfs, &root().join("scenarios/chinook-flight.json"));
}

#[test]
fn dozer_static_model_presents_the_shared_move_and_stop_commands_headlessly() {
    let Some(vfs) = vfs() else {
        return;
    };
    present_dozer(vfs, &root().join("scenarios/dozer-move-map.json"));
}

fn present_construction(vfs: &VirtualFileSystem, path: &std::path::Path) -> String {
    let (mut player, mut view) = prepare(vfs, path, true).unwrap();
    let mut plain = rsage_scenario::load_with_vfs(vfs, path).unwrap().initial;
    let initial_classification = view.plan.classification_sha256.clone();
    // Death-effect templates and debris models follow the structure's model.
    assert!(!view.static_models.is_empty());
    assert!(
        view.static_models
            .iter()
            .all(|m| !m.plan.vertices.is_empty())
    );
    let mut saw_build = false;
    let mut saw_complete = false;
    while !player.finished() {
        player.single_step();
        plain.step(|_| {});
        assert_eq!(player.world.checksum(), plain.checksum());
        view.update_actor_poses(&player).unwrap();
        let foot = terrain::FOOT;
        let float = float_above_mesh(&view, &player, foot, &[1]);
        assert!(
            player.world.tick() < 3 || float.abs() < 3.0,
            "dozer drawn {float} above the terrain mesh at tick {}",
            player.world.tick()
        );
        let _ = scene::draw(&player, "dozer-build-power.json");
        assert_eq!(view.instances(&player).len(), 1);
        let groups = view.static_instances(&player);
        let core = player.world.core().unwrap();
        let sites = &core.construction_report().unwrap().sites;
        let plant = view
            .static_models
            .iter()
            .position(|m| m.unit == "AmericaPowerPlant")
            .unwrap();
        assert_eq!(
            groups[plant].len(),
            sites.values().filter(|s| !s.under_construction).count()
        );
        if let Some(site) = sites.get(&2) {
            if site.under_construction {
                saw_build = true;
            } else {
                saw_complete = true;
                let o = core.object(2).unwrap();
                let foot = terrain::FOOT;
                assert_eq!(
                    groups[plant][0].position,
                    [o.position[0], foot + o.position[2], o.position[1]]
                );
            }
        }
    }
    assert!(saw_build && saw_complete && player.passed());
    player.restart();
    view.update_actor_poses(&player).unwrap();
    assert!(view.static_instances(&player).iter().all(Vec::is_empty));
    assert_eq!(view.plan.classification_sha256, initial_classification);
    view.plan.classification_sha256.clone().unwrap()
}
#[test]
fn construction_presents_completed_stock_structure_and_shared_economy_headlessly() {
    let Some(vfs) = vfs() else {
        return;
    };
    present_construction(vfs, &root().join("scenarios/dozer-build-power.json"));
    present_construction(vfs, &root().join("scenarios/dozer-build-lifecycle.json"));
}

/// Shells are real objects: while in flight each is drawn as the static shell model
/// at its shared position.
#[test]
fn crusader_shells_present_at_their_shared_positions_in_flight_headlessly() {
    let Some(vfs) = vfs() else { return };
    let path = root().join("scenarios/crusader-shell-attack.json");
    let (mut player, mut view) = prepare(vfs, &path, true).unwrap();
    let shell = view
        .static_models
        .iter()
        .position(|m| m.unit == "GenericTankShell")
        .expect("the shell model is presented");
    let mut seen = std::collections::BTreeSet::new();
    while !player.finished() && player.world.tick() < 700 {
        player.single_step();
        view.update_actor_poses(&player).unwrap();
        let instances = view.static_instances(&player)[shell].clone();
        let core = player.world.core().unwrap();
        for &id in core.projectile_system().unwrap().flights().keys() {
            let o = core.object(id).unwrap();
            let at = [o.position[0], terrain::FOOT + o.position[2], o.position[1]];
            assert!(
                instances.iter().any(|i| i.position == at),
                "shell #{id} is not drawn at {at:?} on tick {}",
                player.world.tick()
            );
            seen.insert(id);
        }
    }
    // Shots at ticks ~510 and ~570 are in flight within the window.
    assert!(seen.len() >= 2, "{seen:?}");
}

/// Wrecks blow apart into a hulk and debris pieces: each is drawn at its shared
/// position (yaw only; the tumble is not presented).
#[test]
fn crusader_wreck_hulks_and_debris_present_at_their_shared_positions_headlessly() {
    let Some(vfs) = vfs() else { return };
    let path = root().join("scenarios/crusader-duel.json");
    let (mut player, mut view) = prepare(vfs, &path, true).unwrap();
    let key = |unit: &str| view.static_models.iter().position(|m| m.unit == unit);
    assert!(
        key("DeadCrusaderHulk").is_some(),
        "the hulk model is presented"
    );
    assert!(
        view.static_models
            .iter()
            .any(|m| m.unit.starts_with("GenericDebris:")),
        "debris models are presented"
    );
    let mut drawn = 0;
    while !player.finished() && player.world.tick() < 1100 {
        player.single_step();
        view.update_actor_poses(&player).unwrap();
        let groups = view.static_instances(&player);
        let core = player.world.core().unwrap();
        for o in core.objects().filter(|o| o.actor.id > 20) {
            let name = &player.templates[o.template].name;
            let unit = match o.debris_model() {
                Some(m) => format!("{name}:{m}"),
                None => name.clone(),
            };
            let Some(i) = view.static_models.iter().position(|m| m.unit == unit) else {
                continue;
            };
            let at = [o.position[0], terrain::FOOT + o.position[2], o.position[1]];
            assert!(
                groups[i].iter().any(|g| g.position == at),
                "#{} {unit} is not drawn at {at:?}",
                o.actor.id
            );
            drawn += 1;
        }
    }
    assert!(drawn > 20, "{drawn}");
}
