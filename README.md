# unnamed-pdf-lib-rs

A Rust library for building PDFs from components such as paragraphs, tables, images and flex layouts. It does not need a browser.

Status: in development. The API is not ready for use.

## Goals

- Layout that follows CSS where it can: flex, padding, margin, absolute and relative positions.
- Documents of fixed length and documents that grow, such as invoices.
- Accessible output that meets PDF/UA-1 and PDF/A-2a.
- Low memory use and fast start, for small servers and serverless functions.
- Documents built in Rust or loaded from JSON.

## Documents

- [Architecture](docs/ARCHITECTURE.md)
- [Decisions](docs/DECISIONS.md)
- [Checklist](docs/CHECKLIST.md)
- [Future scope](docs/FUTURE_SCOPE.md)

## License

Licensed under either of [MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE), at your option.
