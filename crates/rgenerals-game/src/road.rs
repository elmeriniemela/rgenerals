//! Map roads: `W3DRoadBuffer` (addMapObjects, intersections, curves, joins and the
//! terrain-following quads) over `TerrainRoadCollection`'s Road definitions.
use rgenerals_assets::data::{Catalog, Value};
use rgenerals_assets::map::{HEIGHT_SCALE, HeightMap, XY_SCALE};
use std::f32::consts::PI;

type V2 = [f32; 2];
fn add(a: V2, b: V2) -> V2 {
    [a[0] + b[0], a[1] + b[1]]
}
fn sub(a: V2, b: V2) -> V2 {
    [a[0] - b[0], a[1] - b[1]]
}
fn mul(a: V2, s: f32) -> V2 {
    [a[0] * s, a[1] * s]
}
fn dot(a: V2, b: V2) -> f32 {
    a[0] * b[0] + a[1] * b[1]
}
fn cross(a: V2, b: V2) -> f32 {
    a[0] * b[1] - a[1] * b[0]
}
fn length(a: V2) -> f32 {
    dot(a, a).sqrt()
}
/// `Vector2::Normalize` (a zero vector stays zero).
fn normalize(a: V2) -> V2 {
    let l = length(a);
    if l > 0.0 { mul(a, 1.0 / l) } else { a }
}
/// `Vector2::Rotate`: counter-clockwise by `theta`.
fn rotate(a: V2, theta: f32) -> V2 {
    let (s, c) = theta.sin_cos();
    [a[0] * c - a[1] * s, a[0] * s + a[1] * c]
}
/// `xpSign`: -1 when `b` is right of `a`, 1 when left, 0 when parallel.
fn xp_sign(a: V2, b: V2) -> i32 {
    let x = cross(a, b);
    if x < 0.0 {
        -1
    } else if x > 0.0 {
        1
    } else {
        0
    }
}
/// `LineSegClass::Find_Intersection` for lines in the ground plane: the point on the
/// first (infinite) line closest to the second, unless they are parallel.
fn intersect(p0: V2, p1: V2, q0: V2, q1: V2) -> Option<V2> {
    let (dp, dq) = (normalize(sub(p1, p0)), normalize(sub(q1, q0)));
    let bottom = cross(dp, dq);
    if bottom == 0.0 {
        return None;
    }
    Some(add(p0, mul(dp, cross(sub(q0, p0), dq) / bottom)))
}

/// `DEFAULT_ROAD_SCALE`, `MIN_ROAD_SEGMENT`, `TEE_WIDTH_ADJUSTMENT` and the corner radii.
const DEFAULT_SCALE: f32 = 8.0;
const MIN_SEGMENT: f32 = 0.25;
const TEE_WIDTH: f32 = 1.03;
const CORNER_RADIUS: f32 = 1.5;
const TIGHT_CORNER_RADIUS: f32 = 0.5;
/// `MAX_SEG_VERTEX` and `MAX_SEG_INDEX`.
const SEG_VERTICES: usize = 500;
const SEG_INDICES: usize = 2000;
/// GameData's MaxRoadSegments, MaxRoadVertex, MaxRoadIndex and MaxRoadTypes.
pub const MAX_SEGMENTS: usize = 4000;
pub const MAX_VERTICES: usize = 3000;
pub const MAX_INDICES: usize = 5000;
pub const MAX_TYPES: usize = 100;
/// MapObject road flags.
const ROAD_POINT1: i32 = 0x2;
const ROAD_POINT2: i32 = 0x4;
const ROAD_CORNER_ANGLED: i32 = 0x8;
const ROAD_CORNER_TIGHT: i32 = 0x40;
const ROAD_JOIN: i32 = 0x80;

/// One `TerrainRoadType` (`Road` block): its collection id, Texture, RoadWidth and
/// RoadWidthInTexture, defaulting from DefaultRoad.
#[derive(Debug, Clone, PartialEq)]
pub struct RoadType {
    pub name: String,
    pub id: i32,
    pub texture: String,
    pub width: f32,
    pub width_in_texture: f32,
}

/// `TerrainRoadCollection`'s roads: `newRoad` prepends, so `firstRoad` walks them
/// newest first, and the first MaxRoadTypes get a texture. The ids only need to be
/// distinct (the original also counts bridges); stock has no DefaultRoad, so missing
/// fields stay zero.
pub fn types(catalog: &Catalog) -> Vec<RoadType> {
    let mut roads: Vec<RoadType> = vec![];
    for (i, block) in catalog.of_kind("Road").enumerate() {
        let mut r = RoadType {
            name: block.name().to_owned(),
            id: i as i32 + 1,
            texture: String::new(),
            width: 0.0,
            width_in_texture: 0.0,
        };
        for e in &block.fields {
            let real = || {
                crate::particles::reals(&e.value)
                    .first()
                    .copied()
                    .unwrap_or(0.0)
            };
            match e.token.as_str() {
                "Texture" => {
                    r.texture = match &e.value {
                        Value::Str(s) => s.clone(),
                        v => crate::particles::tokens(v)
                            .first()
                            .cloned()
                            .unwrap_or_default(),
                    }
                }
                "RoadWidth" => r.width = real(),
                "RoadWidthInTexture" => r.width_in_texture = real(),
                _ => {}
            }
        }
        roads.insert(0, r);
    }
    roads.truncate(MAX_TYPES);
    roads
}

/// `TRoadPt`.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
struct Pt {
    loc: V2,
    top: V2,
    bottom: V2,
    count: i32,
    last: bool,
    multi: bool,
    angled: bool,
    join: bool,
}

/// `TCorner`, in loading order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Corner {
    Segment,
    Curve,
    Tee,
    FourWay,
    ThreeWayY,
    ThreeWayH,
    ThreeWayHFlip,
    AlphaJoin,
}
const CORNERS: [Corner; 8] = [
    Corner::Segment,
    Corner::Curve,
    Corner::Tee,
    Corner::FourWay,
    Corner::ThreeWayY,
    Corner::ThreeWayH,
    Corner::ThreeWayHFlip,
    Corner::AlphaJoin,
];

/// One road vertex in game space.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Vertex {
    pub position: [f32; 3],
    pub uv: V2,
}

/// `RoadSegment`.
#[derive(Debug, Clone)]
pub struct Segment {
    pt1: Pt,
    pt2: Pt,
    curve_radius: f32,
    pub kind: Corner,
    scale: f32,
    width_in_texture: f32,
    pub id: i32,
    pub vertices: Vec<Vertex>,
    pub indices: Vec<u16>,
}
impl Segment {
    fn new(kind: Corner, id: i32, scale: f32, width_in_texture: f32) -> Self {
        Segment {
            pt1: Pt::default(),
            pt2: Pt::default(),
            curve_radius: 0.0,
            kind,
            scale,
            width_in_texture,
            id,
            vertices: vec![],
            indices: vec![],
        }
    }
    fn flip(&mut self) {
        std::mem::swap(&mut self.pt1, &mut self.pt2);
    }
}

/// One end of one segment.
#[derive(Debug, Clone, Copy, PartialEq)]
struct End(usize, bool);

/// The built road buffer: segments with their geometry and per-type stacking.
#[derive(Debug, Default)]
pub struct Roads {
    pub types: Vec<RoadType>,
    pub segments: Vec<Segment>,
    /// Per type: its stacking order (`RoadType::m_stackingOrder`).
    pub stacking: Vec<i32>,
}
impl Roads {
    fn pt(&mut self, e: End) -> &mut Pt {
        let s = &mut self.segments[e.0];
        if e.1 { &mut s.pt1 } else { &mut s.pt2 }
    }
    fn get(&self, e: End) -> Pt {
        let s = &self.segments[e.0];
        if e.1 { s.pt1 } else { s.pt2 }
    }
    fn full(&self) -> bool {
        self.segments.len() >= MAX_SEGMENTS
    }

    /// `W3DRoadBuffer::loadRoads`.
    pub fn load(
        types: Vec<RoadType>,
        objects: &[rgenerals_assets::map::objects::MapObject],
        map: &HeightMap,
    ) -> Self {
        let mut roads = Roads {
            stacking: vec![0; types.len()],
            types,
            segments: vec![],
        };
        roads.add_map_objects(objects);
        roads.update_counts_and_flags();
        roads.insert_tee_intersections();
        roads.insert_curve_segments();
        roads.insert_cross_type_joins();
        roads.preload(map);
        roads
    }

