use tracing::{instrument, trace};

#[derive(Debug)]
pub enum RotationDirection {
    Left,
    Right,
}

/// Clockwise rotation in quarter turns. Mirrored EXIF orientations are not
/// supported (yet).
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum Rotation {
    #[default]
    R0,
    R90,
    R180,
    R270,
}

impl Rotation {
    const ALL: [Self; 4] = [Self::R0, Self::R90, Self::R180, Self::R270];

    /// Maps the EXIF Orientation tag (0x0112) to the clockwise rotation needed
    /// to display the image upright. Missing, mirrored (2, 4, 5, 7) and
    /// invalid values fall back to `R0`.
    #[must_use]
    pub fn from_exif(orientation: Option<u16>) -> Self {
        match orientation {
            Some(3) => Self::R180,
            Some(6) => Self::R90,
            Some(8) => Self::R270,
            _ => Self::R0,
        }
    }

    #[must_use]
    pub fn quarter_turns(self) -> u8 {
        self as u8
    }

    #[must_use]
    pub fn degrees(self) -> u16 {
        u16::from(self.quarter_turns()) * 90
    }

    /// Apply `other` after `self`.
    #[must_use]
    pub fn then(self, other: Self) -> Self {
        Self::ALL[usize::from((self.quarter_turns() + other.quarter_turns()) % 4)]
    }

    /// Column-major 2×2 matrix (`[col0, col1]`, matching WGSL `mat2x2<f32>`)
    /// that rotates the quad positions clockwise on screen in y-up NDC.
    /// Applied to positions, not texture coordinates — on UVs (y-down) it
    /// would rotate the other way.
    #[must_use]
    pub fn to_matrix(self) -> [[f32; 2]; 2] {
        match self {
            Self::R0 => [[1.0, 0.0], [0.0, 1.0]],
            Self::R90 => [[0.0, -1.0], [1.0, 0.0]],
            Self::R180 => [[-1.0, 0.0], [0.0, -1.0]],
            Self::R270 => [[0.0, 1.0], [-1.0, 0.0]],
        }
    }

    /// True for 90° and 270°, where width and height trade places.
    #[must_use]
    pub fn swaps_dims(self) -> bool {
        matches!(self, Self::R90 | Self::R270)
    }
}

#[derive(Debug)]
pub struct Viewport {
    pub target_size: (u32, u32),
    pub zoom: f64,
    pub center: (f64, f64),
    pub rotation: Rotation,
}

impl Viewport {
    #[instrument(level = "trace", skip(self,))]
    pub fn rotate(&mut self, direction: &RotationDirection) {
        let step = match direction {
            RotationDirection::Left => Rotation::R270,
            RotationDirection::Right => Rotation::R90,
        };
        self.rotation = self.rotation.then(step);
    }

    #[instrument(level = "trace", skip(self,))]
    pub fn reset(&mut self) {
        self.center();
        self.zoom = 1.0;
    }

    #[instrument(level = "trace", skip(self,))]
    pub fn center(&mut self) {
        self.center = (0.0, 0.0);
    }

    #[instrument(level = "trace", skip(self,))]
    pub fn resize(&mut self, width: u32, height: u32) {
        self.target_size = (width, height);
    }

    #[instrument(level = "trace", skip(self,))]
    pub fn move_pixel(&mut self, pixels: (f64, f64)) {
        let aspect = pixel_to_windows(self.target_size);
        let delta = (pixels.0 * aspect.0, -pixels.1 * aspect.1);
        self.move_relative(delta);
    }

    #[instrument(level = "trace", skip(self,))]
    pub fn move_relative(&mut self, delta: (f64, f64)) {
        self.center.0 += delta.0;
        self.center.1 += delta.1;
    }

    #[instrument(level = "trace", skip(self,))]
    pub fn move_to_pixel(&mut self, pixels: (f64, f64)) {
        let aspect = pixel_to_windows(self.target_size);
        let delta = (pixels.0 * aspect.0, pixels.1 * aspect.1);
        self.move_absolute(delta);
    }

