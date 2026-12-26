//! The WWMath `Matrix3D` 3x4 operations the weapon launch path uses, with the
//! original float evaluation order (`NO_ALLOW_TEMPORARIES` variants).
use serde::{Deserialize, Serialize};

/// Rows of the 3x4 matrix; the last column is the translation.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Matrix(pub [[f32; 4]; 3]);

pub const IDENTITY: Matrix = Matrix([
    [1.0, 0.0, 0.0, 0.0],
    [0.0, 1.0, 0.0, 0.0],
    [0.0, 0.0, 1.0, 0.0],
]);

/// `submul`: row.X * tmp1 + row.Y * tmp2 + row.Z * tmp3.
fn submul(row: &[f32; 4], t1: f32, t2: f32, t3: f32) -> f32 {
    row[0] * t1 + row[1] * t2 + row[2] * t3
}

impl Matrix {
    /// Yaw-only object transform: `Matrix3D::Rotate_Z` on the identity, then the
    /// translation (what `Thing::setTransformMatrix` holds for a ground vehicle).
    pub fn from_yaw(position: [f32; 3], yaw: f32) -> Self {
        let (s, c) = (
            rgenerals_compat::numeric::sin(yaw),
            rgenerals_compat::numeric::cos(yaw),
        );
        Self([
            [c, -s, 0.0, position[0]],
            [s, c, 0.0, position[1]],
            [0.0, 0.0, 1.0, position[2]],
        ])
    }
    pub fn translation(&self) -> [f32; 3] {
        [self.0[0][3], self.0[1][3], self.0[2][3]]
    }
    /// `Matrix3D::Translate`: post-multiply by a translation.
    pub fn translate(&mut self, x: f32, y: f32, z: f32) {
        for row in &mut self.0 {
            row[3] += row[0] * x + row[1] * y + row[2] * z;
        }
    }
    /// `Matrix3D::Pre_Rotate_Z` (translation column included).
    pub fn pre_rotate_z(&mut self, theta: f32) {
        let (c, s) = (
            rgenerals_compat::numeric::cos(theta),
            rgenerals_compat::numeric::sin(theta),
        );
        for column in 0..4 {
            let (a, b) = (self.0[0][column], self.0[1][column]);
            self.0[0][column] = c * a - s * b;
            self.0[1][column] = s * a + c * b;
        }
    }
    /// `Matrix3D::Pre_Rotate_Y` (translation column included).
    pub fn pre_rotate_y(&mut self, theta: f32) {
        let (c, s) = (
            rgenerals_compat::numeric::cos(theta),
            rgenerals_compat::numeric::sin(theta),
        );
        for column in 0..4 {
            let (a, b) = (self.0[0][column], self.0[2][column]);
            self.0[0][column] = c * a + s * b;
            self.0[2][column] = -s * a + c * b;
        }
    }
    /// `Matrix3D::In_Place_Pre_Rotate_Z`: the rotation part only.
    pub fn in_place_pre_rotate_z(&mut self, theta: f32) {
        let (c, s) = (
            rgenerals_compat::numeric::cos(theta),
            rgenerals_compat::numeric::sin(theta),
        );
        for column in 0..3 {
            let (a, b) = (self.0[0][column], self.0[1][column]);
            self.0[0][column] = c * a - s * b;
            self.0[1][column] = s * a + c * b;
        }
    }
    /// `Matrix3D::In_Place_Pre_Rotate_Y`: the rotation part only.
    pub fn in_place_pre_rotate_y(&mut self, theta: f32) {
        let (c, s) = (
            rgenerals_compat::numeric::cos(theta),
            rgenerals_compat::numeric::sin(theta),
        );
        for column in 0..3 {
            let (a, b) = (self.0[0][column], self.0[2][column]);
            self.0[0][column] = c * a + s * b;
            self.0[2][column] = -s * a + c * b;
        }
    }
    /// `Matrix3D::Rotate_X`: post-multiply by a rotation about X (rotation columns only).
    pub fn rotate_x(&mut self, theta: f32) {
        let (s, c) = (
            rgenerals_compat::numeric::sin(theta),
            rgenerals_compat::numeric::cos(theta),
        );
        for row in &mut self.0 {
            let (a, b) = (row[1], row[2]);
            row[1] = c * a + s * b;
            row[2] = -s * a + c * b;
        }
    }
    /// `Matrix3D::Rotate_Y`.
    pub fn rotate_y(&mut self, theta: f32) {
        let (s, c) = (
            rgenerals_compat::numeric::sin(theta),
            rgenerals_compat::numeric::cos(theta),
        );
        for row in &mut self.0 {
            let (a, b) = (row[0], row[2]);
            row[0] = c * a - s * b;
            row[2] = s * a + c * b;
        }
    }
    /// `Matrix3D::Rotate_Z`.
    pub fn rotate_z(&mut self, theta: f32) {
        let (s, c) = (
            rgenerals_compat::numeric::sin(theta),
            rgenerals_compat::numeric::cos(theta),
        );
        for row in &mut self.0 {
            let (a, b) = (row[0], row[1]);
            row[0] = c * a + s * b;
            row[1] = -s * a + c * b;
        }
    }
    /// `Matrix3D::In_Place_Pre_Rotate_X`: the rotation part only.
    pub fn in_place_pre_rotate_x(&mut self, theta: f32) {
        let (c, s) = (
            rgenerals_compat::numeric::cos(theta),
            rgenerals_compat::numeric::sin(theta),
        );
        for column in 0..3 {
            let (a, b) = (self.0[1][column], self.0[2][column]);
            self.0[1][column] = c * a - s * b;
            self.0[2][column] = s * a + c * b;
        }
    }
    /// `Matrix3D::Rotate_Vector`: the 3x3 part applied to a vector.
    pub fn rotate_vector(&self, v: [f32; 3]) -> [f32; 3] {
        let r = &self.0;
        [
            r[0][0] * v[0] + r[0][1] * v[1] + r[0][2] * v[2],
            r[1][0] * v[0] + r[1][1] * v[1] + r[1][2] * v[2],
            r[2][0] * v[0] + r[2][1] * v[1] + r[2][2] * v[2],
        ]
    }
    /// `Matrix3D::Get_Z_Rotation`.
    pub fn z_rotation(&self) -> f32 {
        rgenerals_compat::numeric::atan2(self.0[1][0], self.0[0][0])
    }
    /// `Matrix3D::Get_Z_Vector`.
    pub fn z_vector(&self) -> [f32; 3] {
        [self.0[0][2], self.0[1][2], self.0[2][2]]
    }
    /// `this = a * b`.
    pub fn mul(a: &Matrix, b: &Matrix) -> Matrix {
        let mut out = [[0.0f32; 4]; 3];
        for (row, result) in out.iter_mut().enumerate() {
            for (column, value) in result.iter_mut().enumerate() {
                let (t1, t2, t3) = (b.0[0][column], b.0[1][column], b.0[2][column]);
                *value = submul(&a.0[row], t1, t2, t3);
                if column == 3 {
                    *value += a.0[row][3];
                }
            }
        }
        Matrix(out)
    }
    /// `this = this * that` (`postMul`, `AVOID_TEMP_IN_POSTMUL`).
    pub fn post_mul(&mut self, that: &Matrix) {
        for row in 0..3 {
            let r = self.0[row];
            let x = submul(&r, that.0[0][0], that.0[1][0], that.0[2][0]);
            let y = submul(&r, that.0[0][1], that.0[1][1], that.0[2][1]);
            let z = submul(&r, that.0[0][2], that.0[1][2], that.0[2][2]);
            let w = submul(&r, that.0[0][3], that.0[1][3], that.0[2][3]);
            self.0[row] = [x, y, z, r[3] + w];
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identity_is_neutral_and_translation_reads_back() {
        let m = Matrix::from_yaw([1.0, 2.0, 3.0], 0.5);
        assert_eq!(Matrix::mul(&IDENTITY, &m), m);
        let mut p = m;
        p.post_mul(&IDENTITY);
        assert_eq!(p, m);
        assert_eq!(m.translation(), [1.0, 2.0, 3.0]);
    }
}