    /// `addMapObjects`: each ROAD_POINT1 object paired with the next ROAD_POINT2 one,
    /// then every segment added again without recounting to link the chains.
    fn add_map_objects(&mut self, objects: &[rgenerals_assets::map::objects::MapObject]) {
        let mut i = 0;
        while i < objects.len() {
            if self.full() {
                break;
            }
            let o = &objects[i];
            if o.flags & ROAD_POINT1 != 0 {
                let Some(o2) = objects.get(i + 1) else {
                    break;
                };
                if o2.flags & ROAD_POINT2 == 0 {
                    i += 1;
                    continue;
                }
                let loc1 = [o.position[0], o.position[1]];
                let mut loc2 = [o2.position[0], o2.position[1]];
                if loc1 == loc2 {
                    loc2[0] += 0.25;
                }
                let mut seg = Segment::new(Corner::Segment, 1, DEFAULT_SCALE, 1.0);
                if let Some(t) = self.types.iter().find(|t| t.name == o.name) {
                    seg.width_in_texture = t.width_in_texture;
                    seg.scale = t.width;
                    seg.id = t.id;
                }
                seg.pt1 = Pt {
                    loc: loc1,
                    angled: o.flags & ROAD_CORNER_ANGLED != 0,
                    join: o.flags & ROAD_JOIN != 0,
                    ..Pt::default()
                };
                seg.pt2 = Pt {
                    loc: loc2,
                    angled: o2.flags & ROAD_CORNER_ANGLED != 0,
                    join: o2.flags & ROAD_JOIN != 0,
                    ..Pt::default()
                };
                seg.curve_radius = if o.flags & ROAD_CORNER_TIGHT != 0 {
                    TIGHT_CORNER_RADIUS
                } else {
                    CORNER_RADIUS
                };
                self.add_map_object(seg, true);
                i += 2;
                continue;
            }
            i += 1;
        }
        let all = std::mem::take(&mut self.segments);
        for seg in all {
            self.add_map_object(seg, false);
        }
    }

    /// `addMapObject`: set the end offsets, drop duplicates, and insert next to a
    /// segment sharing a single-use end, flipping to keep pt2 -> pt1 chains.
    fn add_map_object(&mut self, mut cur: Segment, update_counts: bool) {
        let (loc1, loc2) = (cur.pt1.loc, cur.pt2.loc);
        let normal = mul(
            normalize([-(loc2[1] - loc1[1]), loc2[0] - loc1[0]]),
            cur.scale * cur.width_in_texture / 2.0,
        );
        cur.pt1.top = add(loc1, normal);
        cur.pt1.bottom = sub(loc1, normal);
        cur.pt2.top = add(loc2, normal);
        cur.pt2.bottom = sub(loc2, normal);
        if update_counts {
            self.update_counts(&mut cur);
        }
        if self.full() {
            return;
        }
        let (mut flip, mut before, mut after) = (false, false, false);
        let mut i = 0;
        while i < self.segments.len() {
            let r = &self.segments[i];
            if (r.pt1.loc == loc1 && r.pt2.loc == loc2) || (r.pt1.loc == loc2 && r.pt2.loc == loc1)
            {
                return; // identical segment
            }
            if cur.pt1.count == 1 {
                if r.pt1.loc == loc1 {
                    flip = true;
                    after = true;
                }
                if r.pt2.loc == loc1 {
                    flip = false;
                    before = true;
                }
            }
            if cur.pt2.count == 1 {
                if r.pt1.loc == loc2 {
                    flip = false;
                    after = true;
                }
                if r.pt2.loc == loc2 {
                    flip = true;
                    before = true;
                }
            }
            if before || after {
                break;
            }
            i += 1;
        }
        let at = if after { i + 1 } else { i }.min(self.segments.len());
        self.segments.insert(at, cur);
        if flip {
            self.segments[at].flip();
        }
        if before {
            self.check_link_before(at);
        } else if after {
            self.check_link_after(at);
        }
    }

    /// `updateCounts`.
    fn update_counts(&mut self, cur: &mut Segment) {
        cur.pt1.last = true;
        cur.pt2.last = true;
        cur.pt1.count = 0;
        cur.pt2.count = 0;
        let (loc1, loc2) = (cur.pt1.loc, cur.pt2.loc);
        for r in self.segments.iter_mut().filter(|r| r.id == cur.id) {
            if r.pt1.loc == loc1 {
                r.pt1.count += 1;
                cur.pt1.count += 1;
            }
            if r.pt1.loc == loc2 {
                r.pt1.count += 1;
                cur.pt2.count += 1;
            }
            if r.pt2.loc == loc1 {
                r.pt2.count += 1;
                cur.pt1.count += 1;
            }
            if r.pt2.loc == loc2 {
                r.pt2.count += 1;
                cur.pt2.count += 1;
            }
            r.pt1.multi = r.pt1.count > 1;
            r.pt2.multi = r.pt2.count > 1;
        }
        cur.pt1.multi = cur.pt1.count > 1;
        cur.pt2.multi = cur.pt2.count > 1;
    }

    /// `updateCountsAndFlags`.
    fn update_counts_and_flags(&mut self) {
        for r in &mut self.segments {
            r.pt1.last = true;
            r.pt2.last = true;
            r.pt1.count = 0;
            r.pt2.count = 0;
        }
        for j in (1..self.segments.len()).rev() {
            let (loc1, loc2, id) = (
                self.segments[j].pt1.loc,
                self.segments[j].pt2.loc,
                self.segments[j].id,
            );
            for i in 0..j {
                if self.segments[i].id != id {
                    continue;
                }
                let (a1, a2) = (self.segments[i].pt1.loc, self.segments[i].pt2.loc);
                if a1 == loc1 {
                    self.segments[i].pt1.last = false;
                    self.segments[i].pt1.count += 1;
                    self.segments[j].pt1.count += 1;
                }
                if a1 == loc2 {
                    self.segments[i].pt1.last = false;
                    self.segments[i].pt1.count += 1;
                    self.segments[j].pt2.count += 1;
                }
                if a2 == loc1 {
                    self.segments[i].pt2.last = false;
                    self.segments[i].pt2.count += 1;
                    self.segments[j].pt1.count += 1;
                }
                if a2 == loc2 {
                    self.segments[i].pt2.last = false;
                    self.segments[i].pt2.count += 1;
                    self.segments[j].pt2.count += 1;
                }
            }
        }
    }

    fn move_to(&mut self, from: usize, to: usize) {
        if from == to || from >= self.segments.len() || to >= self.segments.len() {
            return;
        }
        let cur = self.segments.remove(from);
        self.segments.insert(to, cur);
    }

    /// `checkLinkBefore`.
    fn check_link_before(&mut self, ndx: usize) {
        if self.segments[ndx].pt2.count != 1 {
            return;
        }
        let n = self.segments.len();
        let mut loc2 = self.segments[ndx].pt2.loc;
        let mut end = ndx + 1;
        while end + 1 < n {
            if self.segments[end].pt1.loc != self.segments[end + 1].pt2.loc {
                break;
            }
            end += 1;
        }
        let mut check = end + 1;
        while check < n {
            if self.segments[check].pt1.loc == loc2 {
                self.move_to(check, ndx);
                loc2 = self.segments[ndx].pt2.loc;
                if self.segments[ndx].pt2.count != 1 {
                    return;
                }
                end += 1;
            } else if self.segments[check].pt2.loc == loc2 {
                self.segments[check].flip();
                self.move_to(check, ndx);
                loc2 = self.segments[ndx].pt2.loc;
                if self.segments[ndx].pt2.count != 1 {
                    return;
                }
                end += 1;
            } else {
                check += 1;
            }
            if check <= end {
                check = end + 1;
            }
        }
    }

    /// `checkLinkAfter`.
    fn check_link_after(&mut self, mut ndx: usize) {
        if self.segments[ndx].pt1.count != 1 {
            return;
        }
        let n = self.segments.len();
        if ndx + 1 >= n {
            return;
        }
        let mut loc1 = self.segments[ndx].pt1.loc;
        let mut check = ndx + 1;
        while check < n && ndx + 1 < n {
            if self.segments[check].pt2.loc == loc1 {
                ndx += 1;
                self.move_to(check, ndx);
                loc1 = self.segments[ndx].pt1.loc;
                if self.segments[ndx].pt1.count != 1 {
                    return;
                }
            } else if self.segments[check].pt1.loc == loc1 {
                self.segments[check].flip();
                ndx += 1;
                self.move_to(check, ndx);
                loc1 = self.segments[ndx].pt1.loc;
                if self.segments[ndx].pt1.count != 1 {
                    return;
                }
            } else {
                check += 1;
            }
        }
    }

