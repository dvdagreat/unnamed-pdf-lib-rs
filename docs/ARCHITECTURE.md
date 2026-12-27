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
| `document` | Components, styles, units, colors, JSON format | serde |
| `text` | Font loading, fallback, shaping, right to left text, line breaks | harfrust, skrifa, icu_segmenter, unicode-bidi |
| `layout` | Flex layout, positions, page breaks, draw commands | taffy |
| `pdf` | Fonts, images, transparency, tags and metadata as PDF bytes | pdf-writer, xmp-writer, subsetter, flate2 |
| `facade` | The public API, named `unnamed-pdf` for now, that users depend on | the crates above |
| `fonts` | Optional font files: Inter and Noto Sans | none |

These are working names. Final crate names depend on the library name.

Tests, benchmarks, stress tests, fuzz targets and examples live beside the crates in the same workspace.

## Page breaks

Taffy measures and positions content as if the page had no end. Our code then splits the result across pages:

- Paragraphs split between lines.
- Tables split between rows and repeat their header row.
- Images and icons never split.
- A component can ask to stay whole or to start on a new page.

Headers, footers, watermarks and page numbers are placed on each page after splitting. The total page count is known by then, so "Page 2 of 9" is correct.

## Layers

A layer is a named group with a position in the stacking order. Within a layer, later components draw over earlier ones. The watermark sits below all layers. Layers are always visible. See D-014.

## Accessibility

Each draw command carries the tag of the component it came from. Headings, paragraphs, tables, lists and figures are tagged in reading order. Headers, footers, watermarks and page numbers are marked as decoration so screen readers skip them.

Rendering returns the PDF and a list of warnings. A warning means that information needed for accessibility is missing, such as the document title, the language, or alternative text for an image. See D-011 and D-012.

## Rules

- The library does not read files, open network connections or search the system for fonts. The caller passes bytes.
- The same input always gives the same output bytes.
- Invalid input returns an error. It does not panic.
