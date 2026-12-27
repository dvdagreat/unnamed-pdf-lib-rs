use crate::box_style::box_style_methods;
use crate::{
    BoxStyle, Color, Component, Container, Edges, Length, Paragraph, Span, TextAlign, TextStyle, pt,
};

/// Rows and columns.
///
/// Rows stay in one piece if they fit on a page, and header rows appear again
/// on every page the table continues on. Missing cells at the end of a row are
/// added as empty ones.
#[derive(Clone, Debug, PartialEq)]
#[must_use]
pub struct Table {
    pub style: BoxStyle,
    /// Columns without an entry size themselves to their content.
    pub columns: Vec<Column>,
    pub header: Vec<Row>,
    pub rows: Vec<Row>,
    pub cell_padding: Edges,
    pub vertical_align: VerticalAlign,
    pub lines: Option<TableLines>,
    /// The background of every second row.
    pub stripes: Option<Color>,
    pub text_style: TextStyle,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Column {
    pub width: ColumnWidth,
    /// The alignment of text that does not set its own.
    pub align: Option<TextAlign>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum ColumnWidth {
    /// As wide as the content needs.
    #[default]
    Auto,
    Fixed(Length),
    /// 100 is the full width of the table.
    Percent(f32),
    /// A part of the width that other columns leave.
    Share(f32),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TableLines {
    pub width: Length,
    pub color: Color,
    pub between_rows: bool,
    pub between_columns: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum VerticalAlign {
    #[default]
    Top,
    Middle,
    Bottom,
}

#[derive(Clone, Debug, Default, PartialEq)]
#[must_use]
pub struct Row {
    pub cells: Vec<Cell>,
    pub background: Option<Color>,
    pub text_style: TextStyle,
}

#[derive(Clone, Debug, PartialEq)]
#[must_use]
pub struct Cell {
    pub content: Container,
    pub column_span: usize,
    pub row_span: usize,
    /// Without a value, the cell uses the padding of the table.
    pub padding: Option<Edges>,
    /// Without a value, the cell uses the alignment of the table.
    pub vertical_align: Option<VerticalAlign>,
    /// Whether the cell names its row. Screen readers read it before each value.
    pub names_row: bool,
}

impl Default for Table {
    fn default() -> Self {
        Self {
            style: BoxStyle::default(),
            columns: Vec::new(),
            header: Vec::new(),
            rows: Vec::new(),
            cell_padding: Edges::symmetric(pt(4.0), pt(6.0)),
            vertical_align: VerticalAlign::default(),
            lines: None,
            stripes: None,
            text_style: TextStyle::default(),
        }
    }
}

impl Column {
    pub const fn new(width: ColumnWidth) -> Self {
        Self { width, align: None }
    }

    /// As wide as the content needs.
    pub const fn auto() -> Self {
        Self::new(ColumnWidth::Auto)
    }

    pub const fn fixed(width: Length) -> Self {
        Self::new(ColumnWidth::Fixed(width))
    }

    /// 100 is the full width of the table.
    pub const fn percent(width: f32) -> Self {
        Self::new(ColumnWidth::Percent(width))
    }

    /// A part of the width that other columns leave.
    pub const fn share(factor: f32) -> Self {
        Self::new(ColumnWidth::Share(factor))
    }

    #[must_use]
    pub const fn align(mut self, align: TextAlign) -> Self {
        self.align = Some(align);
        self
    }
}

impl Table {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn column(mut self, column: Column) -> Self {
        self.columns.push(column);
        self
    }

    /// Adds a row that names the columns. Its text is bold unless the row says otherwise.
    pub fn header(mut self, row: impl Into<Row>) -> Self {
        self.header.push(row.into());
        self
    }

    pub fn row(mut self, row: impl Into<Row>) -> Self {
        self.rows.push(row.into());
        self
    }

    pub fn cell_padding(mut self, padding: impl Into<Edges>) -> Self {
        self.cell_padding = padding.into();
        self
    }

    pub const fn vertical_align(mut self, align: VerticalAlign) -> Self {
        self.vertical_align = align;
        self
    }

    /// Draws lines between all cells.
    pub const fn grid_lines(self, width: Length, color: Color) -> Self {
        self.lines(TableLines {
            width,
            color,
            between_rows: true,
            between_columns: true,
        })
    }

    /// Draws lines between rows.
    pub const fn row_lines(self, width: Length, color: Color) -> Self {
        self.lines(TableLines {
            width,
            color,
            between_rows: true,
            between_columns: false,
        })
    }

    pub const fn lines(mut self, lines: TableLines) -> Self {
        self.lines = Some(lines);
        self
    }

    /// Sets the background of every second row.
    pub const fn stripes(mut self, color: Color) -> Self {
        self.stripes = Some(color);
        self
    }

    pub fn text_style(mut self, style: TextStyle) -> Self {
        self.text_style = style;
        self
    }

    box_style_methods!(style);
}

impl Row {
    pub fn new(cells: impl IntoIterator<Item = impl Into<Cell>>) -> Self {
        Self {
            cells: cells.into_iter().map(Into::into).collect(),
            ..Self::default()
        }
    }

    pub fn cell(mut self, cell: impl Into<Cell>) -> Self {
        self.cells.push(cell.into());
        self
    }

    pub const fn background(mut self, color: Color) -> Self {
        self.background = Some(color);
        self
    }

    pub fn text_style(mut self, style: TextStyle) -> Self {
        self.text_style = style;
        self
    }
}

impl<C: Into<Cell>, const COUNT: usize> From<[C; COUNT]> for Row {
    fn from(cells: [C; COUNT]) -> Self {
        Self::new(cells)
    }
}

impl<C: Into<Cell>> From<Vec<C>> for Row {
    fn from(cells: Vec<C>) -> Self {
        Self::new(cells)
    }
}

impl Default for Cell {
    fn default() -> Self {
        Self {
            content: Container::new(),
            column_span: 1,
            row_span: 1,
            padding: None,
            vertical_align: None,
            names_row: false,
        }
    }
}

impl Cell {
    pub fn new(content: impl Into<Component>) -> Self {
        Self::default().child(content)
    }

    pub fn child(mut self, child: impl Into<Component>) -> Self {
        self.content = self.content.child(child);
        self
    }

    /// The space around the content: its own padding, or else that of all cells.
    #[must_use]
    pub fn padding_in(&self, table: &Table) -> Edges {
        let in_style = Some(self.content.style.padding).filter(|padding| *padding != Edges::ZERO);
        self.padding.or(in_style).unwrap_or(table.cell_padding)
    }

    pub const fn column_span(mut self, columns: usize) -> Self {
        self.column_span = columns;
        self
    }

    pub const fn row_span(mut self, rows: usize) -> Self {
        self.row_span = rows;
        self
    }

    pub fn padding(mut self, padding: impl Into<Edges>) -> Self {
        self.padding = Some(padding.into());
        self
    }

    pub const fn vertical_align(mut self, align: VerticalAlign) -> Self {
        self.vertical_align = Some(align);
        self
    }

    pub fn background(mut self, color: Color) -> Self {
        self.content = self.content.background(color);
        self
    }

    pub fn text_style(mut self, style: TextStyle) -> Self {
        self.content = self.content.text_style(style);
        self
    }

    pub fn align(mut self, align: TextAlign) -> Self {
        self.content = self.content.text_align(align);
        self
    }

    /// Names the cell in the problems that rendering reports.
    pub fn id(mut self, id: impl Into<String>) -> Self {
        self.content = self.content.id(id);
        self
    }

    /// Marks the cell as the name of its row. Screen readers read it before each value.
    pub const fn names_row(mut self) -> Self {
        self.names_row = true;
        self
    }
}

impl From<Component> for Cell {
    fn from(content: Component) -> Self {
        Self::new(content)
    }
}

impl From<Paragraph> for Cell {
    fn from(content: Paragraph) -> Self {
        Self::new(content)
    }
}

impl From<Container> for Cell {
    fn from(content: Container) -> Self {
        Self {
            content,
            ..Self::default()
        }
    }
}

impl From<Span> for Cell {
    fn from(text: Span) -> Self {
        Self::new(Paragraph::new(text))
    }
}

impl From<&str> for Cell {
    fn from(text: &str) -> Self {
        Self::new(Paragraph::new(text))
    }
}

impl From<String> for Cell {
    fn from(text: String) -> Self {
        Self::new(Paragraph::new(text))
    }
}
