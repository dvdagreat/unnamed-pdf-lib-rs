//! Writes gradients as functions that a viewer evaluates for each point.

use document::Color as TextColor;
use drawing::{Color, Gradient, GradientLine, Stop};
use pdf_writer::Name;
use pdf_writer::types::FunctionShadingType;
use pdf_writer::writers::{ExponentialFunction, FunctionShading, StitchingFunction};

/// Stops that are closer than this form a hard edge.
const SMALLEST_STEP: f32 = 0.000_01;

/// Which property of the stops a gradient shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Channel {
    Color,
    /// As a shade of gray, for use in a mask.
    Opacity,
}

/// The part of a gradient between two stops.
struct Segment {
    end: f32,
    from: Vec<f32>,
    to: Vec<f32>,
}

pub(crate) fn write(
    mut shading: FunctionShading<'_>,
    gradient: &Gradient,
    channel: Channel,
    surrounding: TextColor,
) {
    match gradient.line {
        GradientLine::Linear { start, end } => {
            shading.shading_type(FunctionShadingType::Axial);
            shading.coords([start[0], start[1], end[0], end[1]]);
        }
        GradientLine::Radial {
            start,
            start_radius,
            end,
            end_radius,
        } => {
            shading.shading_type(FunctionShadingType::Radial);
            shading.coords([start[0], start[1], start_radius, end[0], end[1], end_radius]);
        }
    }
    shading.extend([true, true]);
    match channel {
        Channel::Color => shading.color_space().device_rgb(),
        Channel::Opacity => shading.color_space().device_gray(),
    }
    let values = |stop: &Stop| match (channel, stop.color) {
        (Channel::Opacity, _) => vec![stop.opacity],
        (Channel::Color, Color::Rgb(channels)) => channels
            .iter()
            .map(|&channel| f32::from(channel) / 255.0)
            .collect(),
        (Channel::Color, Color::Surrounding) => rgb_of(surrounding).to_vec(),
    };
    write_function(&mut shading, &segments(&gradient.stops, values));
}

pub(crate) fn rgb_of(color: TextColor) -> [f32; 3] {
    [color.red, color.green, color.blue].map(|channel| f32::from(channel) / 255.0)
}

/// Covers everything from 0 to 1, with even areas before the first and after the last stop.
fn segments(stops: &[Stop], values: impl Fn(&Stop) -> Vec<f32>) -> Vec<Segment> {
    let (Some(first), Some(last)) = (stops.first(), stops.last()) else {
        return Vec::new();
    };
    let points: Vec<(f32, Vec<f32>)> = std::iter::once((0.0, values(first)))
        .chain(stops.iter().map(|stop| (stop.offset, values(stop))))
        .chain([(1.0, values(last))])
        .collect();
    points
        .windows(2)
        .filter(|pair| pair[1].0 - pair[0].0 > SMALLEST_STEP)
        .map(|pair| Segment {
            end: pair[1].0,
            from: pair[0].1.clone(),
            to: pair[1].1.clone(),
        })
        .collect()
}

fn write_function(shading: &mut FunctionShading<'_>, segments: &[Segment]) {
    let object = shading.insert(Name(b"Function"));
    if let [segment] = segments {
        write_segment(object.start(), segment);
        return;
    }
    let mut stitching = object.start::<StitchingFunction>();
    stitching.domain([0.0, 1.0]);
    stitching.bounds(
        segments
            .iter()
            .take(segments.len().saturating_sub(1))
            .map(|segment| segment.end),
    );
    stitching.encode(segments.iter().flat_map(|_| [0.0, 1.0]));
    let mut functions = stitching.insert(Name(b"Functions")).array();
    for segment in segments {
        write_segment(functions.push().start(), segment);
    }
}

fn write_segment(mut function: ExponentialFunction<'_>, segment: &Segment) {
    function
        .domain([0.0, 1.0])
        .c0(segment.from.iter().copied())
        .c1(segment.to.iter().copied())
        .n(1.0);
}
