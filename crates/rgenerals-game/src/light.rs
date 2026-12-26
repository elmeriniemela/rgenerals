//! Client map lights and dynamic pulses: `W3DTerrainVisual`, `RTS3DScene`,
//! `LightEnvironmentClass` and `HeightMapRenderObjClass` terrain lighting.

/// `PATHFIND_CELL_SIZE_F`.
const CELL: f32 = 10.0;
/// `MAX_ENABLED_DYNAMIC_LIGHTS`: the terrain takes at most this many each frame.
pub const MAX_ENABLED: usize = 20;
/// Per light two vec4s, then a vec4 holding the count (`terrain.wgsl` `Pulses`).
pub type Uniform = [[f32; 4]; MAX_ENABLED * 2 + 1];

/// A point light in game axes. Map lights keep distinct ambient/diffuse colors.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Point {
    pub position: [f32; 3],
    pub ambient: [f32; 3],
    pub diffuse: [f32; 3],
    pub start: f32,
    pub end: f32,
    /// LightClass FAR_ATTENUATION controls center ranking, independently of DX8.
    attenuate: bool,
}
impl From<&Light> for Point {
    fn from(light: &Light) -> Self {
        Self {
            position: light.position,
            ambient: light.color,
            diffuse: light.color,
            start: light.start,
            end: light.end,
            attenuate: true,
        }
    }
}
/// SceneClass::LightList is appended in map order, unlike the dynamic list.
pub fn map_lights(map: &rgenerals_assets::map::HeightMap) -> Vec<Point> {
    let lights: Vec<_> = map.world.objects.iter().filter_map(|o| o.light()).collect();
    let terrain = lights.iter().any(|l| l.position[2] < 0.0).then(|| {
        rgenerals_sim::terrain::Terrain::new(
            map.width,
            map.height,
            map.border,
            map.samples.clone(),
            vec![0; (map.width as usize).div_ceil(8) * map.height as usize],
            vec![],
            0,
        )
        .expect("validated map light height samples")
    });
    lights
        .into_iter()
        .map(|light| {
            let mut position = light.position;
            if position[2] < 0.0 {
                position[2] = terrain
                    .as_ref()
                    .unwrap()
                    .sample(position[0], position[1])
                    .expect("finite map light coordinates")
                    .height
                    + light.height;
            }
            Point {
                position,
                ambient: light.ambient,
                diffuse: light.diffuse,
                start: light.inner,
                end: light.outer,
                // W3DTerrainVisual sets the range but leaves LightClass's flag off.
                attenuate: false,
            }
        })
        .collect()
}

#[derive(Clone, Copy, Default)]
pub struct SceneLights<'a> {
    pub standard: &'a [Point],
    pub dynamic: &'a [Light],
}

/// BaseHeightMapRenderObjClass::doTheLight's local contribution, in game client axes.
/// It precedes the global diffuse additions and their final clamp.
pub fn terrain_light(lights: &[Point], position: [f32; 3], normal: [f32; 3]) -> [f32; 3] {
    let length = normal.iter().map(|n| n * n).sum::<f32>().sqrt();
    let mut color = [0.0; 3];
    for light in lights {
        let delta = [
            light.position[0] - position[0],
            light.position[2] - position[1],
            light.position[1] - position[2],
        ];
        let distance = delta.iter().map(|d| d * d).sum::<f32>().sqrt();
        if distance >= light.end || light.start < 0.1 {
            continue;
        }
        let factor = (1.0 - (distance - light.start) / (light.end - light.start)).clamp(0.0, 1.0);
        let dot = if distance > 0.0 {
            delta.iter().zip(normal).map(|(d, n)| d * n).sum::<f32>() / (distance * length)
        } else {
            0.0
        };
        let shade = (dot * factor).clamp(0.0, 1.0);
        for (i, c) in color.iter_mut().enumerate() {
            *c += shade * light.diffuse[i] + factor * light.ambient[i];
        }
    }
    color
}