    /// The other segments' ends at `loc` after `index1`, marking them -2 (insertTee,
    /// insertY and insert4Way's scan): (far end, near end) pairs, with later matches
    /// replacing the last slot as in the original.
    fn ends_at(&mut self, loc: V2, index1: usize, slots: usize) -> (End, End, Vec<(End, End)>) {
        let (pr1, pc1) = if self.segments[index1].pt1.loc == loc {
            (End(index1, false), End(index1, true))
        } else {
            (End(index1, true), End(index1, false))
        };
        let mut found: Vec<(End, End)> = vec![];
        for i in index1 + 1..self.segments.len() {
            for first in [true, false] {
                if self.get(End(i, first)).loc == loc {
                    self.pt(End(i, first)).count = -2;
                    let pair = (End(i, !first), End(i, first));
                    if found.len() < slots {
                        found.push(pair);
                    } else {
                        *found.last_mut().unwrap() = pair;
                    }
                }
            }
        }
        (pr1, pc1, found)
    }

    fn push_corner(
        &mut self,
        loc: V2,
        to: V2,
        index1: usize,
        kind: Corner,
        count: i32,
        width: f32,
    ) {
        if self.full() {
            return;
        }
        let src = &self.segments[index1];
        let mut s = Segment::new(kind, src.id, src.scale, width);
        s.pt1 = Pt {
            loc,
            last: true,
            count,
            ..Pt::default()
        };
        s.pt2 = Pt {
            loc: to,
            last: true,
            ..Pt::default()
        };
        self.segments.push(s);
    }

    fn reset(&mut self, ends: &[End]) {
        for &e in ends {
            let p = self.pt(e);
            p.last = true;
            p.count = 0;
        }
    }

    /// `insertTee`: a Y when the arms suit it, else an H (side tee at an angle) or a
    /// right-angle tee.
    fn insert_tee(&mut self, loc: V2, index1: usize, scale: f32) {
        if self.insert_y(loc, index1, scale) {
            return;
        }
        let (pr1, pc1, found) = self.ends_at(loc, index1, 2);
        let [(pr2, pc2), (pr3, pc3)] = found[..] else {
            return;
        };
        let v1 = normalize(sub(self.get(pr1).loc, loc));
        let v2 = normalize(sub(self.get(pr2).loc, loc));
        let v3 = normalize(sub(self.get(pr3).loc, loc));
        let (d12, d13, d32) = (dot(v1, v2), dot(v1, v3), dot(v3, v2));
        let (do12, do13, _) = if d12 < d13 {
            if d12 < d32 {
                (true, false, false)
            } else {
                (false, false, true)
            }
        } else if d13 < d32 {
            (false, true, false)
        } else {
            (false, false, true)
        };
        let (mut up, decider) = if do12 {
            (sub(v2, v1), v3)
        } else if do13 {
            (sub(v3, v1), v2)
        } else {
            (sub(v2, v3), v1)
        };
        up = normalize(up);
        let width = self.segments[index1].width_in_texture;
        let xpdct = cross(up, decider);
        let mut angle = PI / 2.0;
        if dot(up, decider).abs() > 0.5 {
            let mirror = xpdct < 0.0;
            if mirror {
                angle = -angle;
            }
            up = mul(up, 0.5 * scale);
            let tee = rotate(up, angle);
            let (a, b, c, other) = if do12 {
                (pc1, pc2, pc3, v3)
            } else if do13 {
                (pc1, pc3, pc2, v2)
            } else {
                (pc3, pc2, pc1, v1)
            };
            let flip = xp_sign(tee, other) == 1;
            self.offset_h(a, b, c, loc, up, tee, flip, mirror, width);
            self.reset(&[pc1, pc2, pc3]);
            let kind = if flip {
                Corner::ThreeWayHFlip
            } else {
                Corner::ThreeWayH
            };
            self.push_corner(loc, add(loc, tee), index1, kind, -3, width);
        } else {
            if xpdct < 0.0 {
                angle = -angle;
            }
            up = mul(up, 0.5 * scale);
            let tee = rotate(up, angle);
            let (a, b, c) = if do12 {
                (pc1, pc2, pc3)
            } else if do13 {
                (pc1, pc3, pc2)
            } else {
                (pc3, pc2, pc1)
            };
            self.offset_3way(a, b, c, loc, up, tee, width);
            self.reset(&[pc1, pc2, pc3]);
            self.push_corner(loc, add(loc, tee), index1, Corner::Tee, -3, width);
        }
    }

    /// `insertY`: three arms none of which is near-straight with another.
    fn insert_y(&mut self, loc: V2, index1: usize, scale: f32) -> bool {
        let (pr1, pc1, found) = self.ends_at(loc, index1, 2);
        let [(pr2, pc2), (pr3, pc3)] = found[..] else {
            return false;
        };
        let v1 = normalize(sub(self.get(pr1).loc, loc));
        let v2 = normalize(sub(self.get(pr2).loc, loc));
        let v3 = normalize(sub(self.get(pr3).loc, loc));
        let (d12, d13, d32) = (dot(v1, v2), dot(v1, v3), dot(v3, v2));
        const COS30: f32 = 0.866;
        const COS45: f32 = 0.707;
        if d12 < -COS30 || d13 < -COS30 || d32 < -COS30 {
            return false;
        }
        let (mut do12, mut do13, mut do32) = (false, false, false);
        let (mut s12, mut s13, mut s32) = (2.0f32, 2.0f32, 2.0f32);
        let (a, b) = (xp_sign(v1, v2), xp_sign(v1, v3));
        if a != b && a + b == 0 {
            let n = [-v1[1], v1[0]];
            if xp_sign(n, v2) == 1 && xp_sign(n, v3) == 1 {
                do32 = true;
                s32 = (d12 + COS45).abs() + (d13 + COS45).abs();
            }
        }
        let (a, b) = (xp_sign(v3, v1), xp_sign(v3, v2));
        if b != a && a + b == 0 {
            let n = [-v3[1], v3[0]];
            if xp_sign(n, v2) == 1 && xp_sign(n, v1) == 1 {
                do12 = true;
                s12 = (d13 + COS45).abs() + (d32 + COS45).abs();
            }
        }
        let (a, b) = (xp_sign(v2, v1), xp_sign(v2, v3));
        if b != a && a + b == 0 {
            let n = [-v2[1], v2[0]];
            if xp_sign(n, v3) == 1 && xp_sign(n, v1) == 1 {
                do13 = true;
                s13 = (d12 + COS45).abs() + (d32 + COS45).abs();
            }
        }
        if s12 < s13 {
            do13 = false;
            if s12 < s32 {
                do32 = false;
            } else {
                do12 = false;
            }
        } else {
            do12 = false;
            if s13 < s32 {
                do32 = false;
            } else {
                do13 = false;
            }
        }
        let up = if do12 {
            v3
        } else if do13 {
            v2
        } else if do32 {
            v1
        } else {
            return false;
        };
        let up = mul(normalize(up), 0.5 * scale);
        let tee = rotate(up, -PI / 2.0);
        let width = self.segments[index1].width_in_texture;
        if do12 {
            if xp_sign(v3, v1) == -1 {
                self.offset_y(pc1, pc2, pc3, loc, up, width);
            } else {
                self.offset_y(pc2, pc1, pc3, loc, up, width);
            }
        }
        if do13 {
            if xp_sign(v2, v1) == -1 {
                self.offset_y(pc1, pc3, pc2, loc, up, width);
            } else {
                self.offset_y(pc3, pc1, pc2, loc, up, width);
            }
        }
        if do32 {
            if xp_sign(v1, v3) == -1 {
                self.offset_y(pc3, pc2, pc1, loc, up, width);
            } else {
                self.offset_y(pc2, pc3, pc1, loc, up, width);
            }
        }
        self.reset(&[pc1, pc2, pc3]);
        if self.full() {
            return false;
        }
        self.push_corner(loc, add(loc, tee), index1, Corner::ThreeWayY, -3, width);
        true
    }

