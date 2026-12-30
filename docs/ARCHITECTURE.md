# Architecture

## Pipeline

```
Rust builder or JSON
        |
     document     tree of components with styles
        |
      text        shaping, bidi, line breaks, font fallback
        |
     layout       sizes, positions, page breaks
        |
      pages       flat list of draw commands and tags per page
        |
       pdf        bytes
```

Each stage takes the output of the one before it and knows nothing about the later ones.

## Workspace

| Crate | Job | Main dependencies |
| --- | --- | --- |
| `document` | Components, styles, units, colors | none |
| `json` | Loads and saves documents, checks the format, fills templates with data | serde, serde_json |
| `text` | Font loading, fallback, shaping, right to left text, line breaks | harfrust, skrifa, icu_segmenter, unicode-bidi |
| `drawing` | Shapes, gradients, clips and masks of vector drawings | none |
| `images` | Checks PNG, JPEG and SVG files and prepares them for a PDF | png, zune-jpeg, flate2, usvg (optional) |
| `layout` | Flex layout, positions, page breaks, draw commands | taffy |
| `pdf` | Fonts, images, transparency, tags and metadata as PDF bytes | pdf-writer, xmp-writer, subsetter, flate2 |
| `facade` | The public API, named `unnamed-pdf` for now, that users depend on | the crates above |
| `fonts` | Optional font files: Inter, Noto Sans and Noto Color Emoji | none |
| `benchmarks` | Benchmarks, stress tests and load tests, never published | criterion |
| `testing` | Random documents for tests, never published | proptest |

These are working names. Final crate names depend on the library name.

Tests and examples live in the crate that they belong to. Fuzz targets are in `fuzz`, outside of the workspace, because they need nightly Rust.

Small functions that only calculate can have a module named `proofs` beside their tests. Kani proves these properties for all inputs, not only for examples. Normal builds leave the modules out.

## Templates

A template is read once into a tree of the design, with the places for data already found. `template/place.rs` lists where data is allowed. Everything else is fixed, so data can never make a design invalid.

Filling reads this tree with the same types as a JSON document, and puts in values, leaves out hidden parts and repeats parts on the way. The filled design never exists as JSON. `template/scope.rs` is the only part that looks up names. What the data lacks travels in `Document::data_problems` to `Output::problems`.

A new field of the format that can have values needs a line in `place.rs`.

## Layout

1. Taffy measures and places components as if the page had no end. Results match CSS.
2. Page breaks move content that would be cut to the next page. Everything below moves along. The rules are in D-026.
3. The result is painted on as many pages as it needs.
4. The page of each component is now known. If text in the content shows another number than that, the section with the text is laid out again. This ends when all numbers are right, and after five passes at the latest. See D-065.
5. Headers, footers and the watermark are laid out for each page.

Table cells are laid out one by one and not by Taffy. See D-031.

Each step frees what later steps do not need, so memory use stays low for long documents. See D-036.

## Stacking order

From bottom to top: page background, watermark, header and footer, layers by their order. The content of a section is the layer with order 0. Layers are always visible. See D-014 and D-027.

## Accessibility

The layout builds a tree of tags, such as a table with its rows and cells, and each draw command refers to one of them. Headings, paragraphs, tables, lists and figures are tagged in reading order. Headers, footers and watermarks, with the page numbers in them, are marked as decoration so screen readers skip them.

Rendering returns the PDF and a list of warnings. A warning means that information needed for accessibility is missing, such as the document title, the language, or alternative text for an image. See D-011 and D-012.

## Rules

- The library does not read files, open network connections or search the system for fonts. The caller passes bytes.
- The same input always gives the same output bytes.
- Invalid input returns an error. It does not panic.
- Content that does not fit is reported and never stops rendering. See D-029.
