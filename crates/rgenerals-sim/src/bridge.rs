//! TerrainLogic's Bridge: the rectangle a map bridge covers, its deck height and the
//! cell tests PathfindLayer classifies bridge layers with (TerrainLogic.cpp).
use serde::{Deserialize, Serialize};

/// PATHFIND_CELL_SIZE_F.
const CELL: f32 = 10.0;
/// AIPathfind.h LAYER_Z_CLOSE_ENOUGH_F.
pub const LAYER_Z_CLOSE_ENOUGH: f32 = 10.0;

/// BridgeInfo's ends and corners (from W3DBridge::getBridgeInfo).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Info {
    pub from: [f32; 3],
    pub to: [f32; 3],
    pub width: f32,
    pub from_left: [f32; 3],
    pub from_right: [f32; 3],
    pub to_left: [f32; 3],
    pub to_right: [f32; 3],
}
impl Info {
    /// Bridge::Bridge(Object*): a landmark bridge's box geometry (major radius
    /// along the length, minor across) around its position, all at its height.
    pub fn landmark(pos: [f32; 3], angle: f32, major: f32, minor: f32) -> Self {
        let (c, s) = (
            rgenerals_compat::numeric::cos(angle),
            rgenerals_compat::numeric::sin(angle),
        );
        let (x, y) = (major, minor);
        let from_left = [pos[0] - x * c - y * s, pos[1] + y * c - x * s, pos[2]];
        let to_left = [pos[0] + x * c - y * s, pos[1] + y * c + x * s, pos[2]];
        let from_right = [pos[0] - x * c + y * s, pos[1] - y * c - x * s, pos[2]];
        let to_right = [pos[0] + x * c + y * s, pos[1] - y * c + x * s, pos[2]];
        let mid = |a: [f32; 3], b: [f32; 3]| std::array::from_fn(|k| (a[k] + b[k]) / 2.0);
        Self {
            from: mid(from_left, from_right),
            to: mid(to_left, to_right),
            width: 2.0 * minor,
            from_left,
            from_right,
            to_left,
            to_right,
        }
    }
}
/// A Region2D (lo, hi).
pub type Region = ([f32; 2], [f32; 2]);

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Bridge {
    pub info: Info,
    pub bounds: Region,
    /// The PathfindLayerEnum `Pathfinder::addBridge` assigned.
    pub layer: u8,
    /// BridgeInfo::bridgeObjectID: the GenericBridge object.
    pub object: Option<u32>,
}
impl Bridge {
    /// Bridge::Bridge(BridgeInfo&): bounds over the four corners.
    pub fn new(info: Info) -> Self {
        let corners = [info.from_left, info.from_right, info.to_left, info.to_right];
        let mut lo = [info.from_left[0], info.from_left[1]];
        let mut hi = lo;
        for c in &corners[1..] {
            for k in 0..2 {
                lo[k] = lo[k].min(c[k]);
                hi[k] = hi[k].max(c[k]);
            }
        }
        Self {
            info,
            bounds: (lo, hi),
            layer: 1,
            object: None,
        }
    }
    /// Bridge::isPointOnBridge: inside the bounds and either corner triangle.
    pub fn contains(&self, p: [f32; 2]) -> bool {
        let (lo, hi) = self.bounds;
        if p[0] < lo[0] || p[0] > hi[0] || p[1] < lo[1] || p[1] > hi[1] {
            return false;
        }
        let i = &self.info;
        let xy = |c: [f32; 3]| [c[0], c[1]];
        point_in_triangle(xy(i.from_left), xy(i.from_right), xy(i.to_left), p)
            || point_in_triangle(xy(i.from_right), xy(i.to_left), xy(i.to_right), p)
    }
    /// Bridge::getBridgeHeight: the plane through fromLeft, fromRight and toLeft,
    /// intersected by a vertical segment from z = 0 to 1000.
    pub fn height(&self, p: [f32; 2]) -> (f32, [f32; 3]) {
        let i = &self.info;
        let sub = |a: [f32; 3], b: [f32; 3]| [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
        let (a, b) = (sub(i.from_right, i.from_left), sub(i.to_left, i.from_left));
        let n = [
            a[1] * b[2] - a[2] * b[1],
            a[2] * b[0] - a[0] * b[2],
            a[0] * b[1] - a[1] * b[0],
        ];
        let len = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
        let n = n.map(|c| c / len);
        let d = n[0] * i.from_left[0] + n[1] * i.from_left[1] + n[2] * i.from_left[2];
        const FACTOR: f32 = 1000.0;
        let t = (d - (n[0] * p[0] + n[1] * p[1])) / (n[2] * FACTOR);
        (t * FACTOR, n)
    }
    /// The unit end direction (fromLeft to fromRight) scaled by `scale`.
    fn end_vector(&self, scale: f32) -> [f32; 2] {
        let i = &self.info;
        let v = [
            i.from_right[0] - i.from_left[0],
            i.from_right[1] - i.from_left[1],
            i.from_right[2] - i.from_left[2],
        ];
        let l = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
        [v[0] / l * scale, v[1] / l * scale]
    }
    /// Bridge::isCellOnEnd: either end line, pulled in one cell from each corner.
    pub fn cell_on_end(&self, cell: &Region) -> bool {
        let e = self.end_vector(CELL);
        let i = &self.info;
        let at = |c: [f32; 3], s: f32| [c[0] + e[0] * s, c[1] + e[1] * s];
        line_in_region(at(i.from_left, 1.0), at(i.from_right, -1.0), cell)
            || line_in_region(at(i.to_left, 1.0), at(i.to_right, -1.0), cell)
    }
    /// Bridge::isCellOnSide: the side lines pushed out by 0.51 cells, then 1.02.
    pub fn cell_on_side(&self, cell: &Region) -> bool {
        let e = self.end_vector(CELL * 0.51);
        let i = &self.info;
        let at = |c: [f32; 3], s: f32| [c[0] + e[0] * s, c[1] + e[1] * s];
        for s in [1.0, 2.0] {
            if line_in_region(at(i.from_left, -s), at(i.to_left, -s), cell)
                || line_in_region(at(i.from_right, s), at(i.to_right, s), cell)
            {
                return true;
            }
        }
        false
    }
    /// Bridge::isCellEntryPoint: the end lines moved half a cell off the bridge and
    /// pulled in one cell from each corner.
    pub fn cell_entry_point(&self, cell: &Region) -> bool {
        let e = self.end_vector(CELL);
        let i = &self.info;
        let v = [
            i.to[0] - i.from[0],
            i.to[1] - i.from[1],
            i.to[2] - i.from[2],
        ];
        let l = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
        let b = [v[0] / l * CELL / 2.0, v[1] / l * CELL / 2.0];
        let at = |c: [f32; 3], sb: f32, se: f32| {
            [c[0] + b[0] * sb + e[0] * se, c[1] + b[1] * sb + e[1] * se]
        };
        line_in_region(
            at(i.from_left, -1.0, 1.0),
            at(i.from_right, -1.0, -1.0),
            cell,
        ) || line_in_region(at(i.to_left, 1.0, 1.0), at(i.to_right, 1.0, -1.0), cell)
    }
}

/// WWMath Point_In_Triangle_2D (edges count as inside).
fn point_in_triangle(p0: [f32; 2], p1: [f32; 2], p2: [f32; 2], t: [f32; 2]) -> bool {
    let sub = |a: [f32; 2], b: [f32; 2]| [a[0] - b[0], a[1] - b[1]];
    let perp = |a: [f32; 2], b: [f32; 2]| a[0] * b[1] - a[1] * b[0];
    let (p0p1, p1p2, p2p0) = (sub(p1, p0), sub(p2, p1), sub(p0, p2));
    let area = perp(p0p1, sub(p2, p0));
    if area != 0.0 {
        let side = if area > 0.0 { 1.0 } else { -1.0 };
        return perp(p0p1, sub(t, p0)) * side >= 0.0
            && perp(p1p2, sub(t, p1)) * side >= 0.0
            && perp(p2p0, sub(t, p2)) * side >= 0.0;
    }
    // Degenerate corners never occur for a bridge with width and length.
    false
}

/// TerrainLogic.cpp LineInRegion: Cohen-Sutherland clipping of p1-p2 to the region.
pub fn line_in_region(p1: [f32; 2], p2: [f32; 2], region: &Region) -> bool {
    const LEFT: u8 = 1;
    const RIGHT: u8 = 2;
    const BOTTOM: u8 = 4;
    const TOP: u8 = 8;
    let ([left, top], [right, bottom]) = *region;
    let ([mut x1, mut y1], [mut x2, mut y2]) = (p1, p2);
    let code = |x: f32, y: f32| {
        let mut c = if x < left {
            LEFT
        } else if x > right {
            RIGHT
        } else {
            0
        };
        if y < top {
            c |= TOP;
        } else if y > bottom {
            c |= BOTTOM;
        }
        c
    };
    let (c1, c2) = (code(x1, y1), code(x2, y2));
    if c1 | c2 == 0 {
        return true;
    }
    if c1 & c2 != 0 {
        return false;
    }
    if c1 != 0 {
        if c1 & TOP != 0 {
            let diff = y2 - y1;
            if diff == 0.0 {
                return false;
            }
            x1 += (x2 - x1) * (top - y1) / diff;
            y1 = top;
        } else if c1 & BOTTOM != 0 {
            let diff = y2 - y1;
            if diff == 0.0 {
                return false;
            }
            x1 += (x2 - x1) * (bottom - y1) / diff;
            y1 = bottom;
        }
        if x1 > right {
            let diff = x2 - x1;
            if diff == 0.0 {
                return false;
            }
            y1 += (y2 - y1) * (right - x1) / diff;
            x1 = right;
        } else if x1 < left {
            let diff = x2 - x1;
            if diff == 0.0 {
                return false;
            }
            y1 += (y2 - y1) * (left - x1) / diff;
            x1 = left;
        }
    }
    if c2 != 0 {
        // The original measures the second point's clip from the clipped first point.
        if c2 & TOP != 0 {
            let diff = y2 - y1;
            if diff == 0.0 {
                return false;
            }
            x2 += (x2 - x1) * (top - y2) / diff;
            y2 = top;
        } else if c2 & BOTTOM != 0 {
            let diff = y2 - y1;
            if diff == 0.0 {
                return false;
            }
            x2 += (x2 - x1) * (bottom - y2) / diff;
            y2 = bottom;
        }
        if x2 > right {
            let diff = x2 - x1;
            if diff == 0.0 {
                return false;
            }
            y2 += (y2 - y1) * (right - x2) / diff;
            x2 = right;
        } else if x2 < left {
            let diff = x2 - x1;
            if diff == 0.0 {
                return false;
            }
            y2 += (y2 - y1) * (left - x2) / diff;
            x2 = left;
        }
    }
    (left..=right).contains(&x1)
        && (top..=bottom).contains(&y1)
        && (left..=right).contains(&x2)
        && (top..=bottom).contains(&y2)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bridge() -> Bridge {
        // A 100-long, 40-wide bridge along +x rising from z 10 to 20.
        Bridge::new(Info {
            from: [0.0, 0.0, 10.0],
            to: [100.0, 0.0, 20.0],
            width: 40.0,
            from_left: [0.0, 20.0, 10.0],
            from_right: [0.0, -20.0, 10.0],
            to_left: [100.0, 20.0, 20.0],
            to_right: [100.0, -20.0, 20.0],
        })
    }

    /// Source-derived: isPointOnBridge's corner triangles, getBridgeHeight's plane and
    /// the end, side and entry cell tests PathfindLayer::classifyLayerMapCell uses.
    #[test]
    fn bridge_cells_and_heights_follow_terrain_logic() {
        let b = bridge();
        assert!(b.contains([50.0, 0.0]) && b.contains([0.0, 20.0]));
        assert!(!b.contains([50.0, 21.0]) && !b.contains([-1.0, 0.0]));
        let (h, n) = b.height([50.0, 0.0]);
        assert!((h - 15.0).abs() < 1e-4 && n[2].abs() > 0.99);
        let cell = |x: f32, y: f32| ([x, y], [x + CELL, y + CELL]);
        // The from end line runs x = 0 from y 10 to -10 (pulled in a cell).
        assert!(b.cell_on_end(&cell(-5.0, 0.0)));
        assert!(!b.cell_on_end(&cell(-5.0, 15.0)));
        // Side lines sit 5.1 and 10.2 outside the left/right edges.
        assert!(b.cell_on_side(&cell(50.0, 21.0)) && b.cell_on_side(&cell(50.0, -31.0)));
        assert!(!b.cell_on_side(&cell(50.0, 0.0)));
        // Entry lines sit half a cell beyond each end.
        assert!(b.cell_entry_point(&cell(-8.0, 0.0)) && b.cell_entry_point(&cell(101.0, -5.0)));
        assert!(!b.cell_entry_point(&cell(50.0, 0.0)));
        assert!(!line_in_region([0.0, 0.0], [10.0, 0.0], &cell(20.0, 20.0)));
    }
}
