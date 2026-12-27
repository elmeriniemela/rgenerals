//! Installed-content test support. Tests skip without the local game data
//! (`assets/ZeroHour` and `assets/Generals`, found by `install::local`). Proprietary
//! bytes stay in memory.
use rgenerals_assets::{install, vfs::VirtualFileSystem};
use std::sync::OnceLock;

/// The local game data, mounted once per test binary; `None` skips the test.
pub fn vfs() -> Option<&'static VirtualFileSystem> {
    static VFS: OnceLock<Option<VirtualFileSystem>> = OnceLock::new();
    let vfs = VFS
        .get_or_init(|| {
            let path = install::local()?;
            Some(VirtualFileSystem::mount(&path).unwrap())
        })
        .as_ref();
    if vfs.is_none() {
        eprintln!("skipped: installed-content test");
    }
    vfs
}

/// The local game data with ShockWave (`assets/Mods/ShockWave`) mounted as `-mod`,
/// once per test binary; `None` (skip) without the game data or the mod.
#[allow(dead_code)]
pub fn shockwave_vfs() -> Option<&'static VirtualFileSystem> {
    static VFS: OnceLock<Option<VirtualFileSystem>> = OnceLock::new();
    let vfs = VFS
        .get_or_init(|| {
            let path = install::local()?;
            let shockwave = path.zero_hour.parent()?.join("Mods/ShockWave");
            let path = path.with_mod(&shockwave).ok()?;
            Some(VirtualFileSystem::mount(&path).unwrap())
        })
        .as_ref();
    if vfs.is_none() {
        eprintln!("skipped: ShockWave test");
    }
    vfs
}

/// Plays a stock-data world on Tournament Desert up to its last expectation and fails
/// with every expectation that does not hold. `objects` are `[id, player, unit,
/// position]`, `[player, unit, position]` (the next free ID) or full setups, `messages` are `[tick, player, message]` and `money`
/// lists `[player, money]` with the shroud disabled; `initial_health` lists
/// `[object, percent]` for synthetic initial damage; `allowed_boundaries` optionally
/// rejects any reached boundary other than its listed names; `scripts` (script lists) replace
/// the world's scripts; other keys pass through.
pub fn play(setup: serde_json::Value) {
    play_observing(setup, |_, _, _| {});
}

