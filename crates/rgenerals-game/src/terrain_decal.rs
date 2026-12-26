//! Terrain decals under units (presentation only): `Drawable::setTerrainDecal`,
//! `setTerrainDecalSize` and `setTerrainDecalFadeTarget` from their logic call sites
//! (HordeUpdate, ArmorUpgrade, CreateCrateDie, Object::onDie, SlowDeathBehavior), and
//! `updateDrawable`'s opacity fade. W3DModelDraw makes each a SHADOW_ALPHA_DECAL of
//! `TerrainDecalTextureName`, sized by the template's ShadowSize unless overridden.
use rgenerals_sim::objects::{DecalMark, World};
use std::collections::HashMap;

/// `TerrainDecalType` (the drawn ones).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Horde,
    HordeNationalism,
    HordeVehicle,
    HordeNationalismVehicle,
    Crate,
    HordeFanaticism,
    ChemSuit,
}
impl Kind {
    /// `TerrainDecalTextureName`, lowercase with `.tga` (addDecal appends it).
    pub fn texture(self) -> &'static str {
        match self {
            Kind::Horde => "exhorde.tga",
            Kind::HordeNationalism => "exhorde_up.tga",
            Kind::HordeVehicle => "exhordeb.tga",
            Kind::HordeNationalismVehicle => "exhordeb_up.tga",
            Kind::Crate => "exjunkcrate.tga",
            Kind::HordeFanaticism => "exhordec_up.tga",
            Kind::ChemSuit => "exchemsuit.tga",
        }
    }
    pub const ALL: [Kind; 7] = [
        Kind::Horde,
        Kind::HordeNationalism,
        Kind::HordeVehicle,
        Kind::HordeNationalismVehicle,
        Kind::Crate,
        Kind::HordeFanaticism,
        Kind::ChemSuit,
    ];
}

/// One drawable's decal state.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct State {
    /// `m_terrainDecalType` (None: TERRAIN_DECAL_NONE).
    pub kind: Option<Kind>,
    /// The decal's own opacity (a new decal starts opaque until a fade sets it).
    pub shown: f32,
    /// `m_decalOpacity`, `m_decalOpacityFadeTarget` and `m_decalOpacityFadeRate`.
    opacity: f32,
    target: f32,
    rate: f32,
    /// `setTerrainDecalSize` since the decal was made.
    pub size: Option<[f32; 2]>,
    mark: Option<DecalMark>,
    was_in_horde: bool,
    dead: bool,
}
impl State {
    fn set(&mut self, kind: Option<Kind>) {
        if self.kind != kind {
            self.kind = kind;
            // W3DModelDraw::setTerrainDecal makes a new decal: template size, opaque.
            self.shown = 1.0;
            self.size = None;
        }
    }
    fn fade(&mut self, target: f32, rate: f32) {
        if self.target != target {
            self.target = target;
            self.rate = rate;
        }
    }
}

#[derive(Debug, Default)]
pub struct TerrainDecals(pub HashMap<u32, State>);