    /// Sets an end's top/bottom across `across`, keeping its side relative to `axis`
    /// (the offset functions' `Cross_Product_Z` tests; `positive` keeps xpdct > 0).
    fn side(&mut self, e: End, axis: V2, across: V2, positive: bool) {
        let p = self.get(e);
        let x = cross(axis, sub(p.top, p.loc));
        let keep = if positive { x > 0.0 } else { x < 0.0 };
        let pt = self.pt(e);
        if keep {
            pt.bottom = sub(pt.loc, across);
            pt.top = add(pt.loc, across);
        } else {
            pt.bottom = add(pt.loc, across);
            pt.top = sub(pt.loc, across);
        }
    }

    /// `offset3Way`.
    #[allow(clippy::too_many_arguments)]
    fn offset_3way(&mut self, pc1: End, pc2: End, pc3: End, loc: V2, up: V2, tee: V2, width: f32) {
        self.pt(pc1).loc = sub(loc, up);
        self.pt(pc2).loc = add(loc, up);
        self.pt(pc3).loc = add(loc, tee);
        let mut right = tee;
        if cross(up, tee) < 0.0 {
            right = mul(tee, -1.0);
        }
        right = mul(right, width);
        self.side(pc1, up, right, true);
        self.side(pc2, up, right, true);
        self.side(pc3, right, mul(up, width), false);
    }

    /// `offsetH`.
    #[allow(clippy::too_many_arguments)]
    fn offset_h(
        &mut self,
        pc1: End,
        pc2: End,
        pc3: End,
        loc: V2,
        up: V2,
        tee: V2,
        flip: bool,
        mirror: bool,
        width: f32,
    ) {
        if flip != mirror {
            self.pt(pc1).loc = sub(loc, mul(up, 2.05));
            self.pt(pc2).loc = add(loc, mul(up, 0.46));
        } else {
            self.pt(pc1).loc = sub(loc, mul(up, 0.46));
            self.pt(pc2).loc = add(loc, mul(up, 2.05));
        }
        let mut right = tee;
        if cross(up, tee) < 0.0 {
            right = mul(tee, -1.0);
        }
        right = mul(right, width);
        self.side(pc1, up, right, true);
        self.side(pc2, up, right, true);
        let arm = rotate(tee, if flip { PI / 4.0 } else { -PI / 4.0 });
        let normal = mul([-arm[1], arm[0]], width);
        let p3 = self.pt(pc3);
        p3.loc = add(p3.loc, mul(arm, 2.10));
        if xp_sign(arm, sub(p3.top, loc)) == 1 {
            p3.top = add(p3.loc, normal);
            p3.bottom = sub(p3.loc, normal);
        } else {
            p3.top = sub(p3.loc, normal);
            p3.bottom = add(p3.loc, normal);
        }
    }

    /// `offsetY`.
    fn offset_y(&mut self, pc1: End, pc2: End, pc3: End, loc: V2, up: V2, width: f32) {
        let p3 = self.pt(pc3);
        let shift = mul(up, 0.55);
        p3.loc = add(p3.loc, shift);
        p3.top = add(p3.top, shift);
        p3.bottom = add(p3.bottom, shift);
        for (e, theta) in [(pc2, 3.0 * PI / 4.0), (pc1, -3.0 * PI / 4.0)] {
            let arm = rotate(up, theta);
            let normal = mul([-arm[1], arm[0]], width);
            let p = self.pt(e);
            p.loc = add(p.loc, mul(arm, 1.1));
            if xp_sign(arm, sub(p.top, loc)) == 1 {
                p.top = add(p.loc, normal);
                p.bottom = sub(p.loc, normal);
            } else {
                p.top = sub(p.loc, normal);
                p.bottom = add(p.loc, normal);
            }
        }
    }

    /// `insert4Way` and `offset4Way`.
    fn insert_4way(&mut self, loc: V2, index1: usize, scale: f32) {
        let (pr1, pc1, found) = self.ends_at(loc, index1, 3);
        let [(pr2, pc2), (pr3, pc3), (pr4, pc4)] = found[..] else {
            return;
        };
        let v = [pr1, pr2, pr3, pr4].map(|e| normalize(sub(self.get(e).loc, loc)));
        let pairs = [(0, 1), (0, 2), (0, 3), (1, 2), (1, 3), (2, 3)];
        let mut best = 0;
        for (k, &(a, b)) in pairs.iter().enumerate() {
            let (ba, bb) = pairs[best];
            if dot(v[a], v[b]) < dot(v[ba], v[bb]) {
                best = k;
            }
        }
        let (a, b) = pairs[best];
        let mut align = mul(normalize(sub(v[b], v[a])), 0.5 * scale);
        let pc = [pc1, pc2, pc3, pc4];
        let pr = [pr1, pr2, pr3, pr4];
        // offset4Way(pc_a, pc_b, pc3', pr3', pc4') in the original's argument order.
        let (c, r, d) = match best {
            0 => (2, 2, 3),
            1 => (1, 1, 3),
            2 => (2, 2, 1),
            3 => (0, 0, 3),
            4 => (0, 0, 2),
            _ => (0, 0, 1),
        };
        let width = self.segments[index1].width_in_texture;
        self.pt(pc[a]).loc = sub(loc, align);
        self.pt(pc[b]).loc = add(loc, align);
        let v3 = sub(self.get(pr[r]).loc, loc);
        let angle = if cross(align, v3) < 0.0 {
            -PI / 2.0
        } else {
            PI / 2.0
        };
        let tee = rotate(align, angle);
        self.pt(pc[c]).loc = add(loc, tee);
        self.pt(pc[d]).loc = sub(loc, tee);
        let real_tee = mul(rotate(align, PI / 2.0), width);
        self.side(pc[a], align, real_tee, true);
        self.side(pc[b], align, real_tee, true);
        let across = mul(align, width);
        self.side(pc[c], real_tee, across, false);
        self.side(pc[d], real_tee, across, false);
        self.reset(&pc);
        if align[0] < 0.0 {
            align = mul(align, -1.0);
        }
        self.push_corner(loc, add(loc, align), index1, Corner::FourWay, -4, TEE_WIDTH);
    }

    /// `insertTeeIntersections`.
    fn insert_tee_intersections(&mut self) {
        let n = self.segments.len();
        for i in 0..n {
            if self.segments[i].kind != Corner::Segment {
                continue;
            }
            let scale = self.segments[i].scale;
            if self.segments[i].pt1.count == 2 {
                let loc = self.segments[i].pt1.loc;
                self.insert_tee(loc, i, scale);
            }
            if self.segments[i].pt2.count == 2 {
                let loc = self.segments[i].pt2.loc;
                self.insert_tee(loc, i, scale);
            }
            if self.segments[i].pt1.count == 3 {
                let loc = self.segments[i].pt1.loc;
                self.insert_4way(loc, i, scale);
            }
            if self.segments[i].pt2.count == 3 {
                let loc = self.segments[i].pt2.loc;
                self.insert_4way(loc, i, scale);
            }
        }
    }

    /// `insertCurveSegments`: curve each chained pair, and close loops.
    fn insert_curve_segments(&mut self) {
        let n = self.segments.len();
        let mut start: Option<usize> = None;
        for i in 0..n {
            if i + 1 < n && self.segments[i].pt1.loc == self.segments[i + 1].pt2.loc {
                if self.segments[i + 1].pt2.count == 1 && self.segments[i].pt1.count == 1 {
                    self.insert_curve_at(i, i + 1);
                    start.get_or_insert(i);
                }
            } else if let Some(s) = start {
                if self.segments[i].pt1.loc == self.segments[s].pt2.loc
                    && self.segments[s].pt2.count == 1
                    && self.segments[i].pt1.count == 1
                {
                    self.insert_curve_at(i, s);
                }
                start = None;
            }
        }
    }

    /// `miter`: meet the two segments' offset edges.
    fn miter(&mut self, a: usize, b: usize) {
        let (sa, sb) = (&self.segments[a], &self.segments[b]);
        let top = intersect(sa.pt1.top, sa.pt2.top, sb.pt1.top, sb.pt2.top);
        let bottom = intersect(sa.pt1.bottom, sa.pt2.bottom, sb.pt1.bottom, sb.pt2.bottom);
        if let Some(p) = top {
            self.segments[b].pt2.top = p;
            self.segments[a].pt1.top = p;
        }
        if let Some(p) = bottom {
            self.segments[b].pt2.bottom = p;
            self.segments[a].pt1.bottom = p;
        }
    }

