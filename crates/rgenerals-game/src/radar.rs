//! `W3DRadar`: the terrain image built once per map, the radar's draw positions and its
//! pixel to world translation. Read-only presentation; no simulation state.
use rgenerals_assets::map::{LoadedMap, XY_SCALE};

/// `RADAR_CELL_WIDTH`/`RADAR_CELL_HEIGHT`.
pub const CELLS: i32 = 128;
/// The atlas name of the terrain image.
pub const IMAGE: &str = "rgenerals:radar";
pub struct Radar {
    /// `m_mapExtent` width and height (its low corner is the origin).
    pub size: [f32; 2],
    pub terrain_average_z: f32,
    /// The terrain texture, `CELLS` square, upright (radar y 0 is the bottom row).
    pub rgba: Vec<u8>,
}
/// `W3DRadar::interpolateColorForHeight`: W3DRadar passes the terrain average as `hi`
/// and the map's highest Z as `mid`, so land only darkens toward the lowest Z.
fn interpolate(color: [f32; 3], height: f32, mut hi: f32, mid: f32, mut lo: f32) -> [f32; 3] {
    if hi == mid {
        hi = mid + 0.1;
    }
    if mid == lo {
        lo = mid - 0.1;
    }
    if hi == lo {
        hi = lo + 0.2;
    }
    let (t, target) = if height >= mid {
        (
            (height - mid) / (hi - mid),
            color.map(|c| c + (1.0 - c) * 0.95),
        )
    } else {
        ((mid - height) / (mid - lo), color.map(|c| c - c * 0.60))
    };
    std::array::from_fn(|i| (color[i] + (target[i] - color[i]) * t).clamp(0.0, 1.0))
}
/// `RADAR_QUEUE_TERRAIN_REFRESH_DELAY`: three seconds of logic frames.
pub const REFRESH_DELAY: u32 = 90;
/// The working terrain bridges (TerrainLogic order) with their radar colors:
/// `buildTerrainTexture`'s findBridgeAt whose bridge object is not rubble. Road
/// bridges always work (their GenericBridge objects are immortal).
pub fn working_bridges(
    core: &rgenerals_sim::objects::World,
    radar: &[([i32; 3], bool)],
) -> Vec<(rgenerals_sim::bridge::Bridge, [f32; 3])> {
    let Some(terrain) = core.terrain() else {
        return vec![];
    };
    terrain
        .bridges()
        .iter()
        .zip(core.working_bridges())
        .enumerate()
        .filter(|(k, (_, working))| *working || radar.get(*k).is_some_and(|r| r.1))
        .map(|(k, (b, _))| {
            let c = radar.get(k).map_or([255; 3], |r| r.0);
            (b.clone(), c.map(|v| v as f32 / 255.0))
        })
        .collect()
}
impl Radar {
    /// `Radar::newMap` and `W3DRadar::buildTerrainTexture`. `live` is the logic's
    /// water after script height changes (`refreshTerrain`); `bridges` the working
    /// bridges with their colors ([working_bridges]).
    pub fn new(
        map: &LoadedMap,
        active_boundary: usize,
        water_color: [i32; 3],
        live: Option<&rgenerals_sim::pathfinding::Water>,
        bridges: &[(rgenerals_sim::bridge::Bridge, [f32; 3])],
    ) -> Result<Self, String> {
        let mut grid = rgenerals_scenario::pathfinding::from_map(&map.terrain, active_boundary)
            .map_err(|e| e.to_string())?;
        if let Some(water) = live {
            let terrain = grid.terrain().clone();
            grid = rgenerals_sim::pathfinding::GroundGrid::new(terrain, water.clone())?;
        }
        let extent = grid.terrain().info().extent;
        let size = [extent.hi[0] - extent.lo[0], extent.hi[1] - extent.lo[1]];
        let sample = [size[0] / CELLS as f32, size[1] / CELLS as f32];
        let water = |x: f32, y: f32| grid.water_sample(x, y);
        // newMap: every second cell, land and water averaged apart.
        let (mut sum, mut samples) = (0.0, 0);
        let mut y = 0.0;
        for _ in (0..CELLS).step_by(2) {
            let mut x = 0.0;
            for _ in (0..CELLS).step_by(2) {
                let s = water(x, y)?;
                if !s.underwater {
                    sum += s.terrain_height;
                    samples += 1;
                }
                x += 2.0 * sample[0];
            }
            y += 2.0 * sample[1];
        }
        let terrain_average_z = sum / samples.max(1) as f32;
        let terrain = &map.terrain;
        let indices = terrain.blend.as_ref().map(|b| b.indices.as_slice());
        let colors = map
            .terrain_texture
            .as_ref()
            .map(|t| t.tile_colors.as_slice());
        // WorldHeightMap::getTerrainColorAt: the one-pixel mip of the cell's source tile.
        let tile_color = |x: f32, y: f32| -> [f32; 3] {
            let (Some(indices), Some(colors)) = (indices, colors) else {
                return [0.0; 3];
            };
            let ix = ((x / XY_SCALE).floor() as i64 + i64::from(terrain.border))
                .clamp(0, i64::from(terrain.width) - 1);
            let iy = ((y / XY_SCALE).floor() as i64 + i64::from(terrain.border))
                .clamp(0, i64::from(terrain.height) - 1);
            let tile = indices[(iy * i64::from(terrain.width) + ix) as usize] as usize >> 2;
            colors
                .get(tile)
                .map_or([0.0; 3], |c| c.map(|v| f32::from(v) / 255.0))
        };
        let water_color = water_color.map(|c| c as f32 / 255.0);
        let world = |x: i32, y: i32| {
            let clamp = |v: i32| v.clamp(0, CELLS - 1) as f32;
            [clamp(x) * sample[0], clamp(y) * sample[1]]
        };
        let mut rgba = vec![0; (CELLS * CELLS * 4) as usize];
        for y in 0..CELLS {
            for x in 0..CELLS {
                let [wx, wy] = world(x, y);
                let at = (((CELLS - 1 - y) * CELLS + x) * 4) as usize;
                rgba[at + 3] = 255;
                // findBridgeAt walks from the last added bridge. A working bridge
                // colors every sample with its RadarColor at the deck's average corner
                // height, so the average is that color.
                if let Some((b, color)) = bridges.iter().rev().find(|(b, _)| b.contains([wx, wy])) {
                    let i = &b.info;
                    let z = (i.from_left[2] + i.from_right[2] + i.to_left[2] + i.to_right[2]) / 4.0;
                    let color =
                        interpolate(*color, z, terrain_average_z, extent.hi[2], extent.lo[2]);
                    for c in 0..3 {
                        rgba[at + c] = (color[c] * 255.0) as u8;
                    }
                    continue;
                }
                let center = water(wx, wy)?;
                let (mut total, mut count) = ([0.0f32; 3], 0);
                for j in (y - 1).max(0)..=(y + 1).min(CELLS - 1) {
                    for i in (x - 1).max(0)..=(x + 1).min(CELLS - 1) {
                        let [sx, sy] = world(i, j);
                        let s = water(sx, sy)?;
                        let color = if center.underwater {
                            if !s.underwater {
                                continue;
                            }
                            let z = center.water_height.unwrap_or(0.0);
                            interpolate(water_color, s.terrain_height, z, z, extent.lo[2])
                        } else {
                            interpolate(
                                tile_color(sx, sy),
                                s.terrain_height,
                                terrain_average_z,
                                extent.hi[2],
                                extent.lo[2],
                            )
                        };
                        for c in 0..3 {
                            total[c] += color[c];
                        }
                        count += 1;
                    }
                }
                for c in 0..3 {
                    rgba[at + c] = (total[c] / count.max(1) as f32 * 255.0) as u8;
                }
            }
        }
        Ok(Self {
            size,
            terrain_average_z,
            rgba,
        })
    }
    /// `Radar::findDrawPositions`: the map-aspect image's upper left and lower right.
    pub fn draw_positions(&self, [x, y, w, h]: [i32; 4]) -> ([i32; 2], [i32; 2]) {
        let ratio = [self.size[0] / w as f32, self.size[1] / h as f32];
        let (ul, lr) = if ratio[0] >= ratio[1] {
            let height = self.size[1] / ratio[0];
            let top = ((h as f32 - height) / 2.0) as i32;
            ([0, top], [(self.size[0] / ratio[0]) as i32, h - top])
        } else {
            let width = self.size[0] / ratio[1];
            let left = ((w as f32 - width) / 2.0) as i32;
            ([left, 0], [w - left, (self.size[1] / ratio[1]) as i32])
        };
        ([ul[0] + x, ul[1] + y], [lr[0] + x, lr[1] + y])
    }
    /// Whether long maps draw bars above and below (else left and right).
    pub fn wide(&self, [_, _, w, h]: [i32; 4]) -> bool {
        self.size[0] / w as f32 >= self.size[1] / h as f32
    }
    /// `Radar::worldToRadar`.
    pub fn world_to_radar(&self, [x, y]: [f32; 2]) -> [i32; 2] {
        [
            ((x / (self.size[0] / CELLS as f32)) as i32).clamp(0, CELLS - 1),
            ((y / (self.size[1] / CELLS as f32)) as i32).clamp(0, CELLS - 1),
        ]
    }
    /// `Radar::localPixelToRadar` then `radarToWorld2D`, for a pixel relative to the
    /// whole LeftHUD window of size `size`.
    pub fn local_pixel_to_world(&self, [px, py]: [i32; 2], size: [i32; 2]) -> Option<[f32; 2]> {
        let (ul, lr) = self.draw_positions([0, 0, size[0], size[1]]);
        if px < ul[0] || px > lr[0] || py < ul[1] || py > lr[1] {
            return None;
        }
        let (sw, sh) = (lr[0] - ul[0], lr[1] - ul[1]);
        let (rx, ry) = if sw >= sh {
            let ry = ((py - ul[1]) as f32 / sh as f32 * size[1] as f32) as i32;
            ((px - ul[0]) * CELLS / sw, (size[1] - ry) * CELLS / size[1])
        } else {
            let rx = ((px - ul[0]) as f32 / sw as f32 * size[0] as f32) as i32;
            (rx * CELLS / size[0], (size[1] - py) * CELLS / size[1])
        };
        let clamp = |v: i32| v.clamp(0, CELLS - 1) as f32;
        Some([
            clamp(rx) * self.size[0] / CELLS as f32,
            clamp(ry) * self.size[1] / CELLS as f32,
        ])
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn land_darkens_toward_the_lowest_point() {
        let color = [0.5, 0.4, 0.2];
        assert_eq!(super::interpolate(color, 100.0, 40.0, 100.0, 0.0), color);
        let low = super::interpolate(color, 0.0, 40.0, 100.0, 0.0);
        assert!((low[0] - 0.2).abs() < 1e-6, "{low:?}");
        // Flat maps: hi == mid moves hi up, so the top is unchanged.
        assert_eq!(super::interpolate(color, 5.0, 5.0, 5.0, 5.0), color);
    }
    #[test]
    fn long_maps_keep_their_aspect_inside_the_radar() {
        let radar = super::Radar {
            size: [2000.0, 1000.0],
            terrain_average_z: 0.0,
            rgba: vec![],
        };
        let area = [10, 20, 200, 160];
        assert!(radar.wide(area));
        assert_eq!(radar.draw_positions(area), ([10, 50], [210, 150]));
        assert_eq!(radar.world_to_radar([1999.0, -5.0]), [127, 0]);
        // The window center looks at the map center; outside the image there is none.
        let center = radar.local_pixel_to_world([100, 80], [200, 160]).unwrap();
        assert_eq!(center, [1000.0, 500.0]);
        assert_eq!(radar.local_pixel_to_world([100, 10], [200, 160]), None);
    }
    /// Local integration: Winding River's KandaharBridge is a working bridge, so
    /// W3DRadar paints it in Roads.ini's RadarColor at its deck height, where the
    /// image without it shows the river's water.
    #[test]
    fn stock_working_bridge_takes_its_radar_color() {
        let Some(install) = rgenerals_assets::install::local() else {
            return;
        };
        let mut session = rgenerals_scenario::Session::default();
        let vfs = session.mount(&install).unwrap();
        let map = "maps/winding river/winding river.map";
        let prepared = rgenerals_scenario::load_value(
            vfs,
            serde_json::json!({
                "schema_version": 2, "rules": rgenerals_sim::RULES, "seed": 1, "tick_limit": 1,
                "terrain": {"map": map, "active_boundary": 0},
                "objects": [], "messages": [], "map_objects": true,
                "construction": {"players": [{"player": 1, "money": 0}], "shroud_disabled": true},
            }),
        )
        .unwrap();
        let core = prepared.initial.core();
        let bridges = super::working_bridges(core, &prepared.control_bar.radar_bridges);
        assert!(!bridges.is_empty());
        let at = [2060.0, 485.0];
        let (bridge, color) = bridges.iter().find(|(b, _)| b.contains(at)).unwrap();
        // KandaharBridge's RadarColor.
        assert_eq!(color.map(|c| (c * 255.0).round() as i32), [192, 192, 192]);
        let loaded = rgenerals_assets::map::load(vfs, map).unwrap();
        let radar = super::Radar::new(&loaded, 0, [140, 140, 255], None, &bridges).unwrap();
        let plain = super::Radar::new(&loaded, 0, [140, 140, 255], None, &[]).unwrap();
        let [x, y] = radar.world_to_radar(at);
        let pixel = |r: &super::Radar| {
            let i = (((super::CELLS - 1 - y) * super::CELLS + x) * 4) as usize;
            [r.rgba[i], r.rgba[i + 1], r.rgba[i + 2]]
        };
        // The bridge's own deck: the sample point lies on it.
        let [wx, wy] = [
            x as f32 * radar.size[0] / super::CELLS as f32,
            y as f32 * radar.size[1] / super::CELLS as f32,
        ];
        assert!(bridge.contains([wx, wy]));
        let i = &bridge.info;
        let z = (i.from_left[2] + i.from_right[2] + i.to_left[2] + i.to_right[2]) / 4.0;
        let terrain = core.terrain().unwrap().info().extent;
        let expected = super::interpolate(
            *color,
            z,
            radar.terrain_average_z,
            terrain.hi[2],
            terrain.lo[2],
        )
        .map(|c| (c * 255.0) as u8);
        assert_eq!(pixel(&radar), expected);
        assert_ne!(pixel(&plain), expected);
    }
}