/// Observe completed logic frames without giving the observer access to the world.
#[allow(dead_code)]
pub fn play_observing(
    mut setup: serde_json::Value,
    mut observe: impl FnMut(u32, &[rgenerals_sim::objects::Notice], &[rgenerals_sim::objects::Effect]),
) {
    use serde_json::{Value, json};
    let Some(vfs) = vfs() else { return };
    let s = setup.as_object_mut().unwrap();
    let mut objects = vec![];
    for o in s.remove("objects").unwrap_or(json!([])).as_array().unwrap() {
        let mut full = json!({"aim_inputs": {"relative_angle": 0.0, "aim_delta": 0.0,
            "preventing_aim": false}, "module_tags": null});
        let given = match o {
            Value::Array(a) if a.len() == 3 => {
                json!({"player": a[0], "unit": a[1], "position": a[2]})
            }
            Value::Array(a) => json!({"id": a[0], "player": a[1], "unit": a[2], "position": a[3]}),
            _ => o.clone(),
        };
        full.as_object_mut()
            .unwrap()
            .extend(given.as_object().unwrap().clone());
        objects.push(full);
    }
    let messages: Vec<Value> = s
        .remove("messages")
        .unwrap_or(json!([]))
        .as_array()
        .unwrap()
        .iter()
        .map(|m| json!({"tick": m[0], "player": m[1], "message": m[2]}))
        .collect();
    if let Some(money) = s.remove("money") {
        let players: Vec<Value> = money
            .as_array()
            .unwrap()
            .iter()
            .map(|p| json!({"player": p[0], "money": p[1]}))
            .collect();
        s.insert(
            "construction".into(),
            json!({"players": players, "shroud_disabled": true}),
        );
    }
    let ticks = s["expect"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["tick"].as_u64().unwrap())
        .max()
        .unwrap();
    let initial_health = s.remove("initial_health").unwrap_or(json!([]));
    let allowed_boundaries = s.remove("allowed_boundaries");
    let mut scenario = json!({
        "schema_version": 2, "rules": "zero_hour_1_04_source_subset_v1",
        "seed": 1, "tick_limit": ticks,
        "terrain": {"map": "maps/tournament desert/tournament desert.map", "active_boundary": 0},
        "objects": objects, "messages": messages,
    });
    let scripts = s.remove("scripts");
    scenario.as_object_mut().unwrap().extend(s.clone());
    let prepared = rgenerals_scenario::load_value(vfs, scenario).unwrap();
    let mut world = prepared.initial;
    for entry in initial_health.as_array().unwrap() {
        world
            .core_mut()
            .set_initial_health(
                entry[0].as_u64().unwrap() as u32,
                entry[1].as_i64().unwrap() as i32,
            )
            .unwrap();
    }
    if let Some(lists) = scripts {
        world
            .core_mut()
            .enable_scripts(serde_json::from_value(lists).unwrap())
            .unwrap();
    }
    let mut checker = rgenerals_scenario::expect::Checker::new(&prepared.expect);
    for _ in 0..ticks {
        world.step(|_| {});
        checker.observe(&world);
        let core = world.core();
        observe(core.tick(), core.notices(), core.effects());
    }
    let failures: Vec<String> = checker
        .outcomes
        .iter()
        .filter(|o| o.passed != Some(true))
        .map(|o| {
            let e = &o.expectation;
            format!(
                "tick {} object {}: {} [{}]",
                e.tick, e.object, e.see, o.observed
            )
        })
        .collect();
    assert!(failures.is_empty(), "\n{}", failures.join("\n"));
    if let Some(allowed) = allowed_boundaries {
        let allowed: Vec<_> = allowed
            .as_array()
            .unwrap()
            .iter()
            .map(|n| n.as_str().unwrap())
            .collect();
        let unexpected: std::collections::BTreeSet<_> = world
            .core()
            .boundaries()
            .iter()
            .map(|b| b.note.as_ref())
            .filter(|n| !allowed.contains(n))
            .collect();
        assert!(
            unexpected.is_empty(),
            "unexpected reached boundaries: {unexpected:?}; script calls: {:?}",
            world.core().script_engine().map(|e| &e.unported)
        );
    }
}

/// Stock-data audio evidence: each module or UnitSpecificSounds call's frame, owner,
/// field and loop state.
#[allow(dead_code)]
pub fn play_sounds(setup: serde_json::Value) -> Vec<(u32, u32, String, Option<bool>)> {
    use rgenerals_sim::objects::{Notice, SoundSource};
    let mut sounds = vec![];
    let mut active = std::collections::HashSet::new();
    play_observing(setup, |tick, notices, _| {
        for n in notices {
            let (object, source, on) = match n {
                Notice::Sound { object, source, .. } => (*object, source, None),
                Notice::Loop {
                    object, source, on, ..
                } => (*object, source, Some(*on)),
                _ => continue,
            };
            let field = match source {
                SoundSource::Module { field, .. } | SoundSource::PerUnit(field) => *field,
                SoundSource::Named(name) => name.as_str(),
                _ => continue,
            };
            {
                let key = (object, field.to_owned());
                let audible = match on {
                    Some(true) => {
                        active.insert(key);
                        true
                    }
                    Some(false) => active.remove(&key),
                    None => true,
                };
                if audible {
                    sounds.push((tick, object, field.to_owned(), on));
                }
            }
        }
    });
    sounds
}

/// Stock-data FX evidence: each FX list's frame, object, name and override radius.
#[allow(dead_code)]
pub fn play_fx(setup: serde_json::Value) -> Vec<(u32, Option<u32>, String, f32)> {
    let mut fx = vec![];
    play_observing(setup, |tick, _, effects| {
        fx.extend(
            effects
                .iter()
                .map(|e| (tick, e.object, e.fx.clone(), e.radius)),
        );
    });
    fx
}
