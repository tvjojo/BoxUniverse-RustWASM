//! Math re-exports and typed angle units (P1-A1).
//!
//! BoxEngine stores every internal angle in **radians**. Degrees only exist at
//! the API edge (camera FOV, user-facing `*_degrees` setters), where the type
//! system makes the conversion explicit instead of relying on naming.

pub use glam::{EulerRot, Mat3, Mat4, Quat, Vec2, Vec3, Vec4};

use std::f32::consts::PI;

/// An angle in radians.
#[derive(Clone, Copy, Debug, Default, PartialEq, PartialOrd)]
pub struct Radians(pub f32);

impl Radians {
    pub const ZERO: Self = Self(0.0);
    pub const HALF_PI: Self = Self(PI * 0.5);
    pub const PI: Self = Self(PI);
    pub const TAU: Self = Self(PI * 2.0);

    pub const fn new(value: f32) -> Self {
        Self(value)
    }

    pub fn to_degrees(self) -> Degrees {
        Degrees(self.0.to_degrees())
    }

    pub fn sin_cos(self) -> (f32, f32) {
        self.0.sin_cos()
    }

    pub fn wrap_tau(self) -> Self {
        Self(self.0.rem_euclid(PI * 2.0))
    }
}

impl From<Degrees> for Radians {
    fn from(degrees: Degrees) -> Self {
        Self(degrees.0.to_radians())
    }
}

/// An angle in degrees.
#[derive(Clone, Copy, Debug, Default, PartialEq, PartialOrd)]
pub struct Degrees(pub f32);

impl Degrees {
    pub const ZERO: Self = Self(0.0);
    pub const HALF_TURN: Self = Self(180.0);
    pub const FULL_TURN: Self = Self(360.0);

    pub const fn new(value: f32) -> Self {
        Self(value)
    }

    pub fn to_radians(self) -> Radians {
        Radians(self.0.to_radians())
    }

    pub fn sin_cos(self) -> (f32, f32) {
        self.to_radians().sin_cos()
    }
}

impl From<Radians> for Degrees {
    fn from(radians: Radians) -> Self {
        radians.to_degrees()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn degrees_and_radians_round_trip() {
        for degrees in [-720.0, -180.0, -90.0, 0.0, 30.0, 90.0, 180.0, 360.0] {
            let radians = Degrees(degrees).to_radians();
            let back = radians.to_degrees();
            assert!((back.0 - degrees).abs() < 1e-4, "{degrees} -> {back:?}");
        }
    }

    #[test]
    fn right_angle_matches_constants() {
        let quarter = Degrees(90.0).to_radians();
        assert!((quarter.0 - Radians::HALF_PI.0).abs() < 1e-6);
        assert!((Degrees::HALF_TURN.to_radians().0 - Radians::PI.0).abs() < 1e-6);
        assert!((Degrees::FULL_TURN.to_radians().0 - Radians::TAU.0).abs() < 1e-6);
    }

    #[test]
    fn from_impls_agree_with_methods() {
        let by_method = Degrees(45.0).to_radians();
        let by_from: Radians = Degrees(45.0).into();
        assert_eq!(by_method, by_from);

        let back: Degrees = Radians(PI).into();
        assert!((back.0 - 180.0).abs() < 1e-4);
    }

    #[test]
    fn wrap_tau_keeps_angle_in_one_turn() {
        assert!((Radians(-PI * 0.5).wrap_tau().0 - PI * 1.5).abs() < 1e-6);
        assert!((Radians(PI * 2.5).wrap_tau().0 - PI * 0.5).abs() < 1e-6);
        assert_eq!(Radians::ZERO.wrap_tau(), Radians::ZERO);
    }
}
