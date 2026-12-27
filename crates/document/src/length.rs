use std::ops::{Add, Mul, Sub};

const POINTS_PER_INCH: f32 = 72.0;
const MILLIMETERS_PER_INCH: f32 = 25.4;
const CSS_PIXELS_PER_INCH: f32 = 96.0;

/// A distance, stored in PDF points. One point is 1/72 inch.
#[derive(Clone, Copy, Debug, Default, PartialEq, PartialOrd)]
pub struct Length(f32);

impl Length {
    pub const ZERO: Self = Self(0.0);

    pub const fn points(self) -> f32 {
        self.0
    }
}

pub const fn pt(points: f32) -> Length {
    Length(points)
}

/// CSS pixels, 96 per inch.
pub const fn px(pixels: f32) -> Length {
    Length(pixels * POINTS_PER_INCH / CSS_PIXELS_PER_INCH)
}

pub const fn mm(millimeters: f32) -> Length {
    Length(millimeters * POINTS_PER_INCH / MILLIMETERS_PER_INCH)
}

pub const fn cm(centimeters: f32) -> Length {
    mm(centimeters * 10.0)
}

pub const fn inch(inches: f32) -> Length {
    Length(inches * POINTS_PER_INCH)
}

impl Add for Length {
    type Output = Self;

    fn add(self, other: Self) -> Self {
        Self(self.0 + other.0)
    }
}

impl Sub for Length {
    type Output = Self;

    fn sub(self, other: Self) -> Self {
        Self(self.0 - other.0)
    }
}

impl Mul<f32> for Length {
    type Output = Self;

    fn mul(self, factor: f32) -> Self {
        Self(self.0 * factor)
    }
}
