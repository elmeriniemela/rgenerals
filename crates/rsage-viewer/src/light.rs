//! Client dynamic lights: `LightPulseFXNugget`, `W3DDisplay::createLightPulse` and
//! `W3DDynamicLight`, lighting the terrain as `HeightMapRenderObjClass::doTheDynamicLight`.

/// `PATHFIND_CELL_SIZE_F`.
const CELL: f32 = 10.0;
/// `MAX_ENABLED_DYNAMIC_LIGHTS`: the terrain takes at most this many each frame.
pub const MAX_ENABLED: usize = 20;
/// Per light two vec4s, then a vec4 holding the count (`terrain.wgsl` `Pulses`).
pub type Uniform = [[f32; 4]; MAX_ENABLED * 2 + 1];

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
    pub fn parse(fields: &[rsage_assets::data::Entry]) -> Self {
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
    /// The terrain shader's lights in viewer axes (game x, z, y).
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

#[cfg(test)]
mod tests {
    use super::*;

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
        // The uniform carries the light in viewer axes and the count.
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
