//! Components, styles and units that describe a document.

mod accessibility;
mod box_style;
mod color;
mod component;
mod container;
mod corners;
mod dimension;
mod document;
mod edges;
mod layer;
mod length;
mod metadata;
mod page;
mod section;
mod table;
mod text;
mod text_style;
mod watermark;

pub use accessibility::AccessibilityWarning;
pub use box_style::{Border, BoxStyle, BreakStyle, FlexItemStyle, Position};
pub use color::{Color, ParseColorError};
pub use component::Component;
pub use container::{Align, Container, FlexDirection, FlexStyle, Justify};
pub use corners::Corners;
pub use dimension::{Dimension, percent};
pub use document::Document;
pub use edges::Edges;
pub use layer::Layer;
pub use length::{Length, cm, inch, mm, pt, px};
pub use metadata::Metadata;
pub use page::{PageSize, PageStyle};
pub use section::Section;
pub use table::{Cell, Column, ColumnWidth, Row, Table, TableLines, VerticalAlign};
pub use text::{Heading, HeadingLevel, Paragraph, Span, SpanContent, TextAlign, TextBlock};
pub use text_style::TextStyle;
pub use watermark::Watermark;