    #[instrument(level = "trace", skip(self,))]
    pub fn move_absolute(&mut self, delta: (f64, f64)) {
        self.center.0 = delta.0;
        self.center.1 = -delta.1;
    }

    #[instrument(level = "trace", skip(self))]
    pub fn zoom(&mut self, delta: f64, zoom_point: (f64, f64)) {
        let lower_limit = 0.5;
        let upper_limit = 10.0;
        let old_zoom = self.zoom;
        self.zoom = (self.zoom + delta * 0.1).clamp(lower_limit, upper_limit);

        if self.zoom <= lower_limit {
            self.center.0 = 0.0;
            self.center.1 = 0.0;
            return;
        }
        let aspect = pixel_to_windows(self.target_size);
        let point = (zoom_point.0 * aspect.0 - 1.0, 1.0 - zoom_point.1 * aspect.1);

        let factor = self.zoom / old_zoom;
        self.center.0 = point.0 - (point.0 - self.center.0) * factor;
        self.center.1 = point.1 - (point.1 - self.center.1) * factor;
        trace!(self.zoom, "scale");
    }
}

impl Default for Viewport {
    fn default() -> Self {
        Self { target_size: (0, 0), zoom: 1.0, center: (0.0, 0.0), rotation: Rotation::R0 }
    }
}

fn pixel_to_windows((win_w, win_h): (u32, u32)) -> (f64, f64) {
    (2.0 / f64::from(win_w), 2.0 / f64::from(win_h))
}

#[cfg(test)]
#[expect(clippy::float_cmp, reason = "rotation matrices and untouched fields are exact")]
mod tests {
    use super::*;

    type Mat2 = [[f32; 2]; 2];

    /// `M · v` for a column-major matrix (`m[col][row]`).
    fn apply(m: Mat2, v: [f32; 2]) -> [f32; 2] {
        [m[0][0] * v[0] + m[1][0] * v[1], m[0][1] * v[0] + m[1][1] * v[1]]
    }

    /// `a · b` (apply `b` first, then `a`), column-major.
    fn mul(a: Mat2, b: Mat2) -> Mat2 {
        [apply(a, b[0]), apply(a, b[1])]
    }

    // --- Rotation ---------------------------------------------------------

    #[test]
    fn quarter_turns_and_degrees() {
        let expected = [
            (Rotation::R0, 0, 0),
            (Rotation::R90, 1, 90),
            (Rotation::R180, 2, 180),
            (Rotation::R270, 3, 270),
        ];
        for (r, turns, deg) in expected {
            assert_eq!(r.quarter_turns(), turns, "{r:?}");
            assert_eq!(r.degrees(), deg, "{r:?}");
        }
    }

    #[test]
    fn default_is_r0() {
        assert_eq!(Rotation::default(), Rotation::R0);
    }

    #[test]
    fn r0_is_identity_for_then() {
        for r in Rotation::ALL {
            assert_eq!(r.then(Rotation::R0), r);
            assert_eq!(Rotation::R0.then(r), r);
        }
    }

    #[test]
    fn then_adds_degrees_mod_360() {
        for a in Rotation::ALL {
            for b in Rotation::ALL {
                assert_eq!(
                    a.then(b).degrees(),
                    (a.degrees() + b.degrees()) % 360,
                    "{a:?} then {b:?}"
                );
            }
        }
    }

    #[test]
    fn four_quarter_turns_are_a_full_turn() {
        let r = (0..4).fold(Rotation::R0, |acc, _| acc.then(Rotation::R90));
        assert_eq!(r, Rotation::R0);
    }

    #[test]
    fn every_rotation_has_an_inverse() {
        assert_eq!(Rotation::R90.then(Rotation::R270), Rotation::R0);
        assert_eq!(Rotation::R180.then(Rotation::R180), Rotation::R0);
    }

