# Benchmarks

Measured on 2026-12-28 with Rust 1.100 on 2 cores of an Intel Xeon at 2.1 GHz. All documents are tagged PDF/A-2a and PDF/UA-1 files with embedded fonts.

## Typical documents

`cargo bench -p unnamed-pdf-benchmarks`

| Document | Time |
| --- | --- |
| Invoice, 1 page | 1.3 ms |
| Report, 100 paragraphs on 18 pages | 27 ms |
| Table, 1000 rows on 33 pages | 91 ms |
| 60 cards with photos and icons | 4.8 ms |
| Loading the invoice from JSON | 0.02 ms |

## Large documents

`cargo run --release -p unnamed-pdf-benchmarks --bin stress`

The memory includes the program, the document and the PDF.

| Document | Size | Pages | Time | Peak memory | File |
| --- | --- | --- | --- | --- | --- |
| Table rows | 100 | 4 | 11 ms | 9 MB | 32 KB |
| Table rows | 1,000 | 33 | 101 ms | 18 MB | 221 KB |
| Table rows | 10,000 | 323 | 1.0 s | 110 MB | 2.1 MB |
| Table rows | 100,000 | 3,226 | 10.5 s | 1,036 MB | 20 MB |
| Paragraphs | 1,000 | 175 | 0.3 s | 34 MB | 304 KB |
| Paragraphs | 20,000 | 3,500 | 6.5 s | 545 MB | 5.5 MB |
| Cards with images | 300 | 17 | 23 ms | 13 MB | 79 KB |
| Cards with images | 15,000 | 834 | 1.2 s | 257 MB | 3.2 MB |

Time and memory grow in step with the size of the document.

## A busy server

`cargo run --release -p unnamed-pdf-benchmarks --bin load -- [threads] [seconds]`

Each thread loads the invoice from JSON and renders it, again and again.

| Threads | PDFs per second | Half take at most | 99 percent take at most | Memory |
| --- | --- | --- | --- | --- |
| 1 | 695 | 1.4 ms | 1.6 ms | 9 MB |
| 2 | 1,342 | 1.5 ms | 1.7 ms | 11 MB |
| 32 | 1,333 | 1.5 ms | 114 ms | 30 MB |

The first PDF after the program starts takes 2.5 ms, including loading the fonts. Memory does not grow over time. More threads than cores make single PDFs wait but do not lower the total.
