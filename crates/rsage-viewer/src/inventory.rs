//! The 7c presentation-gap inventory: what stock content reaches that the viewer has
//! no port for. Each entry is a Draw or ClientUpdate module (counted by the object
//! templates using it), an FXList nugget (by FX lists), a particle system feature (by
//! particle systems), a top-level W3D chunk kind (by model files) or a WND gadget type
//! (by layout files), most reached first. The ported sets are the dispatch code's own
//! names: `templates::MODEL_DRAWS` and each port's `DRAW`/`UPDATE` constants, the
//! FXList nugget tokens, `Template::unported`, `w3d::READ_CHUNKS` and
//! `scene::gadget_draw`.
use crate::{draw_state, draw_state::debris, particles, prop, scene, sway, tree};
use particles::{ropes, special, traces};
use rsage_assets::data::{Catalog, Things, Value};
use std::collections::{BTreeMap, BTreeSet};

/// The Draw modules some port draws.
fn draw_ported(name: &str) -> bool {
    rsage_scenario::templates::MODEL_DRAWS.contains(&name)
        || [
            prop::DRAW,
            tree::DRAW,
            special::LASER_DRAW,
            particles::STREAM_DRAW,
            traces::DRAW,
            ropes::DRAW,
            debris::DRAW,
            draw_state::DEFAULT_DRAW,
        ]
        .contains(&name)
}

/// Each unported entry's referrers, keyed by (unit, kind, name).
type Gaps = BTreeMap<(&'static str, &'static str, String), BTreeSet<String>>;

/// Local integration: lists every unported presentation entry stock content reaches,
/// ranked by how much content reaches it.
#[test]
fn presentation_gaps() {
    let Some(profile) = rsage_assets::profile::local() else {
        return;
    };
    let mut session = rsage_scenario::Session::default();
    let vfs = session.mount(&profile).unwrap();
    let catalog = Catalog::load(vfs).unwrap();
    let things = Things::build(&catalog).unwrap();
    let mut gaps = Gaps::new();
    let mut add = |unit, kind, name: String, by: &str| {
        gaps.entry((unit, kind, name))
            .or_default()
            .insert(by.to_owned());
    };
    for t in &things.templates {
        for m in t.draws.iter().filter(|m| !draw_ported(&m.module.name)) {
            add("templates", "Draw", m.module.name.clone(), &t.name);
        }
        for m in &t.client_updates {
            if ![
                sway::UPDATE,
                crate::beacon::UPDATE,
                special::LASER_UPDATE,
                rsage_scenario::templates::ANIMATED_BONE_UPDATE,
            ]
            .contains(&m.module.name.as_str())
            {
                add("templates", "ClientUpdate", m.module.name.clone(), &t.name);
            }
        }
    }
    let nuggets = [
        particles::SOUND,
        traces::TRACER,
        particles::LIGHT_PULSE,
        traces::VIEW_SHAKE,
        particles::TERRAIN_SCORCH,
        particles::PARTICLE_SYSTEM,
        particles::BONE_FX,
    ];
    for block in catalog.of_kind("FXList") {
        for e in &block.fields {
            if matches!(e.value, Value::Block { .. }) && !nuggets.contains(&e.token.as_str()) {
                add("FX lists", "FXList nugget", e.token.clone(), block.name());
            }
        }
    }
    for block in catalog.of_kind("ParticleSystem") {
        let t = particles::Template::parse(block.name(), &block.fields);
        if let Some(feature) = t.unported() {
            add("particle systems", "Particle", feature.into(), block.name());
        }
    }
    for file in vfs.list("art/w3d/").unwrap() {
        if !file.path.ends_with(".w3d") {
            continue;
        }
        let Ok(ids) = rsage_assets::w3d::top_level_chunks(&vfs.read(&file.path).unwrap()) else {
            continue;
        };
        for id in ids
            .into_iter()
            .filter(|id| !rsage_assets::w3d::READ_CHUNKS.contains(id))
        {
            let name = rsage_assets::w3d::chunk_name(id);
            add("models", "W3D chunk", name, &file.path);
        }
    }
    for file in vfs.list("window/").unwrap() {
        if !file.path.ends_with(".wnd") {
            continue;
        }
        let text = String::from_utf8_lossy(&vfs.read(&file.path).unwrap()).into_owned();
        for w in rsage_assets::wnd::parse(&text).unwrap() {
            if scene::gadget_draw(&w).is_none() {
                let image = if w.has("IMAGE") { " IMAGE" } else { "" };
                add(
                    "layouts",
                    "WND gadget",
                    format!("{}{image}", w.kind),
                    &file.path,
                );
            }
        }
    }
    let mut ranked: Vec<_> = gaps
        .iter()
        .map(|((u, k, n), by)| (by.len(), *u, *k, n))
        .collect();
    ranked.sort_by(|a, b| b.0.cmp(&a.0).then((a.2, a.3).cmp(&(b.2, b.3))));
    let mut actual = String::new();
    for (count, unit, kind, name) in ranked {
        actual += &format!("{count:>5} {unit:<16} {kind:<13} {name}\n");
    }
    assert_eq!(actual, &GAPS[1..], "\n{actual}");
}

const GAPS: &str = r"
    3 models           W3D chunk     EMITTER
    1 particle systems Particle      Type DRAWABLE
    1 layouts          WND gadget    VERTSLIDER IMAGE
";