/// `LightPulseFXNugget`'s fields.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Pulse {
    pub color: [f32; 3],
    pub radius: f32,
    /// RadiusAsPercentOfObjectSize, applied by doFXObj only.
    pub object_pct: f32,
    pub increase: u32,
    pub decrease: u32,
}
impl Pulse {
    pub fn parse(fields: &[rgenerals_assets::data::Entry]) -> Self {
        let mut p = Pulse {
            color: [0.0; 3],
            radius: 0.0,
            object_pct: 0.0,
            increase: 0,
            decrease: 0,
        };
        for e in fields {
            let r = super::particles::reals(&e.value);
            let at = |k: usize| r.get(k).copied().unwrap_or(0.0);
            match e.token.as_str() {
                // INI::parseRGBColor: 0..255 components.
                "Color" => p.color = [at(0) / 255.0, at(1) / 255.0, at(2) / 255.0],
                "Radius" => p.radius = at(0),
                "RadiusAsPercentOfObjectSize" => p.object_pct = at(0),
                "IncreaseTime" => p.increase = at(0) as u32,
                "DecreaseTime" => p.decrease = at(0) as u32,
                _ => {}
            }
        }
        p
    }
}

/// One `W3DDynamicLight` (a point light whose ambient and diffuse are both the color).
#[derive(Debug, Clone, PartialEq)]
pub struct Light {
    pub position: [f32; 3],
    /// Current ambient (= diffuse) color.
    pub color: [f32; 3],
    /// Far attenuation start and current end.
    pub start: f32,
    pub end: f32,
    pub enabled: bool,
    prior_enabled: bool,
    target_color: [f32; 3],
    target_end: f32,
    increase: u32,
    cur_increase: u32,
    decay: u32,
    cur_decay: u32,
    /// The drawable whose module keeps this light (W3DPoliceCarDraw's `m_light`).
    owner: Option<u32>,
}
impl Light {
    /// `W3DDynamicLight::On_Frame_Update`, with decay of both range and color.
    fn frame_update(&mut self) {
        if !self.enabled {
            return;
        }
        let factor = if self.cur_increase > 0 && self.increase > 0 {
            self.cur_increase -= 1;
            (self.increase - self.cur_increase) as f32 / self.increase as f32
        } else if self.decay == 0 {
            1.0
        } else {
            self.cur_decay -= 1;
            if self.cur_decay == 0 {
                self.enabled = false;
                return;
            }
            self.cur_decay as f32 / self.decay as f32
        };
        self.end = (factor * self.target_end).max(self.start);
        self.color = self.target_color.map(|c| c * factor);
    }
}

