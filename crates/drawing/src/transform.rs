/// Moves, scales, turns or slants points.
///
/// `x` becomes `a * x + c * y + e` and `y` becomes `b * x + d * y + f`, as in SVG and PDF.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Transform(pub [f32; 6]);

// The names are the ones that SVG and PDF use.
#[allow(clippy::many_single_char_names)]
impl Transform {
    pub const IDENTITY: Self = Self([1.0, 0.0, 0.0, 1.0, 0.0, 0.0]);

    pub const fn scale(x: f32, y: f32) -> Self {
        Self([x, 0.0, 0.0, y, 0.0, 0.0])
    }

    pub fn apply(self, [x, y]: [f32; 2]) -> [f32; 2] {
        let Self([a, b, c, d, e, f]) = self;
        [a * x + c * y + e, b * x + d * y + f]
    }

    /// Applies `inner` first and then this one.
    #[must_use]
    pub fn after(self, inner: Self) -> Self {
        let Self([a, b, c, d, ..]) = self;
        let Self([inner_a, inner_b, inner_c, inner_d, inner_e, inner_f]) = inner;
        let [e, f] = self.apply([inner_e, inner_f]);
        Self([
            a * inner_a + c * inner_b,
            b * inner_a + d * inner_b,
            a * inner_c + c * inner_d,
            b * inner_c + d * inner_d,
            e,
            f,
        ])
    }

    /// Whether the area of every shape becomes zero, so that nothing is visible.
    pub fn is_flat(self) -> bool {
        let Self([a, b, c, d, ..]) = self;
        (a * d - b * c).abs() < f32::EPSILON * f32::EPSILON
    }
}

impl Default for Transform {
    fn default() -> Self {
        Self::IDENTITY
    }
}
