use document::{Color, Description, Dimension, Fit, Picture};
use images::Image;
use taffy::Style;
use text::TextSize;

use crate::Rect;
use crate::paint::{PaintedImage, Radii};
use crate::tags::{TagId, TagKind};
use crate::text_block::WidthLimit;

/// One pixel is 1/96 inch, as in CSS.
const POINTS_PER_PIXEL: f32 = 0.75;

#[derive(Clone, Copy)]
pub(crate) struct PreparedPicture<'a> {
    pub(crate) picture: &'a Picture,
    /// Nothing when the document has no image with the name.
    pub(crate) image: Option<&'a Image>,
    pub(crate) tag: Option<TagId>,
    /// The color of the surrounding text, unless the picture has its own.
    pub(crate) color: Color,
}

/// A picture with the place that is left for it inside padding and border.
#[derive(Clone, Copy)]
pub(crate) struct PlacedPicture<'a> {
    pub(crate) prepared: PreparedPicture<'a>,
    pub(crate) area: Rect,
    pub(crate) radii: Radii,
}

/// Returns nothing for images that screen readers skip.
pub(crate) fn tag_kind(picture: &Picture) -> Option<TagKind> {
    let description = match &picture.description {
        Description::Missing => None,
        Description::Text(text) => Some(text.clone()),
        Description::Decorative => return None,
    };
    Some(TagKind::Figure { description })
}

/// Lets the layout engine keep the proportions of the image.
pub(crate) fn keep_proportions(style: &mut Style, prepared: &PreparedPicture<'_>) {
    let picture = prepared.picture;
    let has_own_proportions =
        picture.style.width != Dimension::Auto && picture.style.height != Dimension::Auto;
    if !has_own_proportions && let Some((width, height)) = prepared.natural_size() {
        style.aspect_ratio = Some(width / height);
    }
    style.item_is_replaced = true;
    style.item_is_compressible_replaced = true;
}

impl PreparedPicture<'_> {
    /// The size in points without any style, scaled down to fixed limits.
    fn natural_size(&self) -> Option<(f32, f32)> {
        let image = self.image?;
        let style = &self.picture.style;
        let width = image.width() * POINTS_PER_PIXEL;
        let height = image.height() * POINTS_PER_PIXEL;
        let scale_to = |limit: Dimension, size: f32| match limit {
            Dimension::Length(limit) if limit.points() > 0.0 => (limit.points() / size).min(1.0),
            _ => 1.0,
        };
        let scale = scale_to(style.max_width, width).min(scale_to(style.max_height, height));
        Some((width * scale, height * scale))
    }

    pub(crate) fn measure(&self, limit: WidthLimit) -> TextSize {
        let Some((width, height)) = self.natural_size() else {
            return TextSize::default();
        };
        let shown_width = match limit {
            WidthLimit::Exact(available) => width.min(available),
            WidthLimit::Narrowest => 0.0,
            WidthLimit::Unlimited => width,
        };
        TextSize {
            width: shown_width,
            height: height * shown_width / width,
            first_baseline: None,
        }
    }
}

impl PlacedPicture<'_> {
    /// Returns nothing when there is no image.
    pub(crate) fn paint(&self) -> Option<PaintedImage> {
        let picture = self.prepared.picture;
        let is_cut = picture.fit == Fit::Cover || !self.radii.is_square();
        Some(PaintedImage {
            image: self.prepared.image?.clone(),
            rect: self.image_rect()?,
            shape: is_cut.then_some((self.area, self.radii)),
            visible: None,
            tag: self.prepared.tag,
            color: self.prepared.color,
        })
    }

    /// The place of the whole image, which can reach past the area.
    fn image_rect(&self) -> Option<Rect> {
        let area = self.area;
        let (width, height) = self.prepared.natural_size()?;
        let (across, down) = (area.width / width, area.height / height);
        let scale = match self.prepared.picture.fit {
            Fit::Contain => across.min(down),
            Fit::Cover => across.max(down),
            Fit::Stretch => return Some(area),
        };
        let (width, height) = (width * scale, height * scale);
        Some(Rect {
            x: area.x + (area.width - width) / 2.0,
            y: area.y + (area.height - height) / 2.0,
            width,
            height,
        })
    }
}
