#[derive(Clone, Debug, PartialEq, thiserror::Error)]
#[non_exhaustive]
pub enum LayoutError {
    #[error("the document has no sections")]
    NoSections,

    #[error("page size {width} x {height} pt is outside the range 3 to 14400 pt")]
    PageSizeOutOfRange { width: f32, height: f32 },

    #[error("{property} is {points}, which is not a usable value")]
    InvalidLength { property: &'static str, points: f32 },

    #[error("the document has more than {limit} pages")]
    TooManyPages { limit: usize },

    #[error("components are nested more than {limit} levels deep")]
    NestedTooDeep { limit: usize },

    #[error("page margin and padding leave no room for content")]
    NoRoomForContent,

    #[error("the number of the current page works only in headers, footers and watermarks")]
    PageNumberInContent,

    #[error(transparent)]
    Text(#[from] text::TextError),

    #[error("the layout engine failed: {0}")]
    Engine(#[from] taffy::TaffyError),
}