    fn push_curve(&mut self, from: usize, p1: V2, p2: V2) {
        if self.full() {
            return;
        }
        let src = &self.segments[from];
        let mut s = Segment::new(Corner::Curve, src.id, src.scale, src.width_in_texture);
        s.curve_radius = src.curve_radius;
        s.pt1 = Pt {
            loc: p1,
            last: true,
            ..Pt::default()
        };
        s.pt2 = Pt {
            loc: p2,
            last: true,
            ..Pt::default()
        };
        self.segments.push(s);
    }

    /// `insertCurveSegmentAt`: 30-degree curve pieces between two chained segments,
    /// or a miter for small or angled corners.
    fn insert_curve_at(&mut self, n1: usize, n2: usize) {
        const DOT_LIMIT: f32 = 0.5;
        if self.segments[n1].id != self.segments[n2].id {
            return;
        }
        let radius = self.segments[n1].curve_radius * self.segments[n1].scale;
        let original = self.segments[n1].pt1.loc;
        let dir = |a: V2, b: V2| normalize(sub(b, a));
        let (s1, s2) = (&self.segments[n1], &self.segments[n2]);
        let (d1, d2) = (dir(s1.pt1.loc, s1.pt2.loc), dir(s2.pt1.loc, s2.pt2.loc));
        let cur_sin = dot(d1, d2);
        // (segment, first end) of pr1..pr4.
        let pr: [End; 4] = if cross(d1, d2) > 0.0 {
            [End(n1, true), End(n1, false), End(n2, true), End(n2, false)]
        } else {
            [End(n2, false), End(n2, true), End(n1, false), End(n1, true)]
        };
        let p = |r: &Self, k: usize| r.get(pr[k]).loc;
        let (l1a, l1b, l2a, l2b) = (p(self, 0), p(self, 1), p(self, 2), p(self, 3));
        let (dir1, dir2) = (dir(l1a, l1b), dir(l2a, l2b));
        let angle = cur_sin.clamp(-1.0, 1.0).acos();
        let count = angle / (PI / 6.0);
        if count < 0.9 || self.segments[n1].pt1.angled {
            self.miter(n1, n2);
            return;
        }
        let o1 = rotate(mul(dir1, radius), -PI / 2.0);
        let o2 = rotate(mul(dir2, radius), -PI / 2.0);
        let Some(center) = intersect(add(l1a, o1), add(l1b, o1), add(l2a, o2), add(l2b, o2)) else {
            return;
        };
        self.segments[n2].pt2.last = true;
        let i1 = intersect(center, sub(center, o2), l2a, l2b).unwrap_or(center);
        let i3 = intersect(center, sub(center, o1), l1a, l1b).unwrap_or(center);
        let restore = |r: &mut Self| {
            r.pt(pr[0]).loc = original;
            r.pt(pr[3]).loc = original;
            r.miter(n1, n2);
        };
        if dot(dir2, sub(i1, l2a)) < DOT_LIMIT || dot(dir1, sub(l1b, i3)) < DOT_LIMIT {
            restore(self);
            return;
        }
        self.pt(pr[3]).loc = i1;
        let step = -PI / 6.0;
        let mut pt2 = i1;
        let mut direction = sub(l2a, pt2);
        let c = add(
            mul(
                normalize([-direction[1], direction[0]]),
                self.segments[n1].curve_radius * self.segments[n1].scale,
            ),
            pt2,
        );
        let rotate_about = |pt: V2, theta: f32| {
            let offset = sub(pt, c);
            add(pt, sub(rotate(offset, theta), offset))
        };
        pt2 = rotate_about(pt2, step);
        direction = rotate(direction, step);
        self.push_curve(n1, pt2, add(pt2, direction));
        if count > 2.0 {
            let mut k = 2.0;
            while k < count {
                direction = rotate(direction, step);
                pt2 = rotate_about(pt2, step);
                self.push_curve(n1, pt2, add(pt2, direction));
                k += 1.0;
            }
        }
        self.pt(pr[0]).loc = i3;
        self.segments[n1].pt1.last = true;
        if count > 1.0 {
            let a = self.get(pr[0]).loc;
            let b = self.get(pr[1]).loc;
            self.push_curve(n1, a, sub(add(a, a), b));
        }
        for (n, first) in [(n1, true), (n2, false)] {
            let s = &self.segments[n];
            let normal = mul(
                normalize([-(s.pt2.loc[1] - s.pt1.loc[1]), s.pt2.loc[0] - s.pt1.loc[0]]),
                s.scale * s.width_in_texture / 2.0,
            );
            let pt = self.pt(End(n, first));
            pt.top = add(pt.loc, normal);
            pt.bottom = sub(pt.loc, normal);
        }
    }

    /// `findCrossTypeJoinVector`.
    fn cross_type_join(&self, loc: V2, join: &mut V2, id: i32) -> i32 {
        for r in &self.segments {
            if r.id == id || r.kind != Corner::Segment {
                continue;
            }
            let (l1, l2) = (r.pt1.loc, r.pt2.loc);
            let h = r.scale / 2.0;
            let (lo, hi) = (
                [l1[0].min(l2[0]) - h, l1[1].min(l2[1]) - h],
                [l1[0].max(l2[0]) + h, l1[1].max(l2[1]) + h],
            );
            if loc[0] < lo[0] || loc[1] < lo[1] || loc[0] > hi[0] || loc[1] > hi[1] {
                continue;
            }
            let d = sub(l2, l1);
            let len = length(d);
            let t = if len > 0.0 {
                dot(mul(d, 1.0 / len), sub(loc, l1))
            } else {
                0.0
            };
            let closest = if t <= 0.0 {
                l1
            } else if t >= len {
                l2
            } else {
                add(l1, mul(d, t / len))
            };
            if length(sub(closest, loc)) < r.scale * 0.55 {
                *join = rotate(
                    d,
                    if xp_sign(d, *join) == 1 {
                        PI / 2.0
                    } else {
                        -PI / 2.0
                    },
                );
                return r.id;
            }
        }
        0
    }

    /// `adjustStacking`: draw the joining type above the one it joins.
    fn adjust_stacking(&mut self, top: i32, bottom: i32) {
        let (Some(i), Some(j)) = (
            self.types.iter().position(|t| t.id == top),
            self.types.iter().position(|t| t.id == bottom),
        ) else {
            return;
        };
        if self.stacking[i] > self.stacking[j] {
            return;
        }
        let level = self.stacking[j];
        for s in &mut self.stacking {
            if *s > level {
                *s += 1;
            }
        }
        self.stacking[i] = level + 1;
    }

    /// `insertCrossTypeJoins`: an alpha-blended cap where a JOIN end meets another type.
    fn insert_cross_type_joins(&mut self) {
        let n = self.segments.len();
        for i in 0..n {
            let s = &self.segments[i];
            let (loc1, loc2, is_pt1) = if s.pt2.count == 0 && s.pt2.join {
                (s.pt2.loc, s.pt1.loc, false)
            } else if s.pt1.count == 0 && s.pt1.join {
                (s.pt1.loc, s.pt2.loc, true)
            } else {
                continue;
            };
            let road = normalize(sub(loc2, loc1));
            let mut join = road;
            let other = self.cross_type_join(loc1, &mut join, s.id);
            if other == 0 {
                join = mul(join, 100.0);
            }
            let s = &self.segments[i];
            let half = s.scale * s.width_in_texture / 2.0;
            let normal = [-road[1], road[0]];
            let jn = [-join[1], join[0]];
            let jl = (loc1, add(jn, loc1));
            let mut top = s.pt1.top;
            if let Some(p) = intersect(
                jl.0,
                jl.1,
                add(loc1, mul(normal, half)),
                add(loc2, mul(normal, half)),
            ) {
                if is_pt1 {
                    self.segments[i].pt1.top = p;
                } else {
                    self.segments[i].pt2.bottom = p;
                }
                top = p;
            }
            let mut bottom = self.segments[i].pt1.bottom;
            if let Some(p) = intersect(
                jl.0,
                jl.1,
                sub(loc1, mul(normal, half)),
                sub(loc2, mul(normal, half)),
            ) {
                if is_pt1 {
                    self.segments[i].pt1.bottom = p;
                } else {
                    self.segments[i].pt2.top = p;
                }
                bottom = p;
            }
            let s = &self.segments[i];
            let adjust = length(sub(bottom, top)) / (s.scale * s.width_in_texture);
            let (id, scale) = (s.id, s.scale);
            if other != 0 {
                self.adjust_stacking(id, other);
            }
            if self.full() {
                return;
            }
            let mut j = Segment::new(Corner::AlphaJoin, id, scale, scale * adjust);
            j.pt1 = Pt {
                loc: loc1,
                last: true,
                ..Pt::default()
            };
            j.pt2 = Pt {
                loc: add(loc1, join),
                last: true,
                ..Pt::default()
            };
            self.segments.push(j);
        }
    }