/// `RTS3DScene`'s dynamic light list, newest first (`RefRenderObjListClass::Add`).
#[derive(Debug, Default)]
pub struct Lights {
    pub list: Vec<Light>,
}
impl Lights {
    /// `createLightPulse(pos, color, 1, radius, increase, decrease)`.
    pub fn pulse(&mut self, at: [f32; 3], pulse: &Pulse, radius: f32) {
        let (inner, width) = (1.0, radius);
        if inner + width < 2.0 * CELL + 1.0 {
            return; // "it basically won't make any visual difference."
        }
        let light = Light {
            position: at,
            color: pulse.color,
            start: inner,
            end: inner + width,
            enabled: true,
            prior_enabled: false,
            target_color: pulse.color,
            target_end: inner + width,
            increase: pulse.increase,
            cur_increase: pulse.increase,
            decay: pulse.decrease,
            cur_decay: pulse.decrease,
            owner: None,
        };
        // getADynamicLight reuses the first disabled light, else adds one.
        match self.list.iter_mut().find(|l| !l.enabled) {
            Some(slot) => {
                let prior = slot.prior_enabled;
                *slot = Light {
                    prior_enabled: prior,
                    ..light
                };
            }
            None => self.list.insert(0, light),
        }
    }
    /// A drawable's own light, made on first use (`getADynamicLight`) and set each
    /// draw: position, color and far attenuation range, never decaying.
    pub fn own(&mut self, owner: u32, at: [f32; 3], color: [f32; 3], range: [f32; 2]) {
        let light = Light {
            position: at,
            color,
            start: range[0],
            end: range[1],
            enabled: true,
            prior_enabled: false,
            target_color: color,
            target_end: range[1],
            increase: 0,
            cur_increase: 0,
            decay: 0,
            cur_decay: 0,
            owner: Some(owner),
        };
        if let Some(l) = self.list.iter_mut().find(|l| l.owner == Some(owner)) {
            *l = Light {
                prior_enabled: l.prior_enabled,
                ..light
            };
            return;
        }
        match self.list.iter_mut().find(|l| !l.enabled) {
            Some(slot) => {
                let prior = slot.prior_enabled;
                *slot = Light {
                    prior_enabled: prior,
                    ..light
                };
            }
            None => self.list.insert(0, light),
        }
    }
    /// The owning module went (`~W3DPoliceCarDraw`): its light fades over five
    /// frames (`setFrameFade(0, 5)`, decaying range and color) and is free again.
    pub fn release(&mut self, keep: impl Fn(u32) -> bool) {
        for l in &mut self.list {
            if l.owner.is_some_and(|o| !keep(o)) {
                l.owner = None;
                l.decay = 5;
                l.cur_decay = 5;
            }
        }
    }
    /// One client frame: every light's On_Frame_Update, then the terrain's selection
    /// of at most MAX_ENABLED lights that are or were just enabled (whole map in view).
    pub fn frame(&mut self) {
        for light in &mut self.list {
            light.frame_update();
        }
    }
    /// The terrain's lights this frame (`HeightMapRenderObjClass::On_Frame_Update`);
    /// lights switched off this frame still take a slot but add nothing.
    pub fn terrain(&self) -> impl Iterator<Item = &Light> {
        self.list
            .iter()
            .filter(|l| l.enabled || l.prior_enabled)
            .take(MAX_ENABLED)
            .filter(|l| l.enabled)
    }
    /// Records `m_priorEnable` after the terrain has read this frame's lights.
    pub fn end_frame(&mut self) {
        for light in &mut self.list {
            light.prior_enabled = light.enabled;
        }
    }
    pub fn clear(&mut self) {
        self.list.clear();
    }
    /// The terrain shader's lights in game client axes (game x, z, y).
    pub fn uniform(&self) -> Uniform {
        let mut out = [[0.0; 4]; MAX_ENABLED * 2 + 1];
        let mut n = 0;
        for l in self.terrain() {
            let p = l.position;
            out[n * 2] = [p[0], p[2], p[1], l.end];
            out[n * 2 + 1] = [l.color[0], l.color[1], l.color[2], l.start];
            n += 1;
        }
        out[MAX_ENABLED * 2][0] = n as f32;
        out
    }
}

