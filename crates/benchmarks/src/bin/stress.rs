//! Renders larger and larger documents and shows where time and memory go.
//!
//! `cargo run --release -p unnamed-pdf-benchmarks --bin stress`
//!
//! Every document has a process of its own, so that the peak memory belongs
//! to it alone.

use std::env;
use std::error::Error;
use std::process::Command;
use std::time::Instant;

use benchmarks::usage::{megabytes, peak_megabytes};
use benchmarks::{cards, fonts, report, table};
use unnamed_pdf::{Document, render};

const SIZES: [(&str, [usize; 4]); 3] = [
    ("table", [100, 1_000, 10_000, 100_000]),
    ("report", [100, 1_000, 5_000, 20_000]),
    ("cards", [30, 300, 3_000, 15_000]),
];

fn main() -> Result<(), Box<dyn Error>> {
    let arguments: Vec<String> = env::args().skip(1).collect();
    if let [kind, size] = arguments.as_slice() {
        return measure(kind, size.parse()?);
    }

    println!("| Document | Size | Pages | Time | Peak memory | File |");
    println!("| --- | --- | --- | --- | --- | --- |");
    for (kind, sizes) in SIZES {
        for size in sizes {
            let status = Command::new(env::current_exe()?)
                .args([kind, &size.to_string()])
                .status()?;
            if !status.success() {
                return Err(format!("{kind} with {size} parts failed: {status}").into());
            }
        }
    }
    Ok(())
}

fn measure(kind: &str, size: usize) -> Result<(), Box<dyn Error>> {
    let fonts = fonts()?;
    let document: Document = match kind {
        "table" => table(size),
        "report" => report(size),
        "cards" => cards(size)?,
        _ => return Err(format!("{kind} is not a kind of document").into()),
    };
    let start = Instant::now();
    let output = render(&document, &fonts)?;
    let time = start.elapsed().as_secs_f64() * 1000.0;
    let peak = megabytes(peak_megabytes());
    let kilobytes = output.bytes.len().div_ceil(1024);
    let pages = lopdf::Document::load_mem(&output.bytes)?.get_pages().len();
    println!("| {kind} | {size} | {pages} | {time:.0} ms | {peak} | {kilobytes} KB |");
    Ok(())
}