    /// `preloadRoadsInVertexAndIndexBuffers`: every segment's quad, by corner type.
    fn preload(&mut self, map: &HeightMap) {
        for kind in CORNERS {
            for i in 0..self.segments.len() {
                let s = &self.segments[i];
                if s.kind != kind {
                    continue;
                }
                let (loc1, loc2, scale, w) = (s.pt1.loc, s.pt2.loc, s.scale, s.width_in_texture);
                let quad = match kind {
                    Corner::Segment => {
                        let normal = mul(
                            normalize([-(loc2[1] - loc1[1]), loc2[0] - loc1[0]]),
                            w * scale / 2.0,
                        );
                        let c = [s.pt1.bottom, s.pt2.bottom, s.pt1.top, s.pt2.top];
                        Some((
                            loc1,
                            normal,
                            sub(loc2, loc1),
                            c,
                            [0.0, 85.0 / 512.0],
                            [scale, scale],
                        ))
                    }
                    Corner::Curve => Some(curve(s, loc1, loc2, scale)),
                    Corner::ThreeWayY => Some(y_quad(loc1, loc2, scale)),
                    Corner::ThreeWayH | Corner::ThreeWayHFlip => {
                        Some(h_quad(loc1, loc2, kind == Corner::ThreeWayHFlip, w, scale))
                    }
                    Corner::Tee | Corner::FourWay => {
                        let (u, v) = if kind == Corner::FourWay {
                            (425.0 / 512.0, 425.0 / 512.0)
                        } else {
                            (425.0 / 512.0, 255.0 / 512.0)
                        };
                        let tee = scale * TEE_WIDTH / 2.0;
                        Some(float_section(
                            loc1,
                            sub(loc2, loc1),
                            tee,
                            w * scale / 2.0,
                            tee,
                            [u, v],
                            scale,
                        ))
                    }
                    Corner::AlphaJoin => Some(alpha_join(loc1, loc2, w, scale)),
                };
                if let Some((loc, normal, vector, corners, offset, uv_scale)) = quad {
                    let (v, idx) = float_quad(map, loc, normal, vector, corners, offset, uv_scale);
                    let s = &mut self.segments[i];
                    s.vertices = v;
                    s.indices = idx;
                }
            }
        }
    }

    /// `loadRoadsInVertexAndIndexBuffers` for one type: its segments by corner type,
    /// skipping any that would pass MaxRoadVertex / MaxRoadIndex.
    pub fn type_mesh(&self, id: i32) -> (Vec<Vertex>, Vec<u32>) {
        let (mut v, mut idx) = (vec![], vec![]);
        for kind in CORNERS {
            for s in self
                .segments
                .iter()
                .filter(|s| s.kind == kind && s.id == id)
            {
                if v.len() + s.vertices.len() >= MAX_VERTICES
                    || idx.len() + s.indices.len() >= MAX_INDICES
                {
                    continue;
                }
                let base = v.len() as u32;
                v.extend_from_slice(&s.vertices);
                idx.extend(s.indices.iter().map(|&i| base + u32::from(i)));
            }
        }
        (v, idx)
    }
    /// `drawRoads`' order: stacking levels upward, each in road-type order.
    pub fn draw_order(&self) -> Vec<usize> {
        let mut order: Vec<usize> = (0..self.types.len()).collect();
        order.sort_by_key(|&i| self.stacking[i]);
        order
    }
}

/// (loc, roadNormal, roadVector, corners [bottomLeft, bottomRight, topLeft, topRight],
/// uv offset, uv scale) for `loadFloat4PtSection`.
type Quad = (V2, V2, V2, [V2; 4], V2, V2);
const BL: usize = 0;
const BR: usize = 1;
const TL: usize = 2;
const TR: usize = 3;

/// `loadFloatSection`.
fn float_section(
    loc: V2,
    vector: V2,
    half_height: f32,
    left: f32,
    right: f32,
    offset: V2,
    scale: f32,
) -> Quad {
    let normal = mul(normalize([-vector[1], vector[0]]), half_height.abs());
    let unit = normalize(vector);
    let road_left = mul(unit, left);
    let road_vector = add(mul(unit, right), road_left);
    let mut c = [[0.0; 2]; 4];
    c[BL] = sub(sub(loc, road_left), normal);
    c[BR] = add(c[BL], road_vector);
    c[TR] = add(c[BR], mul(normal, 2.0));
    c[TL] = add(c[BL], mul(normal, 2.0));
    (loc, normal, road_vector, c, offset, [scale, scale])
}

/// The short-vector guard of loadTee, loadY, loadH and loadAlphaJoin.
fn unit_vectors(loc1: V2, loc2: V2) -> (V2, V2) {
    let v = sub(loc2, loc1);
    if v[0].abs() < MIN_SEGMENT && v[1].abs() < MIN_SEGMENT {
        ([1.0, 0.0], [0.0, 1.0])
    } else {
        (normalize(v), normalize([-v[1], v[0]]))
    }
}

/// `loadAlphaJoin`.
fn alpha_join(loc1: V2, loc2: V2, w: f32, scale: f32) -> Quad {
    let (v, n) = unit_vectors(loc1, loc2);
    let v = mul(v, scale * 48.0 / 128.0);
    let n = mul(n, w * (1.0 + 8.0 / 128.0));
    let mut c = [[0.0; 2]; 4];
    c[TL] = sub(add(loc1, mul(n, 0.5)), mul(v, 0.65));
    c[BL] = sub(c[TL], n);
    c[BR] = add(c[BL], v);
    c[TR] = add(c[TL], v);
    (loc1, n, v, c, [106.0 / 512.0, 425.0 / 512.0], [scale, w])
}

/// `loadY`.
fn y_quad(loc1: V2, loc2: V2, scale: f32) -> Quad {
    let (v, n) = unit_vectors(loc1, loc2);
    let n = mul(n, scale);
    let v = mul(v, scale * 1.59);
    let mut c = [[0.0; 2]; 4];
    c[TL] = sub(add(loc1, mul(n, 0.29)), mul(v, 0.5));
    c[BL] = sub(c[TL], mul(n, 1.08));
    c[BR] = add(c[BL], v);
    c[TR] = add(c[TL], v);
    (
        loc1,
        n,
        v,
        c,
        [255.0 / 512.0, 226.0 / 512.0],
        [scale, scale],
    )
}

/// `loadH`.
fn h_quad(loc1: V2, loc2: V2, flip: bool, w: f32, scale: f32) -> Quad {
    let (v, n) = unit_vectors(loc1, loc2);
    let v = mul(v, scale);
    let mut n = mul(n, scale * 1.35);
    let mut c = [[0.0; 2]; 4];
    c[BL] = sub(
        sub(loc1, mul(n, if flip { 0.20 } else { 0.8 })),
        mul(v, w / 2.0),
    );
    let width = add(mul(v, w / 2.0), mul(v, 1.2));
    c[BR] = add(c[BL], width);
    c[TR] = add(c[BR], n);
    c[TL] = add(c[BL], n);
    if flip {
        n = mul(n, -1.0);
    }
    (
        loc1,
        n,
        v,
        c,
        [202.0 / 512.0, 364.0 / 512.0],
        [scale, scale],
    )
}

/// `loadCurve`.
fn curve(s: &Segment, loc1: V2, loc2: V2, scale: f32) -> Quad {
    let tight = s.curve_radius == TIGHT_CORNER_RADIUS;
    let offset = [4.0 / 512.0, if tight { 425.0 } else { 255.0 } / 512.0];
    let d = sub(loc2, loc1);
    let v = mul(normalize(d), scale);
    let n = mul(
        normalize([-d[1], d[0]]),
        (s.width_in_texture * scale / 2.0).abs(),
    );
    let mut c = [[0.0; 2]; 4];
    let (along, bulge) = if tight { (0.5, 0.2) } else { (1.0, 0.4) };
    c[BL] = sub(loc1, n);
    c[BR] = add(c[BL], mul(v, along));
    c[TR] = add(c[BR], mul(n, 2.0));
    c[TL] = add(c[BL], mul(n, 2.0));
    c[BR] = add(add(c[BR], mul(v, 0.1)), mul(n, bulge));
    c[BL] = sub(sub(c[BL], mul(n, bulge / 2.0)), mul(v, 0.02));
    c[TL] = sub(c[TL], mul(v, 0.02));
    c[TR] = add(sub(c[TR], mul(v, 0.4)), mul(n, bulge));
    (loc1, n, v, c, offset, [scale, scale])
}

