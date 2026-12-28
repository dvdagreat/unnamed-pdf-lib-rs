# unnamed-pdf-lib-rs

A Rust library for building PDFs from components such as paragraphs, tables, images and flex layouts. It does not need a browser.

Status: in development. The API is not ready for use.

## Example

```rust
use unnamed_pdf::{Document, Fonts, Heading, PageSize, Paragraph, Section, bundled, mm, render};

let fonts = Fonts::new().family(bundled::inter()?);
let document = Document::new()
    .title("Monthly report")
    .language("en")
    .section(
        Section::new(PageSize::A4)
            .margin(mm(20.0))
            .child(Heading::new("Monthly report"))
            .child(Paragraph::new("Sales grew in every region.")),
    );
let output = render(&document, &fonts)?;
std::fs::write("report.pdf", output.bytes)?;
```

More examples are in [crates/facade/examples](crates/facade/examples). Run one with `cargo run --example text_styles`. It writes to `target/examples-output`.

## Fonts

The library uses only the fonts it is given. Inter and Noto Sans can be compiled in with the features `inter` and `noto-sans`. Bold and italic need their own font files.

The feature `emoji` adds a font with color emoji: `Fonts::new().family(bundled::inter()?).emoji(bundled::emoji()?)`. It makes a program 5 MB larger.

## JSON

A document can be saved as JSON, for example by a website, and loaded later. [invoice.json](crates/facade/examples/invoice.json) is an example, and [docs/schema](docs/schema) has a JSON schema.

```rust
let document = json::read(&design)?.image("logo", Image::new(&logo)?);
let output = render(&document, &fonts)?;
```

JSON holds only the names of images. The program gives the images to the document. If a design has a mistake, the error says where: ``line 12, column 40, at `sections[0].children[2].style.width`: `12 apples` is not a length``.

## Images and icons

`Image::new` reads PNG and JPEG files, and SVG files with the feature `svg`. Icons are SVG images: `Picture::icon(image, pt(16.0)).color(color)`. The color applies to the parts that use `currentColor`. Text, filters, patterns and other images inside an SVG file are not supported and give an error when the file is loaded.

`Picture::qr_code("https://example.com")` draws a QR code. It needs a light background and a width of at least 2 cm for a short address.

## When content does not fit

`render` always gives a PDF, whatever the data. An element with a fixed height keeps its place and its content grows past it. `Output::problems` lists what did not fit and names the element by its `id`.

`render_strict` returns the same list as an error. Use it to check a design before it is filled with real data.

```rust
let name = Paragraph::new(customer_name).height(mm(10.0)).id("customer-name");
```

## Goals

- Layout that follows CSS where it can: flex, padding, margin, absolute and relative positions.
- Documents of fixed length and documents that grow, such as invoices.
- Accessible output that meets PDF/UA-1 and PDF/A-2a.
- Low memory use and fast start, for small servers and serverless functions. An invoice takes about 1.3 ms, see [Benchmarks](docs/BENCHMARKS.md).
- Documents built in Rust or loaded from JSON.

## Tests

| Command | What it does |
| --- | --- |
| `cargo test --workspace` | All tests, with a few hundred random documents |
| `cargo fuzz run design` | Feeds damaged designs to the library, needs nightly Rust. Other targets are `font` and `image` |
| `cargo mutants -p unnamed-pdf-layout` | Changes the code and lists changes that no test notices |
| `cargo bench -p unnamed-pdf-benchmarks` | Speed of single documents |

GitHub checks every commit. The long tests run there once a week.

## Documents

- [Architecture](docs/ARCHITECTURE.md)
- [Decisions](docs/DECISIONS.md)
- [Benchmarks](docs/BENCHMARKS.md)
- [Checklist](docs/CHECKLIST.md)
- [Future scope](docs/FUTURE_SCOPE.md)

## License

The code is licensed under either of [MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE), at your option. The bundled fonts are licensed under the SIL Open Font License, which is next to the files in [crates/fonts/assets](crates/fonts/assets).
