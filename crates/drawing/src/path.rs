use crate::Transform;

/// Outlines made of lines and curves.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Path {
    steps: Vec<Step>,
    /// Where the next step starts.
    position: [f32; 2],
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Step {
    MoveTo([f32; 2]),
    LineTo([f32; 2]),
    /// Two control points and the end point.
    CurveTo([[f32; 2]; 3]),
    Close,
}

impl Path {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn rect(min: [f32; 2], max: [f32; 2]) -> Self {
        let mut path = Self::new();
        path.move_to(min);
        path.line_to([max[0], min[1]]);
        path.line_to(max);
        path.line_to([min[0], max[1]]);
        path.close();
        path
    }

    pub fn steps(&self) -> &[Step] {
        &self.steps
    }

    pub fn is_empty(&self) -> bool {
        self.steps.is_empty()
    }

    pub fn move_to(&mut self, point: [f32; 2]) {
        self.add(Step::MoveTo(point), point);
    }

    pub fn line_to(&mut self, point: [f32; 2]) {
        self.add(Step::LineTo(point), point);
    }

    pub fn curve_to(&mut self, first: [f32; 2], second: [f32; 2], end: [f32; 2]) {
        self.add(Step::CurveTo([first, second, end]), end);
    }

    /// Adds a curve with one control point as one with two, because PDF has no other kind.
    pub fn quad_to(&mut self, control: [f32; 2], end: [f32; 2]) {
        let toward_control = |[from_x, from_y]: [f32; 2]| {
            [
                from_x + (control[0] - from_x) * 2.0 / 3.0,
                from_y + (control[1] - from_y) * 2.0 / 3.0,
            ]
        };
        self.curve_to(toward_control(self.position), toward_control(end), end);
    }

    pub fn close(&mut self) {
        self.steps.push(Step::Close);
    }

    #[must_use]
    pub fn transformed(&self, transform: Transform) -> Self {
        let steps = self.steps.iter().map(|step| match *step {
            Step::MoveTo(point) => Step::MoveTo(transform.apply(point)),
            Step::LineTo(point) => Step::LineTo(transform.apply(point)),
            Step::CurveTo(points) => Step::CurveTo(points.map(|point| transform.apply(point))),
            Step::Close => Step::Close,
        });
        Self {
            steps: steps.collect(),
            position: transform.apply(self.position),
        }
    }

    fn add(&mut self, step: Step, position: [f32; 2]) {
        self.steps.push(step);
        self.position = position;
    }
}
