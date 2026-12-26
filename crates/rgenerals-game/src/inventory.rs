//! The 7c presentation-gap inventory: what stock content reaches that the game client has
//! no port for. Each entry is a Draw or ClientUpdate module (counted by the object
//! templates using it), an FXList nugget (by FX lists), a particle system feature (by
//! particle systems), a top-level W3D chunk kind (by model files) or a WND gadget type
//! (by layout files), most reached first. The ported sets are the dispatch code's own
//! names: `templates::MODEL_DRAWS` and each port's `DRAW`/`UPDATE` constants, the
//! FXList nugget tokens, `Template::unported`, `w3d::READ_CHUNKS` and
//! `scene::gadget_draw`. Content nothing reaches is left out: particle systems no
//! definition names, and the online (WOL) layouts of the deferred online services.
use crate::{draw_state, draw_state::debris, particles, prop, scene, sway, tree};
use particles::{ropes, special, traces};
use rgenerals_assets::data::{Catalog, Entry, Things, Value};
use std::collections::{BTreeMap, BTreeSet};

/// The Draw modules some port draws.
fn draw_ported(name: &str) -> bool {
    rgenerals_scenario::templates::MODEL_DRAWS.contains(&name)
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

/// Every name a definition field mentions, lowercase: FX lists, modules, weapons and
/// other systems (SlaveSystem, PerParticleAttachedSystem) start particle systems by name.
fn named(fields: &[Entry], out: &mut BTreeSet<String>) {
    for e in fields {
        match &e.value {
            Value::Block { fields, .. } => named(fields, out),
            Value::Module(m) => named(&m.fields, out),
            Value::Keyed(s, _) | Value::Slot(_, s) => {
                out.insert(s.to_ascii_lowercase());
            }
            v => out.extend(particles::tokens(v).iter().map(|t| t.to_ascii_lowercase())),
        }
    }
}

/// Each unported entry's referrers, keyed by (unit, kind, name).
type Gaps = BTreeMap<(&'static str, &'static str, String), BTreeSet<String>>;

/// Local integration: lists every unported presentation entry stock content reaches,
/// ranked by how much content reaches it.
#[test]
fn presentation_gaps() {
    let Some(install) = rgenerals_assets::install::local() else {
        return;
    };
    let mut session = rgenerals_scenario::Session::default();
    let vfs = session.mount(&install).unwrap();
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
                rgenerals_scenario::templates::ANIMATED_BONE_UPDATE,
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
    let mut names = BTreeSet::new();
    for block in &catalog.blocks {
        named(&block.fields, &mut names);
    }
    for block in catalog.of_kind("ParticleSystem") {
        if !names.contains(&block.name().to_ascii_lowercase()) {
            continue;
        }
        let t = particles::Template::parse(block.name(), &block.fields);
        if let Some(feature) = t.unported() {
            add("particle systems", "Particle", feature.into(), block.name());
        }
    }
    for file in vfs.list("art/w3d/").unwrap() {
        if !file.path.ends_with(".w3d") {
            continue;
        }
        let Ok(ids) = rgenerals_assets::w3d::top_level_chunks(&vfs.read(&file.path).unwrap())
        else {
            continue;
        };
        for id in ids
            .into_iter()
            .filter(|id| !rgenerals_assets::w3d::READ_CHUNKS.contains(id))
        {
            let name = rgenerals_assets::w3d::chunk_name(id);
            add("models", "W3D chunk", name, &file.path);
        }
    }
    for file in vfs.list("window/").unwrap() {
        if !file.path.ends_with(".wnd") || file.path.rsplit('/').next().unwrap().starts_with("wol")
        {
            continue;
        }
        let text = String::from_utf8_lossy(&vfs.read(&file.path).unwrap()).into_owned();
        for w in rgenerals_assets::wnd::parse(&text).unwrap() {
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
    assert_eq!(actual, "", "\n{actual}");
}