/// `getMaxCellHeight`: the highest corner of the logic cell holding (x, y).
fn max_cell_height(map: &HeightMap, x: f32, y: f32) -> f32 {
    let (w, h) = (map.width as i32, map.height as i32);
    let ix = ((x / XY_SCALE) as i32 + map.border as i32).clamp(0, w - 2);
    let iy = ((y / XY_SCALE) as i32 + map.border as i32).clamp(0, h - 2);
    let s = |x: i32, y: i32| f32::from(map.samples[(y * w + x) as usize]) * HEIGHT_SCALE;
    s(ix, iy)
        .max(s(ix + 1, iy))
        .max(s(ix + 1, iy + 1))
        .max(s(ix, iy + 1))
}

/// `loadFloat4PtSection`: columns along the road every cell, each collapsed to its
/// two edge points at the column's highest cell corner and floated
/// MAP_HEIGHT_SCALE / 8 above it; interior columns within MAX_ERROR of their
/// neighbors' interpolation are dropped. UVs measure from `loc` along the road vector
/// and normal, a quarter texture per uv scale unit.
fn float_quad(
    map: &HeightMap,
    loc: V2,
    normal: V2,
    vector: V2,
    c: [V2; 4],
    offset: V2,
    uv_scale: V2,
) -> (Vec<Vertex>, Vec<u16>) {
    const FLOAT: f32 = HEIGHT_SCALE / 8.0;
    const MAX_ERROR: f32 = HEIGHT_SCALE * 1.1;
    let (len, half) = (length(vector), length(normal));
    let (n, v) = (normalize(normal), normalize(vector));
    let u_count = ((len / XY_SCALE) as i32 + 1).max(2);
    let v_count = ((2.0 * half / XY_SCALE) as i32 + 1).clamp(2, 100);
    let u1 = sub(c[BR], c[BL]);
    let v1 = sub(c[TL], c[BL]);
    let v2 = sub(c[TR], c[BR]);
    let u2 = add(sub(c[TR], c[TL]), sub(v1, v2));
    // A collapsed column: its two points, max height, u index and vertex indices.
    #[derive(Clone, Copy)]
    struct Column {
        pts: [V2; 2],
        z: f32,
        u: f32,
        deleted: bool,
        index: [i32; 2],
    }
    let column = |i: i32| {
        let fi = i as f32 / (u_count - 1) as f32;
        let bar = 1.0 - fi;
        let mut maxh = f32::from(map.samples.iter().copied().min().unwrap_or(0)) * HEIGHT_SCALE;
        let mut pts = [[0.0; 2]; 2];
        for j in 0..v_count {
            let fj = j as f32 / (v_count - 1) as f32;
            let jb = 1.0 - fj;
            let p = add(
                add(add(c[BL], mul(u1, jb * fi)), mul(u2, fj * fi)),
                add(mul(v1, bar * fj), mul(v2, fi * fj)),
            );
            maxh = maxh.max(max_cell_height(map, p[0], p[1]));
            if j == 0 {
                pts[0] = p;
            }
            if j == v_count - 1 {
                pts[1] = p;
            }
        }
        Column {
            pts,
            z: maxh,
            u: i as f32,
            deleted: false,
            index: [-1; 2],
        }
    };
    let (mut verts, mut idx): (Vec<Vertex>, Vec<u16>) = (vec![], vec![]);
    let mut prev = Column {
        pts: [[0.0; 2]; 2],
        z: 0.0,
        u: 0.0,
        deleted: true,
        index: [-1; 2],
    };
    let mut cur = prev;
    for i in 0..=u_count {
        let mut next = cur;
        if i < u_count {
            next = column(i);
            if i < 2 {
                cur = next;
            } else {
                // Every column collapses, and both edges share one height, so one
                // interpolation test covers both.
                let z = (prev.z * (cur.u - prev.u) + next.z * (next.u - cur.u)) / (next.u - prev.u);
                if z >= cur.z && z < cur.z + MAX_ERROR {
                    cur.deleted = true;
                }
            }
        }
        if !cur.deleted && i != 1 {
            for j in 0..2 {
                let p = cur.pts[j];
                let d = sub(p, loc);
                cur.index[j] = verts.len() as i32;
                verts.push(Vertex {
                    position: [p[0], p[1], cur.z + FLOAT],
                    uv: [
                        offset[0] + dot(v, d) / (uv_scale[0] * 4.0),
                        offset[1] - dot(n, d) / (uv_scale[1] * 4.0),
                    ],
                });
            }
            if i > 1 {
                idx.extend([prev.index[1], prev.index[0], cur.index[0]].map(|k| k as u16));
                idx.extend([prev.index[1], cur.index[0], cur.index[1]].map(|k| k as u16));
                prev = cur;
            } else if i == 0 {
                prev = cur;
            }
        }
        cur = next;
    }
    if verts.len() > SEG_VERTICES || idx.len() > SEG_INDICES {
        // SetVertexBuffer / SetIndexBuffer reject oversized segments.
        return (vec![], vec![]);
    }
    (verts, idx)
}

/// The road vertices for the terrain pass: game client axes (game x, z, y) and, for
/// `updateSegLighting`'s `getStaticDiffuse`, the static normal of the nearest height
/// sample (rounding x / 10 + 0.5 down).
pub fn lit(map: &HeightMap, v: &Vertex) -> ([f32; 3], [f32; 3]) {
    let (w, h) = (map.width as i32, map.height as i32);
    let b = map.border as i32;
    let x = ((v.position[0] / XY_SCALE + 0.5) as i32 + b).clamp(0, w - 1);
    let y = ((v.position[1] / XY_SCALE + 0.5) as i32 + b).clamp(0, h - 1);
    let s = |x: i32, y: i32| f32::from(map.samples[(y * w + x) as usize]) * HEIGHT_SCALE;
    let dx = (s((x + 1).min(w - 1), y) - s((x - 1).max(0), y)) / (2.0 * XY_SCALE);
    let dy = (s(x, (y + 1).min(h - 1)) - s(x, (y - 1).max(0))) / (2.0 * XY_SCALE);
    (
        [v.position[0], v.position[2], v.position[1]],
        [-dx, 1.0, -dy],
    )
}

/// `getStaticDiffuse` evaluates local lights at the nearest height sample,
/// rather than at the raised road mesh vertex.
pub fn light_position(map: &HeightMap, v: &Vertex) -> [f32; 3] {
    let b = map.border as i32;
    let x = ((v.position[0] / XY_SCALE + 0.5) as i32 + b).clamp(0, map.width as i32 - 1);
    let y = ((v.position[1] / XY_SCALE + 0.5) as i32 + b).clamp(0, map.height as i32 - 1);
    [
        (x - b) as f32 * XY_SCALE,
        f32::from(map.samples[(y * map.width as i32 + x) as usize]) * HEIGHT_SCALE,
        (y - b) as f32 * XY_SCALE,
    ]
}

/// The loaded roads and, per road type, its texture (RoadType::loadTexture with
/// MIP_LEVELS_3).
pub fn load(
    catalog: &Catalog,
    vfs: &rgenerals_assets::vfs::VirtualFileSystem,
    map: &HeightMap,
) -> (Roads, Vec<Option<rgenerals_assets::texture::Image>>) {
    let roads = Roads::load(types(catalog), &map.world.objects, map);
    let textures = roads
        .types
        .iter()
        .map(|t| {
            let mut image = rgenerals_assets::texture::load_mipmapped(vfs, &t.texture)
                .ok()?
                .image;
            image.lower_mips.truncate(2);
            Some(image)
        })
        .collect();
    (roads, textures)
}

#[cfg(test)]
mod tests {
    use super::*;
    use rgenerals_assets::map::objects::{Dict, MapObject};

