//! Terrain scorch marks: `TerrainScorchFXNugget` and `BaseHeightMapRenderObjClass`'s
//! `addScorch`/`updateScorches`/`drawScorches`, drawn with `ScorchTextureClass`.
use rgenerals_assets::map::{HEIGHT_SCALE, HeightMap, XY_SCALE};

/// `ScorchTextureClass`'s hard-coded texture.
pub const TEXTURE: &str = "EXScorch01.tga";
/// `MAX_SCORCH_MARKS`, `MAX_SCORCH_VERTEX` and `MAX_SCORCH_INDEX`.
pub const MAX_MARKS: usize = 500;
pub const MAX_VERTICES: usize = 8194;
pub const MAX_INDICES: usize = 6 * 8194;
/// `SCORCH_MARKS_IN_TEXTURE` and `SCORCH_PER_ROW`.
const IN_TEXTURE: i32 = 9;
const PER_ROW: i32 = 3;

/// `TerrainScorchFXNugget`: Type (SCORCH_1..4 = 0..3, SHADOW_SCORCH = 4, RANDOM = -1)
/// and Radius.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Nugget {
    pub kind: i32,
    pub radius: f32,
}
impl Nugget {
    pub fn parse(fields: &[rgenerals_assets::data::Entry]) -> Self {
        let mut n = Nugget {
            kind: -1,
            radius: 0.0,
        };
        for e in fields {
            match e.token.as_str() {
                "Type" => {
                    let t = crate::particles::tokens(&e.value);
                    n.kind = match t.first().map(|s| s.to_ascii_uppercase()).as_deref() {
                        Some("SCORCH_1") => 0,
                        Some("SCORCH_2") => 1,
                        Some("SCORCH_3") => 2,
                        Some("SCORCH_4") => 3,
                        Some("SHADOW_SCORCH") => 4,
                        _ => -1,
                    }
                }
                "Radius" => {
                    n.radius = crate::particles::reals(&e.value)
                        .first()
                        .copied()
                        .unwrap_or(0.0)
                }
                _ => {}
            }
        }
        n
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Mark {
    pub location: [f32; 3],
    pub radius: f32,
    pub kind: i32,
}

/// The terrain's scorch list; `revision` changes whenever the buffer must rebuild.
#[derive(Debug, Default)]
pub struct Scorches {
    pub marks: Vec<Mark>,
    pub revision: u32,
}
impl Scorches {
    /// `BaseHeightMapRenderObjClass::addScorch`.
    pub fn add(&mut self, location: [f32; 3], radius: f32, kind: i32) {
        if self.marks.len() >= MAX_MARKS {
            self.marks.remove(0);
        }
        let limit = radius / 4.0;
        if self.marks.iter().any(|m| {
            (location[0] - m.location[0]).abs() < limit
                && (location[1] - m.location[1]).abs() < limit
                && (radius - m.radius).abs() < limit
                && m.kind == kind
        }) {
            return; // "basically a duplicate."
        }
        self.marks.push(Mark {
            location,
            radius,
            kind,
        });
        self.revision = self.revision.wrapping_add(1);
    }
    pub fn clear(&mut self) {
        self.marks.clear();
        self.revision = self.revision.wrapping_add(1);
    }
}

/// One scorch vertex: game-space position and texture coordinate.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Vertex {
    pub position: [f32; 3],
    pub uv: [f32; 2],
}

/// `getFlipState(x, y)` over the load-time table of grid cells (`atlas.cell_flips`);
/// samples outside the table read false.
pub fn flipped(flips: &[bool], width: i32, x: i32, y: i32) -> bool {
    x >= 0 && y >= 0 && x < width - 1 && flips.get((y * (width - 1) + x) as usize) == Some(&true)
}
/// One grid cell's triangles from vertex `v` in rows of `row`: flipped cells share
/// corners 1 and 3, as `updateScorches` and the decal shadow batch write them.
pub fn quad(v: u32, row: u32, flip: bool) -> [u32; 6] {
    if flip {
        [v + 1, v + row, v, v + 1, v + 1 + row, v + row]
    } else {
        [v, v + 1 + row, v + row, v, v + 1, v + 1 + row]
    }
}

/// `updateScorches`: newest mark first, a vertex on every height sample from
/// floor((x - r) / 10) to ceil((x + r) / 10) + 1 (exclusive, within the map's border),
/// floated MAP_HEIGHT_SCALE / 10 above the clipped height, with the mark's cell of
/// the 3x3 sheet spaced 1.5 apart. Each cell splits on its `getFlipState` diagonal:
/// `flips` is the terrain's load-time table (`getTerrainTexture` fills it from
/// `getAlphaUVData`), one per grid cell; cells outside it stay unflipped. The build
/// stops at the buffer limits.
pub fn mesh(marks: &[Mark], map: &HeightMap, flips: &[bool]) -> (Vec<Vertex>, Vec<u32>) {
    let (mut vertices, mut indices) = (vec![], vec![]);
    let border = map.border as i32;
    let (w, h) = (map.width as i32, map.height as i32);
    let clip_height = |x: i32, y: i32| {
        let (x, y) = (x.clamp(0, w - 1), y.clamp(0, h - 1));
        f32::from(map.samples[(y * w + x) as usize]) * HEIGHT_SCALE
    };
    for m in marks.iter().rev() {
        let (r, loc) = (m.radius, m.location);
        let kind = if (0..IN_TEXTURE).contains(&m.kind) {
            m.kind
        } else {
            0
        };
        let min_x = (((loc[0] - r) / XY_SCALE).floor() as i32).max(-border);
        let min_y = (((loc[1] - r) / XY_SCALE).floor() as i32).max(-border);
        let max_x = (((loc[0] + r) / XY_SCALE).ceil() as i32 + 1).min(w - border);
        let max_y = (((loc[1] + r) / XY_SCALE).ceil() as i32 + 1).min(h - border);
        let start = vertices.len() as u32;
        let u_offset = (kind % PER_ROW) as f32 * 1.5;
        let v_offset = (kind / PER_ROW) as f32 * 1.5;
        for j in min_y..max_y {
            for i in min_x..max_x {
                if vertices.len() >= MAX_VERTICES {
                    return (vertices, indices);
                }
                let (x, y) = (i as f32 * XY_SCALE, j as f32 * XY_SCALE);
                vertices.push(Vertex {
                    position: [
                        x,
                        y,
                        HEIGHT_SCALE / 10.0 + clip_height(i + border, j + border),
                    ],
                    uv: [
                        (u_offset + 0.5 + (x - loc[0]) / (2.0 * r)) / (PER_ROW + 1) as f32,
                        (v_offset + 0.5 + (y - loc[1]) / (2.0 * r)) / (PER_ROW + 1) as f32,
                    ],
                });
            }
        }
        let row = (max_x - min_x).max(0) as u32;
        for j in 0..(max_y - min_y - 1).max(0) as u32 {
            for i in 0..row.saturating_sub(1) {
                if indices.len() + 6 > MAX_INDICES {
                    return (vertices, indices);
                }
                let flip = flipped(
                    flips,
                    w,
                    i as i32 + min_x + border,
                    j as i32 + min_y + border,
                );
                indices.extend(quad(start + j * row + i, row, flip));
            }
        }
    }
    (vertices, indices)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn flat(width: u32, height: u32, border: u32, sample: u8) -> HeightMap {
        HeightMap {
            width,
            height,
            border,
            boundaries: vec![],
            samples: vec![sample; (width * height) as usize],
            blend: None,
            polygons: None,
            world: Default::default(),
        }
    }

    /// Source-derived updateScorches: a cell flagged in the `getFlipState` table
    /// splits (v+1, v+row, v), (v+1, v+1+row, v+row), sharing corners 1 and 3;
    /// cells past the table stay unflipped.
    #[test]
    fn scorch_cells_follow_the_terrain_flip_table() {
        let map = flat(40, 40, 2, 16);
        let mark = [Mark {
            location: [100.0, 100.0, 0.0],
            radius: 15.0,
            kind: 2,
        }];
        // The first scorch cell is sample (8 + 2, 8 + 2); rows hold 5 samples.
        let mut flips = vec![false; 39 * 39];
        flips[10 * 39 + 10] = true;
        let (_, i) = mesh(&mark, &map, &flips);
        assert_eq!(i[..6], [1, 5, 0, 1, 6, 5]);
        assert_eq!(i[6..12], [1, 7, 6, 1, 2, 7]);
        let (_, i) = mesh(&mark, &map, &flips[..10 * 39 + 10]);
        assert_eq!(i[..6], [0, 6, 5, 0, 1, 6]);
    }

    /// Local integration: on Tournament Desert a scorch over a cliff-stretched,
    /// flipped cell shares the terrain's 1–3 diagonal.
    #[test]
    fn stock_scorch_follows_a_cliff_cell_diagonal() {
        use rgenerals_assets::map::tiles;
        let Some(install) = rgenerals_assets::install::local() else {
            return;
        };
        let mut session = rgenerals_scenario::Session::default();
        let vfs = session.mount(&install).unwrap();
        let map = rgenerals_assets::map::load(vfs, "maps/tournament desert/tournament desert.map")
            .unwrap();
        let atlas = map.terrain_texture.as_ref().unwrap();
        let (t, blend) = (&map.terrain, map.terrain.blend.as_ref().unwrap());
        let (w, b) = (t.width as usize, t.border as usize);
        let cell = (0..atlas.cell_flips.len())
            .find(|&cell| {
                let (x, y) = (cell % (w - 1), cell / (w - 1));
                let tile = blend.indices[y * w + x];
                let plain = tiles::uv(
                    tile,
                    blend.positions[tile as usize >> 2],
                    blend.atlas_height,
                    false,
                );
                atlas.cell_flips[cell] && atlas.cell_uvs[cell] != plain && x >= b && y >= b
            })
            .expect("a flipped cliff cell");
        let (x, y) = ((cell % (w - 1) - b) as f32, (cell / (w - 1) - b) as f32);
        let mark = [Mark {
            location: [x * 10.0 + 5.0, y * 10.0 + 5.0, 0.0],
            radius: 5.0,
            kind: 0,
        }];
        let (v, i) = mesh(&mark, t, &atlas.cell_flips);
        assert_eq!(v[0].position[..2], [x * 10.0, y * 10.0]);
        assert_eq!(v.len(), 4, "one cell: two samples per row");
        assert_eq!(i[..6], [1, 2, 0, 1, 3, 2]);
        let (_, i) = mesh(&mark, t, &[]);
        assert_eq!(i[..6], [0, 3, 2, 0, 1, 3]);
    }

    /// Source-derived addScorch: a mark within a quarter radius of an existing one
    /// of the same type and size is dropped; past 500 the oldest goes.
    #[test]
    fn scorches_drop_near_duplicates_and_keep_the_newest_500() {
        let mut s = Scorches::default();
        s.add([100.0, 100.0, 0.0], 15.0, 2);
        s.add([103.0, 102.0, 0.0], 16.0, 2);
        assert_eq!(s.marks.len(), 1);
        s.add([103.0, 102.0, 0.0], 16.0, 1);
        s.add([104.0, 100.0, 0.0], 15.0, 2);
        assert_eq!(s.marks.len(), 3, "other type, or 4 units off at radius 15");
        for i in 0..MAX_MARKS {
            s.add([i as f32 * 100.0, 0.0, 0.0], 15.0, 0);
        }
        assert_eq!(s.marks.len(), MAX_MARKS);
        assert_eq!(s.marks[0].location[0], 0.0, "the three oldest dropped");
    }

    /// Source-derived updateScorches: a Radius-15 mark at (100, 100) covers samples
    /// 8..12 (ceil + 1, exclusive) on both axes, floats 1/16 above the ground, and maps
    /// the mark's 1.5-spaced cell of the 4x4-unit sheet; SCORCH_3 sits in the third
    /// column of the first row.
    #[test]
    fn scorch_mesh_covers_the_sampled_grid_with_sheet_cell_uvs() {
        let map = flat(40, 40, 2, 16);
        let (v, i) = mesh(
            &[Mark {
                location: [100.0, 100.0, 0.0],
                radius: 15.0,
                kind: 2,
            }],
            &map,
            &[],
        );
        assert_eq!(v.len(), 5 * 5);
        assert_eq!(i.len(), 4 * 4 * 6);
        assert_eq!(v[0].position, [80.0, 80.0, 10.0 + 0.0625]);
        assert_eq!(v[24].position[..2], [120.0, 120.0]);
        let center = v[2 * 5 + 2];
        assert_eq!(center.position[..2], [100.0, 100.0]);
        assert!((center.uv[0] - (3.0 + 0.5) / 4.0).abs() < 1e-6);
        assert!((center.uv[1] - 0.5 / 4.0).abs() < 1e-6);
        // The unflipped split: (i, i+1+row, i+row), (i, i+1, i+1+row).
        assert_eq!(i[..6], [0, 6, 5, 0, 1, 6]);
        // Out-of-range types use the first cell; newest marks build first.
        let (v, _) = mesh(
            &[
                Mark {
                    location: [100.0, 100.0, 0.0],
                    radius: 15.0,
                    kind: 12,
                },
                Mark {
                    location: [200.0, 200.0, 0.0],
                    radius: 15.0,
                    kind: 0,
                },
            ],
            &map,
            &[],
        );
        assert_eq!(v[0].position[..2], [180.0, 180.0]);
        assert!((v[25 + 12].uv[0] - 0.5 / 4.0).abs() < 1e-6);
    }

    /// Source-derived: marks clip to the drawn border and the build stops at the
    /// original vertex buffer size.
    #[test]
    fn scorch_mesh_clips_to_the_border_and_buffer_limits() {
        let map = flat(20, 20, 2, 0);
        let (v, _) = mesh(
            &[Mark {
                location: [0.0, 0.0, 0.0],
                radius: 50.0,
                kind: 0,
            }],
            &map,
            &[],
        );
        // -2 .. min(ceil(5) + 1, 18) = 6 on each axis.
        assert_eq!(v.len(), 8 * 8);
        assert_eq!(v[0].position[..2], [-20.0, -20.0]);
        let big = flat(400, 400, 0, 0);
        let marks: Vec<Mark> = (0..20)
            .map(|k| Mark {
                location: [500.0 + k as f32 * 600.0, 1500.0, 0.0],
                radius: 250.0,
                kind: 3,
            })
            .collect();
        let (v, i) = mesh(&marks, &big, &[]);
        assert_eq!(v.len(), MAX_VERTICES);
        assert!(i.len() <= MAX_INDICES);
    }
}
