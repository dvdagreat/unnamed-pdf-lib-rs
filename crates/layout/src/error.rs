#[derive(Clone, Debug, PartialEq, thiserror::Error)]
#[non_exhaustive]
pub enum LayoutError {
    #[error("the document has no sections")]
    NoSections,

    #[error("page size {width} x {height} pt is outside the range 3 to 14400 pt")]
    PageSizeOutOfRange { width: f32, height: f32 },

    #[error("{property} is {points} pt, expected zero or more")]
    InvalidLength { property: &'static str, points: f32 },

    #[error("page margin and padding leave no room for content")]
    NoRoomForContent,

    #[error(transparent)]
    Text(#[from] text::TextError),

    #[error("the layout engine failed: {0}")]
    Engine(#[from] taffy::TaffyError),
}