    fn flat(sample: u8) -> HeightMap {
        HeightMap {
            width: 80,
            height: 80,
            border: 0,
            boundaries: vec![],
            samples: vec![sample; 80 * 80],
            blend: None,
            polygons: None,
            world: Default::default(),
        }
    }
    fn road() -> Vec<RoadType> {
        vec![RoadType {
            name: "Test".into(),
            id: 7,
            texture: "t.tga".into(),
            width: 20.0,
            width_in_texture: 0.9,
        }]
    }
    fn piece(name: &str, flags: i32, x: f32, y: f32) -> MapObject {
        MapObject {
            position: [x, y, 0.0],
            angle: 0.0,
            flags,
            name: name.into(),
            properties: Dict(vec![]),
        }
    }
    fn pair(out: &mut Vec<MapObject>, a: V2, b: V2) {
        out.push(piece("Test", ROAD_POINT1, a[0], a[1]));
        out.push(piece("Test", ROAD_POINT2, b[0], b[1]));
    }

    /// Source-derived addMapObjects/preloadRoadSegment/loadFloat4PtSection: one straight
    /// piece is a RoadWidth x RoadWidthInTexture band floated 1/8 height step above
    /// the flat ground, its interior columns dropped, with UVs a quarter texture per
    /// RoadWidth from the first point at v = 85/512.
    #[test]
    fn straight_road_is_a_floated_band_with_road_texture_uvs() {
        let mut objects = vec![];
        pair(&mut objects, [100.0, 300.0], [300.0, 300.0]);
        let map = flat(16);
        let roads = Roads::load(road(), &objects, &map);
        assert_eq!(roads.segments.len(), 1);
        let s = &roads.segments[0];
        assert_eq!(s.kind, Corner::Segment);
        // First and last columns only: the flat interior interpolates exactly.
        assert_eq!(s.vertices.len(), 4);
        assert_eq!(s.indices.len(), 6);
        let z = 16.0 * HEIGHT_SCALE + HEIGHT_SCALE / 8.0;
        assert!(s.vertices.iter().all(|v| (v.position[2] - z).abs() < 1e-5));
        let half = 20.0 * 0.9 / 2.0;
        assert_eq!(s.vertices[0].position[..2], [100.0, 300.0 - half]);
        assert_eq!(s.vertices[1].position[..2], [100.0, 300.0 + half]);
        assert!((s.vertices[0].uv[0]).abs() < 1e-6);
        assert!((s.vertices[0].uv[1] - (85.0 / 512.0 + half / 80.0)).abs() < 1e-6);
        assert!((s.vertices[2].uv[0] - 200.0 / 80.0).abs() < 1e-5);
        let (v, i) = roads.type_mesh(7);
        assert_eq!((v.len(), i.len()), (4, 6));
        assert!(roads.type_mesh(1).1.is_empty());
    }

    /// Source-derived: columns follow the highest cell corner, and a bump keeps the
    /// columns around it.
    #[test]
    fn road_columns_follow_the_highest_cell_corner() {
        let mut objects = vec![];
        pair(&mut objects, [100.0, 300.0], [300.0, 300.0]);
        let mut map = flat(16);
        map.samples[30 * 80 + 20] = 80;
        let roads = Roads::load(road(), &objects, &map);
        let s = &roads.segments[0];
        assert!(s.vertices.len() > 4);
        let top = 80.0 * HEIGHT_SCALE + HEIGHT_SCALE / 8.0;
        assert!(
            s.vertices
                .iter()
                .any(|v| (v.position[2] - top).abs() < 1e-5)
        );
    }

    /// Source-derived insertCurveSegmentAt: a right-angle chain gets 30-degree curve
    /// pieces (three for 90 degrees) instead of a miter, and an angled corner is
    /// mitred.
    #[test]
    fn right_angle_chain_curves_and_angled_corner_miters() {
        let mut objects = vec![];
        pair(&mut objects, [100.0, 300.0], [300.0, 300.0]);
        pair(&mut objects, [300.0, 300.0], [300.0, 500.0]);
        let map = flat(0);
        let roads = Roads::load(road(), &objects, &map);
        let curves = roads
            .segments
            .iter()
            .filter(|s| s.kind == Corner::Curve)
            .count();
        assert_eq!(
            curves,
            3,
            "{:?}",
            roads.segments.iter().map(|s| s.kind).collect::<Vec<_>>()
        );
        assert!(roads.segments.iter().all(|s| !s.vertices.is_empty()));
        objects[2].flags |= ROAD_CORNER_ANGLED;
        objects[0].flags |= ROAD_CORNER_ANGLED;
        objects[1].flags |= ROAD_CORNER_ANGLED;
        objects[3].flags |= ROAD_CORNER_ANGLED;
        let angled = Roads::load(road(), &objects, &map);
        assert!(angled.segments.iter().all(|s| s.kind == Corner::Segment));
    }

    /// Source-derived insertTee/insert4Way: three pieces meeting at right angles make
    /// a TEE, four make a FOUR_WAY with the symmetric width.
    #[test]
    fn three_and_four_way_meetings_become_tee_and_four_way_pieces() {
        let map = flat(0);
        let c = [300.0, 300.0];
        let mut objects = vec![];
        pair(&mut objects, [100.0, 300.0], c);
        pair(&mut objects, c, [500.0, 300.0]);
        pair(&mut objects, c, [300.0, 500.0]);
        let tee = Roads::load(road(), &objects, &map);
        assert_eq!(
            tee.segments
                .iter()
                .filter(|s| s.kind == Corner::Tee)
                .count(),
            1
        );
        pair(&mut objects, c, [300.0, 100.0]);
        let four = Roads::load(road(), &objects, &map);
        let f: Vec<&Segment> = four
            .segments
            .iter()
            .filter(|s| s.kind == Corner::FourWay)
            .collect();
        assert_eq!(f.len(), 1);
        assert_eq!(f[0].width_in_texture, TEE_WIDTH);
        assert!(f[0].vertices.len() >= 4);
        // A Y: three arms 120 degrees apart.
        let mut y = vec![];
        for k in 0..3 {
            let a = k as f32 * 2.0 * PI / 3.0;
            pair(
                &mut y,
                c,
                [300.0 + 200.0 * a.cos(), 300.0 + 200.0 * a.sin()],
            );
        }
        let ys = Roads::load(road(), &y, &map);
        assert_eq!(
            ys.segments
                .iter()
                .filter(|s| s.kind == Corner::ThreeWayY)
                .count(),
            1
        );
    }

    /// Local integration: Tournament Desert's road pieces load against stock Roads.ini
    /// (DirtRoad4, Sidewalk, DirtPath1, GravelRoad) within the original limits.
    #[test]
    fn stock_tournament_desert_roads_build_within_limits() {
        let Some(install) = rgenerals_assets::install::local() else {
            return;
        };
        let mut session = rgenerals_scenario::Session::default();
        let vfs = session.mount(&install).unwrap();
        let catalog = Catalog::load(vfs).unwrap();
        let map = rgenerals_assets::map::load(vfs, "maps/tournament desert/tournament desert.map")
            .unwrap();
        let types = types(&catalog);
        let dirt = types.iter().find(|t| t.name == "DirtRoad4").unwrap();
        assert_eq!((dirt.width, dirt.width_in_texture), (52.0, 0.95));
        assert_eq!(types.last().unwrap().name, "TwoLane", "newRoad prepends");
        let (roads, textures) = load(&catalog, vfs, &map.terrain);
        assert!(roads.segments.len() > 70, "{}", roads.segments.len());
        let used: std::collections::BTreeSet<&str> = roads
            .segments
            .iter()
            .filter_map(|s| roads.types.iter().find(|t| t.id == s.id))
            .map(|t| t.name.as_str())
            .collect();
        for name in ["DirtRoad4", "Sidewalk", "DirtPath1", "GravelRoad"] {
            assert!(used.contains(name), "{used:?}");
        }
        assert!(roads.segments.iter().any(|s| s.kind == Corner::Curve));
        assert!(
            roads
                .segments
                .iter()
                .filter(|s| s.kind == Corner::Segment)
                .all(|s| !s.vertices.is_empty())
        );
        for (i, t) in roads.types.iter().enumerate() {
            let (v, idx) = roads.type_mesh(t.id);
            assert!(v.len() < MAX_VERTICES && idx.len() < MAX_INDICES);
            assert!(idx.iter().all(|&k| (k as usize) < v.len()));
            if used.contains(t.name.as_str()) {
                assert!(textures[i].is_some(), "{}", t.texture);
            }
        }
    }
}
