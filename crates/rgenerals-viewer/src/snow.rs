//! `SnowManager` and `W3DSnowManager`: the map's falling weather (snow or rain) in a
//! box of emitters around the camera. Weather.ini's `Weather` block, overridden by the
//! map's map.ini, enables it. Each emitter on a grid of `1 / SnowBoxDensity` spacing
//! drops one flake from a ceiling half a box above the camera. Its height comes from
//! a 64x64 table of random start heights, the elapsed time times SnowVelocity and the
//! camera height, wrapped over the box. It sways sideways by SnowAmplitude sines of
//! its height. Flakes draw as alpha-blended camera-facing squares: hardware point
//! sprites `SnowPointSize` times the view height over their distance in pixels,
//! clamped to SnowMinPointSize..SnowMaxPointSize. With SnowPointSprites off they are
//! `SnowQuadSize` quads swayed in view space. SHOW_WEATHER hides or shows them.
//! Original source copyright Electronic Arts; see docs/LICENSE.md and docs/NOTICE.md.
use crate::particles::{Batch, Shader, Vertex};
use rgenerals_assets::data::{Catalog, Value};

/// `SNOW_NOISE_X` and `SNOW_NOISE_Y`.
const NOISE: usize = 64;
/// `MAXIMUM_CAMERA_DISTANCE`.
const MAXIMUM_CAMERA_DISTANCE: i32 = 100_000;
/// `TheW3DFrameLengthInMsec`: W3D's sync time steps 33 ms a drawn client frame.
const FRAME_SECONDS: f32 = 33.0 / 1000.0;

/// `WeatherSetting` with its constructor's defaults.
#[derive(Debug, Clone, PartialEq)]
pub struct Weather {
    pub enabled: bool,
    pub texture: String,
    pub frequency: [f32; 2],
    pub amplitude: f32,
    pub point_size: f32,
    pub max_point_size: f32,
    pub min_point_size: f32,
    pub quad_size: f32,
    pub box_dimensions: f32,
    pub density: f32,
    pub velocity: f32,
    pub point_sprites: bool,
}
impl Default for Weather {
    fn default() -> Self {
        Self {
            enabled: false,
            texture: "EXSnowFlake.tga".into(),
            frequency: [0.0533, 0.0275],
            amplitude: 5.0,
            point_size: 1.0,
            max_point_size: 64.0,
            min_point_size: 0.0,
            quad_size: 0.5,
            box_dimensions: 200.0,
            density: 1.0,
            velocity: 4.0,
            point_sprites: true,
        }
    }
}
impl Weather {
    /// `INI::parseWeatherDefinition`: every `Weather` block (Weather.ini, then the
    /// map.ini override) sets the fields it names.
    pub fn parse(catalog: &Catalog) -> Self {
        let mut w = Self::default();
        for e in catalog.of_kind("Weather").flat_map(|b| &b.fields) {
            let real = || crate::particles::reals(&e.value).first().copied();
            let flag = || match &e.value {
                Value::Bool(b) => Some(*b),
                _ => None,
            };
            match e.token.as_str() {
                "SnowTexture" => {
                    if let Some(t) = crate::particles::tokens(&e.value).first() {
                        w.texture = t.clone();
                    }
                }
                "SnowFrequencyScaleX" => w.frequency[0] = real().unwrap_or(w.frequency[0]),
                "SnowFrequencyScaleY" => w.frequency[1] = real().unwrap_or(w.frequency[1]),
                "SnowAmplitude" => w.amplitude = real().unwrap_or(w.amplitude),
                "SnowPointSize" => w.point_size = real().unwrap_or(w.point_size),
                "SnowMaxPointSize" => w.max_point_size = real().unwrap_or(w.max_point_size),
                "SnowMinPointSize" => w.min_point_size = real().unwrap_or(w.min_point_size),
                "SnowQuadSize" => w.quad_size = real().unwrap_or(w.quad_size),
                "SnowBoxDimensions" => w.box_dimensions = real().unwrap_or(w.box_dimensions),
                "SnowBoxDensity" => w.density = real().unwrap_or(w.density),
                "SnowVelocity" => w.velocity = real().unwrap_or(w.velocity),
                "SnowPointSprites" => w.point_sprites = flag().unwrap_or(w.point_sprites),
                "SnowEnabled" => w.enabled = flag().unwrap_or(w.enabled),
                _ => {}
            }
        }
        w
    }
}

