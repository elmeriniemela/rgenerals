//! `BezierSegment` / `BezFwdIterator` as DumbProjectileBehavior uses them. The
//! D3DX8 `D3DXVec4Transform`/`D3DXVec4Dot` library calls are bound with their
//! documented left-to-right float expressions (the original DLL is not available).
use serde::{Deserialize, Serialize};

type P3 = [f32; 3];

/// `BezierSegment::s_bezBasisMatrix` (row-major D3DXMATRIX).
const BASIS: [[f32; 4]; 4] = [
    [-1.0, 3.0, -3.0, 1.0],
    [3.0, -6.0, 3.0, 0.0],
    [-3.0, 3.0, 0.0, 0.0],
    [1.0, 0.0, 0.0, 0.0],
];

/// `D3DXVec4Transform(out, v, m)`: the row vector `v` times `m`.
fn transform(v: [f32; 4]) -> [f32; 4] {
    let mut out = [0.0; 4];
    for (j, o) in out.iter_mut().enumerate() {
        *o = v[0] * BASIS[0][j] + v[1] * BASIS[1][j] + v[2] * BASIS[2][j] + v[3] * BASIS[3][j];
    }
    out
}
fn dot(a: [f32; 4], b: [f32; 4]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2] + a[3] * b[3]
}
fn length(v: P3) -> f32 {
    (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt()
}
fn sub(a: P3, b: P3) -> P3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn scale(v: P3, s: f32) -> P3 {
    [v[0] * s, v[1] * s, v[2] * s]
}
fn add(v: P3, o: P3) -> P3 {
    [v[0] + o[0], v[1] + o[1], v[2] + o[2]]
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Segment(pub [P3; 4]);

impl Segment {
    /// `evaluateBezSegmentAtT`.
    pub fn evaluate(&self, t: f32) -> P3 {
        let basis = transform([t * t * t, t * t, t, 1.0]);
        let coordinate = |axis: usize| {
            dot(
                [
                    self.0[0][axis],
                    self.0[1][axis],
                    self.0[2][axis],
                    self.0[3][axis],
                ],
                basis,
            )
        };
        [coordinate(0), coordinate(1), coordinate(2)]
    }
    /// `splitSegmentAtT`.
    pub fn split(&self, t: f32) -> (Segment, Segment) {
        let p = &self.0;
        let p0p1 = sub(p[1], p[0]);
        let p1p2 = sub(p[2], p[1]);
        let p2p3 = sub(p[3], p[2]);
        let p0p1 = add(scale(p0p1, t), p[0]);
        let p1p2 = add(scale(p1p2, t), p[1]);
        let p2p3 = add(scale(p2p3, t), p[2]);
        let left = sub(p1p2, p0p1);
        let right = sub(p2p3, p1p2);
        let tri_left = add(scale(left, t), p0p1);
        let tri_right = add(scale(right, t), p1p2);
        let middle = self.evaluate(t);
        (
            Segment([p[0], p0p1, tri_left, middle]),
            Segment([middle, tri_right, p2p3, p[3]]),
        )
    }
    /// `getApproximateLength`; the header default tolerance is `USUAL_TOLERANCE`.
    pub fn approximate_length(&self, tolerance: f32) -> f32 {
        let p = &self.0;
        let length0 = length(sub(p[3], p[0]));
        let length1 = length(sub(p[1], p[0])) + length(sub(p[2], p[1])) + length(sub(p[3], p[2]));
        if length1 - length0 > tolerance {
            let (a, b) = self.split(0.5);
            return a.approximate_length(tolerance) + b.approximate_length(tolerance);
        }
        (length0 + length1) / 2.0
    }
    /// `getSegmentPoints`: a forward-difference walk of `steps` points. The
    /// original's `start` leaves the current point at the origin when `steps <= 1`.
    pub fn points(&self, steps: i32) -> Vec<P3> {
        let count = steps.max(0) as usize;
        let mut out = Vec::with_capacity(count);
        let mut current = [0.0f32; 3];
        let mut dq = [0.0f32; 3];
        let mut ddq = [0.0f32; 3];
        let mut dddq = [0.0f32; 3];
        if steps > 1 {
            let d = 1.0f32 / (steps - 1) as f32;
            let d2 = d * d;
            let d3 = d * d2;
            let c = |axis: usize| {
                transform([
                    self.0[0][axis],
                    self.0[1][axis],
                    self.0[2][axis],
                    self.0[3][axis],
                ])
            };
            current = self.0[0];
            for axis in (0..3).rev() {
                let [a, b, c, _] = c(axis);
                dq[axis] = a * d3 + b * d2 + c * d;
                ddq[axis] = 6.0 * a * d3 + 2.0 * b * d2;
                dddq[axis] = 6.0 * a * d3;
            }
        }
        for _ in 0..count {
            out.push(current);
            current = add(current, dq);
            dq = add(dq, ddq);
            ddq = add(ddq, dddq);
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_straight_curve_walks_between_its_endpoints() {
        let curve = Segment([[0.0; 3], [1.0; 3], [2.0; 3], [3.0; 3]]);
        let points = curve.points(4);
        assert_eq!(points.len(), 4);
        assert_eq!(points[0], [0.0; 3]);
        assert!((points[3][0] - 3.0).abs() < 1e-5);
        assert!((curve.approximate_length(1.0) - 3.0 * 3f32.sqrt()).abs() < 1e-4);
    }

    #[test]
    fn one_step_keeps_the_original_zero_start_quirk() {
        let curve = Segment([[5.0; 3], [6.0; 3], [7.0; 3], [8.0; 3]]);
        assert_eq!(curve.points(1), vec![[0.0; 3]]);
        assert!(curve.points(0).is_empty());
    }
}
