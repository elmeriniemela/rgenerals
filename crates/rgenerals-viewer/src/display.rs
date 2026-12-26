//! The detail options: GameLOD.ini's StaticGameLOD presets as
//! `GameLODManager::applyStaticLODLevel` applies them to GlobalData, the options menu's
//! advanced display settings (`OptionsMenu` `saveOptions`, `setDefaults`) and gamma.
//! Presentation only; nothing reaches the world.
//! Original source copyright Electronic Arts; see docs/LICENSE.md and docs/NOTICE.md.
use rgenerals_assets::data::Value;
use rgenerals_scenario::templates::ControlBar;
use serde::{Deserialize, Serialize};

/// ComboBoxDetail's entries in order (`HIGHDETAIL` .. `CUSTOMDETAIL`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Detail {
    /// `findStaticLODLevel` on hardware past every preset's benchmark.
    #[default]
    High,
    Medium,
    Low,
    Custom,
}
impl Detail {
    pub const ALL: [Detail; 4] = [Detail::High, Detail::Medium, Detail::Low, Detail::Custom];
    /// The StaticGameLODLevel.
    pub fn level(self) -> u8 {
        [2, 1, 0, 3][self as usize]
    }
    /// Whether Drawable's constructor makes a draw module needing `min_lod`.
    pub fn draws(min_lod: u8, settings: &Settings) -> bool {
        !settings.draw_module_lod || min_lod <= settings.level
    }
    /// The entry's `GUI:` label.
    pub fn label(self) -> &'static str {
        ["GUI:High", "GUI:Medium", "GUI:Low", "GUI:Custom"][self as usize]
    }
}
/// One `StaticGameLODInfo`, with its constructor's defaults.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Preset {
    pub max_particles: i32,
    pub shadow_volumes: bool,
    pub shadow_decals: bool,
    pub cloud_map: bool,
    pub light_map: bool,
    pub soft_water: bool,
    pub track_edges: i32,
    pub track_opaque_edges: i32,
    pub track_fade_ms: i32,
    pub buildup_scaffolds: bool,
    pub tree_sway: bool,
    pub heat_effects: bool,
    pub texture_reduction: i32,
    pub fps_limit: bool,
    pub dynamic_lod: bool,
    pub trees: bool,
}
impl Default for Preset {
    fn default() -> Self {
        Self {
            max_particles: 2500,
            shadow_volumes: true,
            shadow_decals: true,
            cloud_map: true,
            light_map: true,
            soft_water: true,
            track_edges: 100,
            track_opaque_edges: 25,
            track_fade_ms: 300_000,
            buildup_scaffolds: true,
            tree_sway: true,
            heat_effects: true,
            texture_reduction: 0,
            fps_limit: true,
            dynamic_lod: true,
            trees: true,
        }
    }
}
/// GameLOD.ini's Low, Medium and High StaticGameLOD blocks.
#[derive(Debug, Clone, Default)]
pub struct Presets(pub [Preset; 3]);
impl Presets {
    pub fn load(bar: &ControlBar) -> Self {
        let mut presets = Presets::default();
        for (i, name) in ["Low", "Medium", "High"].into_iter().enumerate() {
            let p = &mut presets.0[i];
            for e in bar.static_lods.get(name).into_iter().flatten() {
                let int = match &e.value {
                    Value::Int(v) => *v,
                    Value::UInt(v) => i32::try_from(*v).unwrap_or(i32::MAX),
                    Value::Real(v) => *v as i32,
                    _ => 0,
                };
                let flag = matches!(e.value, Value::Bool(true));
                match e.token.as_str() {
                    "MaxParticleCount" => p.max_particles = int,
                    "MaxTankTrackEdges" => p.track_edges = int,
                    "MaxTankTrackOpaqueEdges" => p.track_opaque_edges = int,
                    "MaxTankTrackFadeDelay" => p.track_fade_ms = int,
                    "TextureReductionFactor" => p.texture_reduction = int,
                    "UseShadowVolumes" => p.shadow_volumes = flag,
                    "UseShadowDecals" => p.shadow_decals = flag,
                    "UseCloudMap" => p.cloud_map = flag,
                    "UseLightMap" => p.light_map = flag,
                    "ShowSoftWaterEdge" => p.soft_water = flag,
                    "UseBuildupScaffolds" => p.buildup_scaffolds = flag,
                    "UseTreeSway" => p.tree_sway = flag,
                    "UseHeatEffects" => p.heat_effects = flag,
                    _ => {}
                }
            }
        }
        presets
    }
    fn get(&self, detail: Detail) -> Option<&Preset> {
        match detail {
            Detail::Low => Some(&self.0[0]),
            Detail::Medium => Some(&self.0[1]),
            Detail::High => Some(&self.0[2]),
            Detail::Custom => None,
        }
    }
}
/// The GlobalData display settings the detail level and the advanced options set.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub max_particles: i32,
    pub shadow_volumes: bool,
    pub shadow_decals: bool,
    pub cloud_map: bool,
    pub light_map: bool,
    pub soft_water: bool,
    pub track_edges: i32,
    pub track_opaque_edges: i32,
    pub track_fade_ms: i32,
    /// `m_useDrawModuleLOD`: no extra animations (scaffolds).
    pub draw_module_lod: bool,
    pub tree_sway: bool,
    pub heat_effects: bool,
    pub dynamic_lod: bool,
    pub fps_limit: bool,
    pub trees: bool,
    pub texture_reduction: i32,
    /// `m_enableBehindBuildingMarkers`, outside the presets.
    pub behind_building: bool,
    /// `getStaticLODLevel` (StaticGameLODLevel: LOW 0 .. CUSTOM 3).
    pub level: u8,
}
impl Default for Settings {
    fn default() -> Self {
        Settings::from_preset(&Preset::default(), 0, true, true, Detail::High)
    }
}
impl Settings {
    /// `applyStaticLODLevel`'s GlobalData writes.
    fn from_preset(
        p: &Preset,
        texture_reduction: i32,
        trees: bool,
        behind: bool,
        detail: Detail,
    ) -> Self {
        Settings {
            max_particles: p.max_particles,
            shadow_volumes: p.shadow_volumes,
            shadow_decals: p.shadow_decals,
            cloud_map: p.cloud_map,
            light_map: p.light_map,
            soft_water: p.soft_water,
            track_edges: p.track_edges,
            track_opaque_edges: p.track_opaque_edges,
            track_fade_ms: p.track_fade_ms,
            draw_module_lod: !p.buildup_scaffolds,
            tree_sway: p.tree_sway,
            heat_effects: p.heat_effects,
            dynamic_lod: p.dynamic_lod,
            fps_limit: p.fps_limit,
            trees,
            texture_reduction,
            behind_building: behind,
            level: detail.level(),
        }
    }
    /// `refreshCustomStaticLODLevel`: the settings as the Custom preset (tree sway
    /// borrows the extra animations).
    fn to_custom(self) -> Preset {
        Preset {
            max_particles: self.max_particles,
            shadow_volumes: self.shadow_volumes,
            shadow_decals: self.shadow_decals,
            cloud_map: self.cloud_map,
            light_map: self.light_map,
            soft_water: self.soft_water,
            track_edges: self.track_edges,
            track_opaque_edges: self.track_opaque_edges,
            track_fade_ms: self.track_fade_ms,
            buildup_scaffolds: !self.draw_module_lod,
            tree_sway: !self.draw_module_lod,
            heat_effects: self.heat_effects,
            texture_reduction: self.texture_reduction,
            fps_limit: self.fps_limit,
            dynamic_lod: self.dynamic_lod,
            trees: self.trees,
        }
    }
}
/// The saved display options (Options.ini's StaticGameLOD, the Custom preset's
/// values, BuildingOcclusion, Gamma and AntiAliasing).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Display {
    pub detail: Detail,
    pub custom: Preset,
    pub behind_building: bool,
    /// SliderGamma's position, 0-100.
    pub gamma: i32,
    /// ComboBoxAntiAliasing's entry (off, low, high).
    pub anti_aliasing: i32,
}
impl Default for Display {
    fn default() -> Self {
        Display {
            detail: Detail::High,
            custom: Preset::default(),
            behind_building: true,
            gamma: 50,
            anti_aliasing: 0,
        }
    }
}
/// `NUM_ALIASING_MODES`.
pub const ALIASING_MODES: i32 = 3;
/// SliderGamma's, LowResSlider's and ParticleCapSlider's SLIDERDATA.
pub const GAMMA_RANGE: [i32; 2] = [0, 100];
pub const TEXTURE_RANGE: [i32; 2] = [0, 2];
pub const PARTICLE_RANGE: [i32; 2] = [100, 5000];
impl Display {
    /// The GlobalData settings of the saved level: a preset level's (the
    /// recommended texture reduction, none on hardware that passes High, and trees
    /// when memory passed), or the Custom preset's.
    pub fn settings(&self, presets: &Presets) -> Settings {
        match presets.get(self.detail) {
            Some(p) => Settings::from_preset(p, 0, true, self.behind_building, self.detail),
            None => Settings::from_preset(
                &self.custom,
                self.custom.texture_reduction,
                self.custom.trees,
                self.behind_building,
                Detail::Custom,
            ),
        }
    }
    /// `saveOptions` with the advanced gadgets' values: a Custom level stores them as
    /// its preset (`setStaticLODLevel(STATIC_GAME_LOD_CUSTOM)`); BuildingOcclusion is
    /// saved only then.
    pub fn accept(&mut self, detail: Detail, advanced: Settings) {
        if detail == Detail::Custom {
            self.custom = advanced.to_custom();
            self.behind_building = advanced.behind_building;
        }
        self.detail = detail;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Source-derived applyStaticLODLevel and refreshCustomStaticLODLevel: a preset
    /// level takes its preset's values (scaffolds turning the draw module LOD off), a
    /// Custom level the accepted gadgets', with tree sway following the extra
    /// animations; BuildingOcclusion changes only with Custom.
    #[test]
    fn detail_levels_set_the_display_settings() {
        let low = Preset {
            max_particles: 500,
            shadow_volumes: false,
            shadow_decals: false,
            buildup_scaffolds: false,
            tree_sway: false,
            texture_reduction: 1,
            ..Preset::default()
        };
        let presets = Presets([low, Preset::default(), Preset::default()]);
        let mut display = Display {
            detail: Detail::Low,
            ..Display::default()
        };
        let s = display.settings(&presets);
        assert_eq!(s.max_particles, 500);
        assert!(!s.shadow_volumes && !s.shadow_decals && !s.tree_sway);
        assert!(s.draw_module_lod);
        assert_eq!(s.texture_reduction, 0, "the recommended reduction");
        // Drawable's constructor: Low drops the MEDIUM draw modules (scaffolds).
        assert!(Detail::draws(0, &s) && !Detail::draws(1, &s));
        let advanced = Settings {
            max_particles: 1200,
            draw_module_lod: false,
            tree_sway: false,
            behind_building: false,
            ..s
        };
        display.accept(Detail::Low, advanced);
        assert!(display.behind_building);
        display.accept(Detail::Custom, advanced);
        let s = display.settings(&presets);
        assert_eq!(s.max_particles, 1200);
        assert!(s.tree_sway, "borrowed from the extra animations");
        assert!(!s.behind_building);
        assert!(
            Detail::draws(1, &s) && Detail::draws(3, &s),
            "Custom passes them"
        );
        let high = Display::default().settings(&Presets([low, low, low]));
        assert!(
            high.draw_module_lod && Detail::draws(1, &high),
            "High passes MEDIUM"
        );
    }
}