/// The weather and `m_startingHeights`.
#[derive(Debug, Clone, Default)]
pub struct Snow {
    pub weather: Weather,
    heights: Vec<f32>,
}
impl Snow {
    /// `SnowManager::updateIniSettings`: `rand() % (Int)SnowBoxDimensions` per table
    /// entry (the C library generator from its default seed).
    pub fn new(weather: Weather) -> Self {
        let modulus = weather.box_dimensions as i32;
        let mut seed: u32 = 1;
        let heights = (0..NOISE * NOISE)
            .map(|_| {
                seed = seed.wrapping_mul(214_013).wrapping_add(2_531_011);
                let r = ((seed >> 16) & 0x7fff) as i32;
                if modulus > 0 {
                    (r % modulus) as f32
                } else {
                    0.0
                }
            })
            .collect();
        Self { weather, heights }
    }
    /// The texture to load, when the map snows.
    pub fn texture(&self) -> Option<String> {
        self.weather
            .enabled
            .then(|| self.weather.texture.to_ascii_lowercase())
    }
    /// `W3DSnowManager::render` after `frames` drawn client frames (`update` adds the
    /// frame time and wraps it at the box's fall time). Positions are game space.
    pub fn flakes(&self, frames: u32, camera: [f32; 3], mut each: impl FnMut([f32; 3], i32, i32)) {
        let w = &self.weather;
        if !w.enabled || self.heights.is_empty() {
            return;
        }
        let spacing = 1.0 / w.density;
        let period = w.box_dimensions / w.velocity;
        if !(spacing.is_finite() && spacing > 0.0 && period.is_finite() && period > 0.0) {
            return;
        }
        let time = (frames as f32 * FRAME_SECONDS) % period;
        let half = (w.box_dimensions / spacing * 0.5).floor() as i32;
        let center = [camera[0], camera[1]].map(|v| (v / spacing).floor() as i32);
        let ceiling = camera[2] + w.box_dimensions / 2.0;
        let traveled = time * w.velocity + camera[2] % w.box_dimensions;
        let wrap = |v: i32| (v.wrapping_add(MAXIMUM_CAMERA_DISTANCE) & (NOISE as i32 - 1)) as usize;
        for y in center[1] - half..center[1] + half {
            for x in center[0] - half..center[0] + half {
                let start = self.heights[wrap(x) + wrap(y) * NOISE];
                let h0 = ceiling - (traveled + start) % w.box_dimensions;
                each([x as f32 * spacing, y as f32 * spacing, h0], x, y);
            }
        }
    }
    /// The flakes' camera-facing squares, one alpha-blended batch, culled to the
    /// view (the original culls sub-boxes of emitters against the frustum).
    pub fn geometry(
        &self,
        frames: u32,
        camera: &crate::camera::Camera,
        vertices: &mut Vec<Vertex>,
        batches: &mut Vec<Batch>,
    ) {
        let Some(texture) = self.texture() else {
            return;
        };
        let w = &self.weather;
        let [eye, right, up] = camera.basis();
        let [_, _, _, forward, projection] = camera.vectors();
        let view = |p: [f32; 3]| [p[0], p[2], p[1]];
        let game_eye = [eye[0], eye[2], eye[1]];
        let pixels = camera.view_pixels();
        let start = vertices.len() as u32;
        // vertex_offsets (top left, bottom left, bottom right, top right) and their UVs.
        const CORNERS: [([f32; 2], [f32; 2]); 4] = [
            ([-0.5, 0.5], [0.0, 0.0]),
            ([-0.5, -0.5], [0.0, 1.0]),
            ([0.5, -0.5], [1.0, 1.0]),
            ([0.5, 0.5], [1.0, 0.0]),
        ];
        let sway = |h0: f32, x: i32, y: i32| {
            [
                w.amplitude * (h0 * w.frequency[0] + x as f32).sin(),
                w.amplitude * (h0 * w.frequency[1] + y as f32).sin(),
            ]
        };
        self.flakes(frames, game_eye, |mut p, x, y| {
            let [sx, sy] = sway(p[2], x, y);
            let (center, size) = if w.point_sprites {
                p[0] += sx;
                p[1] += sy;
                let center = view(p);
                let d: [f32; 3] = std::array::from_fn(|i| center[i] - eye[i]);
                let depth = d[0] * forward[0] + d[1] * forward[1] + d[2] * forward[2];
                let distance = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
                if depth <= 0.0 || distance <= 0.0 {
                    return;
                }
                // D3D point scaling with A = B = 0 and C = 1, in view pixels, then
                // back to the world width that covers them at this depth.
                let screen = (pixels * w.point_size / distance)
                    .clamp(w.min_point_size, w.max_point_size.max(w.min_point_size));
                (center, screen * 2.0 * depth / (projection[1] * pixels))
            } else {
                // renderAsQuads sways the view-space center.
                let base = view(p);
                let center = std::array::from_fn(|i| base[i] + right[i] * sx + up[i] * sy);
                (center, w.quad_size)
            };
            if size <= 0.0 || !camera.sees(center, size) {
                return;
            }
            let corner = |i: usize| {
                let ([ox, oy], uv) = CORNERS[i];
                Vertex {
                    position: std::array::from_fn(|k| {
                        center[k] + right[k] * ox * size + up[k] * oy * size
                    }),
                    uv,
                    color: [1.0; 4],
                }
            };
            // The index buffer's triangles (3, 0, 2) and (2, 0, 1).
            vertices.extend([3, 0, 2, 2, 0, 1].map(corner));
        });
        let end = vertices.len() as u32;
        if end > start {
            batches.push(Batch {
                texture,
                shader: Shader::Alpha,
                always: false,
                range: start..end,
                smudge: false,
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Source-derived SnowManager: a flake falls SnowVelocity a second from the
    /// ceiling half a box above the camera and wraps within the box; the start table
    /// repeats every 64 emitters.
    #[test]
    fn flakes_fall_from_the_ceiling_and_wrap_in_the_box() {
        let weather = Weather {
            enabled: true,
            box_dimensions: 100.0,
            density: 1.0,
            velocity: 4.0,
            ..Default::default()
        };
        let snow = Snow::new(weather);
        assert!(snow.heights.iter().all(|&h| (0.0..100.0).contains(&h)));
        // MSVC rand() from seed 1 starts 41, 18467, 6334.
        assert_eq!(&snow.heights[..3], &[41.0, 67.0, 34.0]);
        let at = |frames: u32| {
            let mut found = None;
            snow.flakes(frames, [10.5, 20.5, 0.0], |p, x, y| {
                if (x, y) == (10, 20) {
                    found = Some(p);
                }
            });
            found.unwrap()
        };
        // MODPOW2(x + MAXIMUM_CAMERA_DISTANCE, 64): 100000 is not a multiple of 64.
        let index = |x: i32, y: i32| ((x + 100_000) % 64 + (y + 100_000) % 64 * 64) as usize;
        let start = snow.heights[index(10, 20)];
        assert_eq!(at(0), [10.0, 20.0, 50.0 - start]);
        // 30 frames of 33 ms: 0.99 s at 4 a second.
        let fallen = at(0)[2] - at(30)[2];
        assert!((fallen - 3.96).abs() < 1e-3, "{fallen}");
        let mut count = 0;
        snow.flakes(0, [0.0; 3], |p, x, y| {
            count += 1;
            assert!(p[2] <= 50.0 && p[2] > -50.0);
            let wrapped = snow.heights[index(x, y)];
            assert_eq!(p[2], 50.0 - wrapped);
        });
        assert_eq!(count, 100 * 100);
    }

    /// Local integration: Weather.ini leaves the weather off; md_usa03's map.ini
    /// turns on its snow and Winding River's its rain.
    #[test]
    fn stock_map_ini_turns_on_the_weather() {
        let Some(install) = rgenerals_assets::install::local() else {
            return;
        };
        let mut session = rgenerals_scenario::Session::default();
        let vfs = session.mount(&install).unwrap();
        let catalog = Catalog::load(vfs).unwrap();
        assert!(!Weather::parse(&catalog).enabled);
        let mut usa03 = Catalog::load(vfs).unwrap();
        usa03
            .load_map_overrides(vfs, "maps/md_usa03/md_usa03.map")
            .unwrap();
        let snow = Weather::parse(&usa03);
        assert!(snow.enabled);
        assert_eq!(snow.texture, "ExSnowFlake1.tga");
        assert_eq!(snow.box_dimensions, 100.0);
        let mut river = Catalog::load(vfs).unwrap();
        river
            .load_map_overrides(vfs, "maps/winding river/winding river.map")
            .unwrap();
        let rain = Weather::parse(&river);
        assert!(rain.enabled);
        assert_eq!(rain.texture, "EXRainDrop.tga");
    }
}