    #[test]
    fn from_exif_maps_plain_rotations() {
        assert_eq!(Rotation::from_exif(Some(1)), Rotation::R0);
        assert_eq!(Rotation::from_exif(Some(3)), Rotation::R180);
        assert_eq!(Rotation::from_exif(Some(6)), Rotation::R90);
        assert_eq!(Rotation::from_exif(Some(8)), Rotation::R270);
    }

    #[test]
    fn from_exif_falls_back_to_r0() {
        assert_eq!(Rotation::from_exif(None), Rotation::R0);
        // mirrored
        for o in [2, 4, 5, 7] {
            assert_eq!(Rotation::from_exif(Some(o)), Rotation::R0, "orientation {o}");
        }
        // out of range
        for o in [0, 9, u16::MAX] {
            assert_eq!(Rotation::from_exif(Some(o)), Rotation::R0, "orientation {o}");
        }
    }

    #[test]
    fn r0_matrix_is_identity() {
        assert_eq!(Rotation::R0.to_matrix(), [[1.0, 0.0], [0.0, 1.0]]);
    }

    #[test]
    fn r90_matrix_turns_clockwise_in_y_up() {
        let m = Rotation::R90.to_matrix();
        // right -> down, up -> right
        assert_eq!(apply(m, [1.0, 0.0]), [0.0, -1.0]);
        assert_eq!(apply(m, [0.0, 1.0]), [1.0, 0.0]);
    }

    #[test]
    fn matrices_are_proper_rotations() {
        for r in Rotation::ALL {
            let [[a, b], [c, d]] = r.to_matrix();
            assert_eq!(a * d - b * c, 1.0, "{r:?} determinant");
            // columns are unit length and orthogonal
            assert_eq!(a * a + b * b, 1.0, "{r:?} col0");
            assert_eq!(c * c + d * d, 1.0, "{r:?} col1");
            assert_eq!(a * c + b * d, 0.0, "{r:?} orthogonal");
        }
    }

    #[test]
    fn matrix_of_then_is_product_of_matrices() {
        for a in Rotation::ALL {
            for b in Rotation::ALL {
                let expected = mul(b.to_matrix(), a.to_matrix());
                assert_eq!(a.then(b).to_matrix(), expected, "{a:?} then {b:?}");
            }
        }
    }

    #[test]
    fn swaps_dims_only_for_quarter_turns() {
        for r in Rotation::ALL {
            assert_eq!(r.swaps_dims(), r.degrees() % 180 != 0, "{r:?}");
        }
    }

    // --- Viewport::rotate -------------------------------------------------

    #[test]
    fn rotate_right_is_clockwise_quarter_turn() {
        let mut vp = Viewport::default();
        vp.rotate(&RotationDirection::Right);
        assert_eq!(vp.rotation, Rotation::R90);
    }

    #[test]
    fn rotate_left_is_counter_clockwise_quarter_turn() {
        let mut vp = Viewport::default();
        vp.rotate(&RotationDirection::Left);
        assert_eq!(vp.rotation, Rotation::R270);
    }

    #[test]
    fn rotate_left_then_right_is_net_zero() {
        let mut vp = Viewport::default();
        vp.rotate(&RotationDirection::Left);
        vp.rotate(&RotationDirection::Right);
        assert_eq!(vp.rotation, Rotation::R0);
    }

    #[test]
    fn four_rotations_wrap_around() {
        let mut left = Viewport::default();
        let mut right = Viewport::default();
        for _ in 0..4 {
            left.rotate(&RotationDirection::Left);
            right.rotate(&RotationDirection::Right);
        }
        assert_eq!(left.rotation, Rotation::R0);
        assert_eq!(right.rotation, Rotation::R0);
    }

    #[test]
    fn rotate_keeps_zoom_center_and_target() {
        let mut vp = Viewport {
            target_size: (800, 600),
            zoom: 2.5,
            center: (0.3, -0.4),
            rotation: Rotation::R0,
        };
        vp.rotate(&RotationDirection::Right);
        assert_eq!(vp.target_size, (800, 600));
        assert_eq!(vp.zoom, 2.5);
        assert_eq!(vp.center, (0.3, -0.4));
    }
}