/// Source-derived `LightEnvironmentClass`: object-center attenuation, weak diffuse
/// folded into ambient, then the four strongest light contributions. Unlike
/// the terrain path this considers every enabled dynamic light.
pub fn environment(
    globals: &[[f32; 4]],
    center: [f32; 3],
    radius: f32,
    scene: SceneLights<'_>,
    infantry: f32,
    receives: bool,
    tint: [f32; 3],
) -> [[f32; 4]; 13] {
    let mut out = [[0.0; 4]; 13];
    out[0] = globals[0];
    // Rank, diffuse, direction/point position and outer radius, point ambient and inner radius.
    struct Contribution {
        strength: f32,
        diffuse: [f32; 4],
        ray: [f32; 4],
        point: [f32; 4],
    }
    let mut contributions = vec![];
    for i in 0..3 {
        let d: [f32; 4] = std::array::from_fn(|k| {
            if k < 3 {
                (globals[1 + i][k] * infantry).min(1.0) + tint[k]
            } else {
                0.0
            }
        });
        if d[..3].iter().all(|c| *c < 0.05) {
            continue;
        }
        let strength = d.iter().map(|c| c * c).sum();
        contributions.push(Contribution {
            strength,
            diffuse: d,
            ray: globals[4 + i],
            point: [0.0; 4],
        });
    }
    for light in scene
        .standard
        .iter()
        .copied()
        .chain(
            scene
                .dynamic
                .iter()
                .filter(|l| receives && l.enabled)
                .map(Point::from),
        )
        .filter(|l| l.diffuse.iter().any(|c| *c >= 0.05))
    {
        let delta = [
            light.position[0] - center[0],
            light.position[2] - center[1],
            light.position[1] - center[2],
        ];
        let distance = delta.iter().map(|c| c * c).sum::<f32>().sqrt();
        if distance > light.end + radius {
            continue;
        }
        let attenuation = if !light.attenuate || distance <= light.start {
            1.0
        } else if distance >= light.end {
            0.0
        } else {
            (light.end - distance) / (light.end - light.start)
        };
        let weak = light.diffuse.iter().map(|c| c * c).sum::<f32>() <= 0.25;
        for (i, c) in light.ambient.iter().enumerate() {
            out[0][i] += (c + if weak { light.diffuse[i] } else { 0.0 }) * attenuation;
        }
        let strength = if weak {
            0.0
        } else {
            light
                .diffuse
                .iter()
                .map(|c| (c * attenuation).powi(2))
                .sum()
        };
        let color = [light.diffuse[0], light.diffuse[1], light.diffuse[2], 0.0];
        contributions.push(Contribution {
            strength,
            diffuse: color,
            ray: [
                light.position[0],
                light.position[2],
                light.position[1],
                light.end,
            ],
            point: [
                light.ambient[0],
                light.ambient[1],
                light.ambient[2],
                light.start,
            ],
        });
    }
    contributions.sort_by(|a, b| b.strength.total_cmp(&a.strength));
    for (i, contribution) in contributions.into_iter().take(4).enumerate() {
        out[1 + i] = contribution.diffuse;
        out[5 + i] = contribution.ray;
        out[9 + i] = contribution.point;
    }
    // W3DScene: the tint is also added to the equivalent ambient.
    for (c, t) in out[0][..3].iter_mut().zip(tint) {
        *c = (*c + t).clamp(0.0, 1.0);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn map_light(position: [f32; 3]) -> rgenerals_assets::map::objects::MapObject {
        use rgenerals_assets::map::objects::{Dict, MapObject, Value};
        MapObject {
            position,
            angle: 0.0,
            flags: 0,
            name: "OrdinaryTemplateName".into(),
            properties: Dict(vec![
                ("lightHeightAboveTerrain".into(), Value::Real(12.0)),
                ("lightAmbientColor".into(), Value::Int(0x102030)),
                ("lightDiffuseColor".into(), Value::Int(0xff8000)),
                ("lightInnerRadius".into(), Value::Real(10.0)),
                ("lightOuterRadius".into(), Value::Real(100.0)),
            ]),
        }
    }

    /// Source-derived WorldHeightMap/MapObject and W3DTerrainVisual properties.
    #[test]
    fn map_light_properties_preserve_order_colors_and_height_rules() {
        use rgenerals_assets::map::{
            HeightMap,
            objects::{Value, World},
        };
        let mut wrong_type = map_light([1.0; 3]);
        wrong_type.properties.0[0].1 = Value::Int(12);
        assert!(!wrong_type.is_light());
        assert!(wrong_type.light().is_none());
        let map = HeightMap {
            width: 4,
            height: 4,
            border: 0,
            boundaries: vec![],
            samples: vec![32; 16],
            blend: None,
            polygons: None,
            world: World {
                objects: vec![
                    map_light([10.0, 10.0, -1.0]),
                    wrong_type,
                    map_light([20.0, 20.0, 3.0]),
                ],
                ..Default::default()
            },
        };
        let lights = map_lights(&map);
        assert_eq!(lights.len(), 2);
        assert_eq!(lights[0].position, [10.0, 10.0, 32.0]);
        assert_eq!(lights[1].position, [20.0, 20.0, 3.0]);
        assert_eq!(
            lights[0].ambient,
            [16.0 / 255.0, 32.0 / 255.0, 48.0 / 255.0]
        );
        assert_eq!(lights[0].diffuse, [1.0, 128.0 / 255.0, 0.0]);
        assert_eq!((lights[0].start, lights[0].end), (10.0, 100.0));
        assert!(!lights[0].attenuate);
    }

    /// Source-derived: standard LightList is independent of ReceivesDynamicLights;
    /// center attenuation stays disabled, ties retain file order, ambient sums
    /// even from lights beyond the strongest four. DX8 keeps the separate colors.
    #[test]
    fn standard_lights_keep_file_order_and_ignore_dynamic_opt_out() {
        let globals = [[0.0; 4]; 7];
        let points: Vec<_> = (0..5)
            .map(|i| Point {
                position: [80.0 + i as f32, 0.0, 0.0],
                ambient: [0.01, 0.02, 0.03],
                diffuse: [0.6, 0.0, 0.0],
                start: 10.0,
                end: 100.0,
                attenuate: false,
            })
            .collect();
        let mut dynamic = Lights::default();
        dynamic.pulse([0.0; 3], &pulse(100.0, 0, 0), 100.0);
        let scene = SceneLights {
            standard: &points,
            dynamic: &dynamic.list,
        };
        let e = environment(&globals, [0.0; 3], 1.0, scene, 1.0, false, [0.0; 3]);
        for i in 0..4 {
            assert_eq!(e[5 + i], [80.0 + i as f32, 0.0, 0.0, 100.0]);
            assert_eq!(e[9 + i], [0.01, 0.02, 0.03, 10.0]);
        }
        assert!((e[0][0] - 0.05).abs() < 1e-6);
        let enabled = environment(&globals, [0.0; 3], 1.0, scene, 1.0, true, [0.0; 3]);
        assert_eq!(enabled[5][3], 101.0, "enabled dynamic light ranks first");
        let far = environment(
            &globals,
            [-30.0, 0.0, 0.0],
            1.0,
            scene,
            1.0,
            false,
            [0.0; 3],
        );
        assert_eq!(
            far, [[0.0; 4]; 13],
            "sphere intersection culls standard lights too"
        );
        let ambient_only = [Point {
            diffuse: [0.0; 3],
            ambient: [1.0; 3],
            ..points[0]
        }];
        let e = environment(
            &globals,
            [0.0; 3],
            1.0,
            SceneLights {
                standard: &ambient_only,
                dynamic: &[],
            },
            1.0,
            false,
            [0.0; 3],
        );
        assert_eq!(
            e, [[0.0; 4]; 13],
            "Add_Light rejects negligible diffuse before adding ambient"
        );
    }

    /// Source-derived doTheLight: distinct colors, per-vertex attenuation, normal
    /// normalization, ambient-only lights and the inner-radius guard.
    #[test]
    fn terrain_map_lights_use_vertex_falloff_and_separate_colors() {
        let light = Point {
            position: [0.0, 0.0, 10.0],
            ambient: [0.2, 0.0, 0.0],
            diffuse: [0.0, 0.6, 0.0],
            start: 10.0,
            end: 30.0,
            attenuate: false,
        };
        assert_eq!(
            terrain_light(&[light], [0.0; 3], [0.0, 2.0, 0.0]),
            [0.2, 0.6, 0.0]
        );
        assert_eq!(
            terrain_light(&[light], [0.0, -10.0, 0.0], [0.0, 1.0, 0.0]),
            [0.1, 0.3, 0.0]
        );
        assert_eq!(
            terrain_light(&[light], [0.0, -20.0, 0.0], [0.0, 1.0, 0.0]),
            [0.0; 3]
        );
        assert_eq!(
            terrain_light(&[light], [0.0; 3], [0.0, -1.0, 0.0]),
            [0.2, 0.0, 0.0]
        );
        assert_eq!(
            terrain_light(
                &[Point {
                    diffuse: [0.0; 3],
                    ..light
                }],
                [0.0; 3],
                [0.0, 1.0, 0.0]
            ),
            [0.2, 0.0, 0.0]
        );
        assert_eq!(
            terrain_light(
                &[Point {
                    start: 0.0,
                    ..light
                }],
                [0.0; 3],
                [0.0, 1.0, 0.0]
            ),
            [0.0; 3]
        );
    }

    /// Source-derived LightEnvironmentClass ranking and ambient folding. Equal
    /// strength globals retain their order; point attenuation is left to DX8.
    #[test]
    fn model_lights_rank_at_the_center_and_preserve_point_parameters() {
        let mut globals = [[0.0; 4]; 7];
        globals[0] = [0.1, 0.1, 0.1, 0.0];
        for i in 0..3 {
            globals[1 + i] = [0.2, 0.0, 0.0, 0.0];
            globals[4 + i][i] = 1.0;
        }
        let mut lights = Lights::default();
        lights.pulse([0.0, 0.0, 0.0], &pulse(30.0, 0, 0), 30.0);
        lights.list[0].color = [0.6, 0.0, 0.0];
        let e = environment(
            &globals,
            [0.0; 3],
            1.0,
            SceneLights {
                standard: &[],
                dynamic: &lights.list,
            },
            1.0,
            true,
            [0.0; 3],
        );
        assert_eq!(e[1], [0.6, 0.0, 0.0, 0.0]);
        assert_eq!(e[5], [0.0, 0.0, 0.0, 31.0]);
        assert_eq!(e[9], [0.6, 0.0, 0.0, 1.0]);
        assert_eq!(e[6], globals[4]);
        assert_eq!(e[7], globals[5]);
        assert_eq!(e[8], globals[6]);
        assert!((e[0][0] - 0.7).abs() < 1e-6);
        lights.list[0].color = [0.2, 0.0, 0.0];
        let weak = environment(
            &globals,
            [0.0; 3],
            1.0,
            SceneLights {
                standard: &[],
                dynamic: &lights.list,
            },
            0.5,
            true,
            [0.0; 3],
        );
        assert!(
            (weak[0][0] - 0.5).abs() < 1e-6,
            "weak diffuse is folded into ambient"
        );
        assert_eq!(
            weak[1],
            [0.1, 0.0, 0.0, 0.0],
            "infantry scales global diffuse"
        );
        assert_eq!(weak[8][3], 31.0, "weak point lights still reach DX8");
        let disabled = environment(
            &globals,
            [0.0; 3],
            1.0,
            SceneLights {
                standard: &[],
                dynamic: &lights.list,
            },
            1.0,
            false,
            [0.0; 3],
        );
        assert_eq!(disabled[0], globals[0]);
        let far = environment(
            &globals,
            [40.0, 0.0, 0.0],
            1.0,
            SceneLights {
                standard: &[],
                dynamic: &lights.list,
            },
            1.0,
            true,
            [0.0; 3],
        );
        assert_eq!(far, disabled, "sphere intersection culls remote pulses");
    }

    /// `doTheDynamicLight` for one vertex, as `terrain.wgsl`'s `dynamic_light`: the static light plus each light's clamped N.L
    /// diffuse and its ambient, both scaled by the linear far attenuation, clamped.
    pub fn shade<'a>(
        lights: impl Iterator<Item = &'a Light>,
        vertex: [f32; 3],
        normal: [f32; 3],
        base: [f32; 3],
    ) -> [f32; 3] {
        let mut s = base;
        for l in lights {
            let d = [0, 1, 2].map(|i| vertex[i] - l.position[i]);
            let dist = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
            if dist >= l.end || l.start < 0.1 {
                continue;
            }
            let factor = (1.0 - (dist - l.start) / (l.end - l.start)).clamp(0.0, 1.0);
            let dot = if dist > 0.0 {
                -(d[0] * normal[0] + d[1] * normal[1] + d[2] * normal[2]) / dist
            } else {
                0.0
            };
            let lit = (dot * factor).clamp(0.0, 1.0);
            for (c, color) in s.iter_mut().zip(l.color) {
                *c += lit * color + factor * color;
            }
        }
        s.map(|c| c.clamp(0.0, 1.0))
    }

    fn pulse(radius: f32, increase: u32, decrease: u32) -> Pulse {
        Pulse {
            color: [1.0, 1.0, 128.0 / 255.0],
            radius,
            object_pct: 0.0,
            increase,
            decrease,
        }
    }

    /// Source-derived: createLightPulse drops pulses whose 1 + Radius is under two
    /// cells plus one (Radius 15 tank guns), keeps Radius 20 and above.
    #[test]
    fn light_pulses_under_two_cells_are_dropped() {
        let mut lights = Lights::default();
        lights.pulse([0.0; 3], &pulse(15.0, 0, 15), 15.0);
        lights.pulse([0.0; 3], &pulse(19.9, 0, 15), 19.9);
        assert!(lights.list.is_empty());
        lights.pulse([0.0; 3], &pulse(20.0, 0, 15), 20.0);
        assert_eq!(lights.list.len(), 1);
        assert_eq!((lights.list[0].start, lights.list[0].end), (1.0, 21.0));
    }

    /// Source-derived W3DDynamicLight::On_Frame_Update: DecreaseTime 500 ms (15
    /// frames) scales color and range by 14/15 .. 1/15, then switches off, freeing the
    /// light for getADynamicLight; the range never drops below the far start.
    #[test]
    fn light_pulse_decays_range_and_color_then_frees_the_light() {
        let mut lights = Lights::default();
        lights.pulse([5.0, 6.0, 7.0], &pulse(30.0, 0, 15), 30.0);
        lights.frame();
        let l = &lights.list[0];
        assert!((l.end - 31.0 * 14.0 / 15.0).abs() < 1e-4);
        assert!((l.color[0] - 14.0 / 15.0).abs() < 1e-6);
        for _ in 0..13 {
            lights.frame();
        }
        let l = &lights.list[0];
        assert!(l.enabled && (l.end - 31.0 / 15.0).abs() < 1e-4);
        lights.frame();
        assert!(!lights.list[0].enabled);
        // Switched off this frame: still a terrain slot, but lights nothing.
        assert_eq!(lights.terrain().count(), 0);
        lights.end_frame();
        lights.pulse([0.0; 3], &pulse(25.0, 0, 3), 25.0);
        assert_eq!(lights.list.len(), 1, "the disabled light is reused");
        assert_eq!(lights.list[0].position, [0.0; 3]);
    }

    /// Source-derived: IncreaseTime ramps the factor up by 1/n per frame before the
    /// decay; DecreaseTime 0 keeps the light at full strength forever.
    #[test]
    fn light_pulse_increase_ramps_and_zero_decay_lasts() {
        let mut lights = Lights::default();
        lights.pulse([0.0; 3], &pulse(30.0, 3, 6), 30.0);
        let mut factors = vec![];
        for _ in 0..8 {
            lights.frame();
            let l = &lights.list[0];
            factors.push(l.enabled.then_some((l.color[0] * 6.0).round() as u32));
        }
        // 1/3, 2/3, 3/3, then 5/6 .. 1/6 and off.
        assert_eq!(
            factors,
            [
                Some(2),
                Some(4),
                Some(6),
                Some(5),
                Some(4),
                Some(3),
                Some(2),
                Some(1)
            ]
        );
        let mut forever = Lights::default();
        forever.pulse([0.0; 3], &pulse(30.0, 0, 0), 30.0);
        for _ in 0..1000 {
            forever.frame();
        }
        assert!(forever.list[0].enabled && forever.list[0].color[0] == 1.0);
    }

    /// Source-derived doTheDynamicLight: linear falloff from the far start to the end,
    /// ambient plus N.L diffuse of the same color added to the static light, clamped.
    #[test]
    fn dynamic_light_adds_attenuated_ambient_and_diffuse_to_static_light() {
        let mut lights = Lights::default();
        lights.pulse([0.0, 0.0, 10.0], &pulse(30.0, 0, 0), 30.0);
        let up = [0.0, 0.0, 1.0];
        let base = [0.2, 0.2, 0.2];
        // Straight below at distance 10: factor 1 - 9/30, N.L 1.
        let below = shade(lights.terrain(), [0.0, 0.0, 0.0], up, base);
        let f = 1.0 - 9.0 / 30.0;
        assert!((below[2] - (0.2 + 2.0 * f * 128.0 / 255.0)).abs() < 1e-5);
        assert_eq!(below[0], 1.0, "clamped per channel");
        // Level with the light: only the ambient part.
        let side = shade(lights.terrain(), [20.0, 0.0, 10.0], up, base);
        let f = 1.0 - 19.0 / 30.0;
        assert!((side[0] - (0.2 + f)).abs() < 1e-5);
        // Beyond the end: untouched.
        assert_eq!(shade(lights.terrain(), [40.0, 0.0, 10.0], up, base), base);
        // The uniform carries the light in game client axes and the count.
        let u = lights.uniform();
        assert_eq!(u[0], [0.0, 10.0, 0.0, 31.0]);
        assert_eq!(u[1][3], 1.0);
        assert_eq!(u[MAX_ENABLED * 2][0], 1.0);
    }

    /// Source-derived: the terrain takes the first MAX_ENABLED listed lights, newest
    /// first, so a 21st simultaneous pulse does not light the ground.
    #[test]
    fn terrain_takes_the_newest_twenty_lights() {
        let mut lights = Lights::default();
        for i in 0..21 {
            lights.pulse([i as f32, 0.0, 0.0], &pulse(30.0, 0, 0), 30.0);
        }
        lights.frame();
        let taken: Vec<f32> = lights.terrain().map(|l| l.position[0]).collect();
        assert_eq!(taken.len(), MAX_ENABLED);
        assert_eq!(taken[0], 20.0);
        assert!(!taken.contains(&0.0));
    }
}
