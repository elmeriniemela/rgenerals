//! The THRUST locomotor's 3D vector helpers: `tryToRotateVector3D`,
//! `calcDirectionToApplyThrust` and `Matrix3D::buildTransformMatrix`, with the
//! original float evaluation order. The controller itself lives in `locomotor.rs`.
use crate::terrain::inv_sqrt;
use rgenerals_compat::numeric::acos;

pub type V3 = [f32; 3];

pub fn length2(v: V3) -> f32 {
    v[0] * v[0] + v[1] * v[1] + v[2] * v[2]
}
fn dot(a: V3, b: V3) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
/// `Vector3::Normalize` (x86 `Inv_Sqrt`).
pub fn normalize(v: V3) -> V3 {
    let len2 = length2(v);
    if len2 != 0.0 {
        let inverse = inv_sqrt(len2);
        [v[0] * inverse, v[1] * inverse, v[2] * inverse]
    } else {
        v
    }
}
fn nearly_zero(a: f32) -> bool {
    a.abs() < 0.001
}
/// `Matrix3D(axis, angle).Rotate_Vector(v)`.
fn rotate_about(axis: V3, angle: f32, v: V3) -> V3 {
    let (c, s) = (
        rgenerals_compat::numeric::cos(angle),
        rgenerals_compat::numeric::sin(angle),
    );
    let row0 = [
        axis[0] * axis[0] + c * (1.0 - axis[0] * axis[0]),
        axis[0] * axis[1] * (1.0 - c) - axis[2] * s,
        axis[2] * axis[0] * (1.0 - c) + axis[1] * s,
    ];
    let row1 = [
        axis[0] * axis[1] * (1.0 - c) + axis[2] * s,
        axis[1] * axis[1] + c * (1.0 - axis[1] * axis[1]),
        axis[1] * axis[2] * (1.0 - c) - axis[0] * s,
    ];
    let row2 = [
        axis[2] * axis[0] * (1.0 - c) - axis[1] * s,
        axis[1] * axis[2] * (1.0 - c) + axis[0] * s,
        axis[2] * axis[2] + c * (1.0 - axis[2] * axis[2]),
    ];
    [dot(row0, v), dot(row1, v), dot(row2, v)]
}
/// `tryToRotateVector3D`: the angle turned and the resulting direction.
pub fn try_to_rotate(mut max_angle: f32, in_cur: V3, in_goal: V3) -> (f32, V3) {
    if nearly_zero(max_angle) {
        return (0.0, in_cur);
    }
    let cur = normalize(in_cur);
    let goal = normalize(in_goal);
    let cosine = dot(cur, goal);
    let mut between = acos(cosine.clamp(-1.0, 1.0));
    if max_angle < 0.0 {
        max_angle = -max_angle * between;
        if nearly_zero(max_angle) {
            return (0.0, in_cur);
        }
    }
    if between.abs() <= max_angle {
        return (between, goal);
    }
    let cross = normalize([
        cur[1] * goal[2] - cur[2] * goal[1],
        cur[2] * goal[0] - cur[0] * goal[2],
        cur[0] * goal[1] - cur[1] * goal[0],
    ]);
    between = max_angle;
    (between, rotate_about(cross, between, cur))
}
/// `calcDirectionToApplyThrust`; `forward` is the transform's X vector.
pub fn thrust_direction(
    position: V3,
    forward: V3,
    velocity: V3,
    gravity: f32,
    goal: V3,
    max_accel: f32,
) -> V3 {
    let to_goal = [
        goal[0] - position[0],
        goal[1] - position[1],
        goal[2] - position[2],
    ];
    if nearly_zero(length2(to_goal)) {
        return forward;
    }
    let mut cur = velocity;
    cur[2] += gravity;
    let distance = length2(to_goal).sqrt();
    let cur_squared = length2(cur);
    let cur_magnitude = cur_squared.sqrt();
    let denominator = cur_squared - max_accel * max_accel;
    if !nearly_zero(denominator) {
        let mut t = (distance * (cur_magnitude + max_accel)) / denominator;
        let t2 = (distance * (cur_magnitude - max_accel)) / denominator;
        if t >= 0.0 || t2 >= 0.0 {
            if t < 0.0 || (t2 >= 0.0 && t2 < t) {
                t = t2;
            }
            if !nearly_zero(t) {
                return normalize([
                    (to_goal[0] / t) - cur[0],
                    (to_goal[1] / t) - cur[1],
                    (to_goal[2] / t) - cur[2],
                ]);
            }
        }
    }
    normalize(to_goal)
}
/// `buildTransformMatrix`'s X column and `Get_Z_Rotation` for a unit direction.
pub fn oriented(direction: V3) -> (V3, f32) {
    let xy = (direction[0] * direction[0] + direction[1] * direction[1]).sqrt();
    let (sinp, cosp) = (direction[2], xy);
    let (siny, cosy) = if xy != 0.0 {
        (direction[1] / xy, direction[0] / xy)
    } else {
        (0.0, 1.0)
    };
    // Rotate_Z(siny, cosy) on the identity, then Rotate_Y(-sinp, cosp).
    let s = -sinp;
    let x = [
        cosp * cosy - s * 0.0,
        cosp * siny - s * 0.0,
        0.0 * cosp - s * 1.0,
    ];
    (x, rgenerals_compat::numeric::atan2(x[1], x[0]))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rotation_is_limited_by_the_maximum_angle() {
        let (angle, dir) = try_to_rotate(0.1, [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]);
        assert_eq!(angle, 0.1);
        assert!(
            (dir[0] - rgenerals_compat::numeric::cos(0.1f32)).abs() < 1e-6
                && (dir[1] - rgenerals_compat::numeric::sin(0.1f32)).abs() < 1e-6
        );
        let (angle, dir) = try_to_rotate(2.0, [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]);
        assert!((angle - std::f32::consts::FRAC_PI_2).abs() < 1e-6);
        // Inv_Sqrt is an approximation: the unit vector is not exactly 1.
        assert!((dir[1] - 1.0).abs() < 1e-6 && dir[0] == 0.0);
        assert_eq!(try_to_rotate(0.0, [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]).0, 0.0);
    }
    #[test]
    fn thrust_points_at_a_still_goal() {
        let dir = thrust_direction(
            [0.0; 3],
            [1.0, 0.0, 0.0],
            [0.0; 3],
            0.0,
            [0.0, 10.0, 0.0],
            5.0,
        );
        assert!((dir[1] - 1.0).abs() < 1e-6);
    }
    #[test]
    fn oriented_matches_the_direction() {
        let (x, yaw) = oriented(normalize([1.0, 1.0, 1.0]));
        assert!((x[2] - 0.57735).abs() < 1e-4);
        assert!((yaw - std::f32::consts::FRAC_PI_4).abs() < 1e-4);
    }
}