impl TerrainDecals {
    /// One logic frame: each object's call sites, then `updateDrawable`'s fade.
    pub fn step(&mut self, core: &World) {
        self.0.retain(|id, _| core.object(*id).is_some());
        let icons = core
            .script_engine()
            .and_then(|e| e.presentation.draw_icon_ui)
            != Some(false);
        for o in core.objects() {
            let id = o.actor.id;
            let mark = core.decal_mark(id);
            let horde = core.in_horde(id);
            if mark.is_none() && horde.is_none() && !self.0.contains_key(&id) {
                continue;
            }
            let s = self.0.entry(id).or_default();
            let t = &core.templates()[o.template];
            if mark != s.mark {
                s.mark = mark;
                match mark {
                    Some(DecalMark::ChemSuit) => s.set(Some(Kind::ChemSuit)),
                    Some(DecalMark::None) => s.set(None),
                    Some(DecalMark::Crate) => {
                        s.set(Some(Kind::Crate));
                        let major = core.geometry_radii(o.template).map_or(0.0, |r| r.0);
                        s.size = Some([2.5 * major; 2]);
                        s.fade(1.0, 0.03);
                    }
                    None => {}
                }
            }
            let dead = o.actor.health <= 0.0;
            // HordeUpdate::update's decal block, while alive.
            // A crewless vehicle is disabled: its HordeUpdate does not run.
            if let Some(in_horde) = horde
                && !dead
                && s.mark != Some(DecalMark::None)
            {
                if !icons {
                    s.set(None);
                } else if in_horde && !t.is_kind_of("PORTABLE_STRUCTURE") {
                    let bonus = core.weapon_bonus_conditions(id).unwrap_or(0);
                    let has = |bit: u32| bonus & (1 << bit) != 0;
                    let nationalism = has(rgenerals_sim::objects::bonus::NATIONALISM);
                    let fanaticism = has(rgenerals_sim::objects::bonus::FANATICISM);
                    let infantry = t.is_kind_of("INFANTRY");
                    let kind = match (nationalism, fanaticism, infantry) {
                        (true, true, _) => Kind::HordeFanaticism,
                        (true, false, true) => Kind::HordeNationalism,
                        (true, false, false) => Kind::HordeNationalismVehicle,
                        (false, _, true) => Kind::Horde,
                        (false, _, false) => Kind::HordeVehicle,
                    };
                    s.set(Some(kind));
                    if !infantry {
                        let major = core.geometry_radii(o.template).map_or(0.0, |r| r.0);
                        s.size = Some([3.5 * major; 2]);
                    }
                }
                if !s.was_in_horde && in_horde {
                    s.fade(1.0, 0.03);
                } else if s.was_in_horde && !in_horde {
                    s.fade(0.0, -0.03);
                }
                s.was_in_horde = in_horde;
            }
            // beginSlowDeath (sinking infantry) runs before Object::onDie's fade.
            if dead && !s.dead {
                s.dead = true;
                if core.sinking_infantry_death(id) {
                    s.fade(0.0, -0.2);
                }
                s.fade(0.0, -0.03);
            }
            // Drawable::updateDrawable.
            if s.kind.is_some() {
                if s.rate != 0.0 {
                    s.shown = s.opacity;
                    s.opacity += s.rate;
                }
                if s.rate < 0.0 && s.opacity <= 0.0 {
                    (s.rate, s.opacity) = (0.0, 0.0);
                    s.set(None);
                } else if s.rate > 0.0 && s.opacity >= 1.0 {
                    (s.opacity, s.rate, s.shown) = (1.0, 0.0, 1.0);
                }
            }
        }
    }
    pub fn reset(&mut self) {
        self.0.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Source-derived `setTerrainDecalFadeTarget`: a repeated target keeps the running
    /// rate, and a new decal starts opaque at its template size.
    #[test]
    fn fade_target_changes_only_on_a_new_target() {
        let mut s = State {
            size: Some([1.0; 2]),
            ..Default::default()
        };
        s.fade(0.0, -0.2);
        assert_eq!(s.rate, 0.0);
        s.fade(1.0, 0.03);
        s.fade(1.0, 0.5);
        assert_eq!(s.rate, 0.03);
        s.set(Some(Kind::Horde));
        assert_eq!((s.shown, s.size), (1.0, None));
    }

    /// Local integration: a horde of Red Guards takes HordeUpdate's EXHorde decal,
    /// fading in by 0.03 a frame from its first horde frame; the lone Red Guard has
    /// none. Every TerrainDecalTextureName loads from the stock data.
    #[test]
    fn stock_red_guard_horde_fades_in_its_decal() {
        let Some(install) = rgenerals_assets::install::local() else {
            return;
        };
        let mut session = rgenerals_scenario::Session::default();
        let vfs = session.mount(&install).unwrap();
        for kind in Kind::ALL {
            assert!(
                rgenerals_assets::texture::load(vfs, kind.texture()).is_ok(),
                "{kind:?}"
            );
        }
        let object = |id, at: [f32; 2]| {
            serde_json::json!({
                "id": id, "player": 1, "unit": "ChinaInfantryRedguard",
                "position": [at[0], at[1], 40.0], "module_tags": null,
                "aim_inputs": {"relative_angle": 0.0, "aim_delta": 0.0, "preventing_aim": false}
            })
        };
        let prepared = rgenerals_scenario::load_value(vfs, serde_json::json!({
            "schema_version": 2, "rules": rgenerals_sim::RULES, "seed": 1, "tick_limit": 100,
            "terrain": {"map": "maps/tournament desert/tournament desert.map", "active_boundary": 0},
            "objects": [object(1, [1000.0, 1000.0]), object(2, [1012.0, 1000.0]),
                object(3, [1000.0, 1012.0]), object(4, [1012.0, 1012.0]),
                object(5, [1006.0, 1006.0]), object(7, [1400.0, 1000.0])],
            "messages": [],
            "construction": {"players": [{"player": 1, "money": 0}], "shroud_disabled": true}
        }))
        .unwrap();
        let mut player = crate::playback::Playback::new(prepared, false);
        let mut first = None;
        while player.world.tick() < 100 {
            player.single_step();
            let s = player.terrain_decals.0.get(&1).copied().unwrap_or_default();
            if first.is_none() && s.kind.is_some() {
                first = Some((player.world.tick(), s.shown));
            }
        }
        let (_, shown) = first.expect("the horde member gets its decal");
        assert_eq!(shown, 0.0);
        let s = player.terrain_decals.0[&1];
        assert_eq!((s.kind, s.shown, s.size), (Some(Kind::Horde), 1.0, None));
        assert!(
            player
                .terrain_decals
                .0
                .get(&7)
                .is_none_or(|s| s.kind.is_none())
        );
    }
}
