//! Compares filling a template with loading a finished document from JSON.
//!
//! `cargo run --release -p unnamed-pdf-benchmarks --bin templates`
//!
//! Every line is measured in a process of its own, so that the peak memory
//! belongs to it alone.

use std::env;
use std::error::Error;
use std::fs;
use std::hint::black_box;
use std::process::Command;
use std::time::{Duration, Instant};

use benchmarks::fonts;
use benchmarks::usage::{megabytes, peak_megabytes};
use serde::Serialize;
use unnamed_pdf::{Document, json, render};

const DESIGN: &str = include_str!("../../../facade/examples/invoice_template.json");
const JSON: &str = "JSON";
const TEMPLATE: &str = "Template";
/// How many items an invoice has, and how many invoices are rendered.
const SIZES: [(usize, u32); 3] = [(5, 1_000), (100, 100), (10_000, 1)];

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Invoice {
    number: u32,
    date: String,
    due: String,
    customer: Customer,
    items: Vec<Item>,
    total: String,
    payment_link: String,
    is_draft: bool,
    discount: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Customer {
    name: String,
    address: [String; 2],
    vat_number: String,
    reference: String,
}

#[derive(Serialize)]
struct Item {
    name: String,
    note: Option<String>,
    quantity: u32,
    amount: String,
}

fn invoice(items: usize) -> Invoice {
    let item = |index| Item {
        name: format!("Service package {index}"),
        note: (index % 10 == 0).then(|| "October to December".to_owned()),
        quantity: 2,
        amount: format!("${index}.00"),
    };
    Invoice {
        number: 2041,
        date: "29 December 2026".to_owned(),
        due: "12 January 2027".to_owned(),
        customer: Customer {
            name: "Asha Textiles".to_owned(),
            address: ["14 Park Street".to_owned(), "Kolkata 700016".to_owned()],
            vat_number: "27AAPFU0939F1ZV".to_owned(),
            reference: "PO-88".to_owned(),
        },
        items: (0..items).map(item).collect(),
        total: "$1,920.00".to_owned(),
        payment_link: "https://example.com/pay/2041".to_owned(),
        is_draft: false,
        discount: None,
    }
}

fn main() -> Result<(), Box<dyn Error>> {
    let arguments: Vec<String> = env::args().skip(1).collect();
    if let [kind, items, count, file] = arguments.as_slice() {
        return if kind == JSON {
            let text = fs::read_to_string(file)?;
            measure(kind, items, count.parse()?, || Ok(json::read(&text)?))
        } else {
            measure_template(items, count.parse()?)
        };
    }

    println!("| Source | Items | Invoices | Document | Memory | With rendering | Peak memory |");
    println!("| --- | --- | --- | --- | --- | --- | --- |");
    let file = env::temp_dir().join("unnamed-pdf-benchmark.json");
    for (items, count) in SIZES {
        let document = json::Template::read(DESIGN)?.fill(&invoice(items))?;
        fs::write(&file, json::write(&document)?)?;
        for kind in [JSON, TEMPLATE] {
            let status = Command::new(env::current_exe()?)
                .args([kind, &items.to_string(), &count.to_string()])
                .arg(&file)
                .status()?;
            if !status.success() {
                return Err(format!("{kind} with {items} items failed: {status}").into());
            }
        }
    }
    fs::remove_file(file)?;
    Ok(())
}

fn measure_template(items: &str, count: u32) -> Result<(), Box<dyn Error>> {
    let start = Instant::now();
    let template = json::Template::read(DESIGN)?;
    let reading = start.elapsed();
    let invoice = invoice(items.parse()?);
    measure(TEMPLATE, items, count, || Ok(template.fill(&invoice)?))?;
    eprintln!("Reading the template once took {}", milliseconds(reading));
    Ok(())
}

/// Shows times for one invoice.
fn measure(
    kind: &str,
    items: &str,
    count: u32,
    load: impl Fn() -> Result<Document, Box<dyn Error>>,
) -> Result<(), Box<dyn Error>> {
    let fonts = fonts()?;
    let start = Instant::now();
    for _ in 0..count {
        drop(black_box(load()?));
    }
    let loading = start.elapsed() / count;
    let memory = megabytes(peak_megabytes());

    let start = Instant::now();
    for _ in 0..count {
        render(&load()?, &fonts)?;
    }
    let total = start.elapsed() / count;
    println!(
        "| {kind} | {items} | {count} | {} | {memory} | {} | {} |",
        milliseconds(loading),
        milliseconds(total),
        megabytes(peak_megabytes())
    );
    Ok(())
}

fn milliseconds(time: Duration) -> String {
    format!("{:.3} ms", time.as_secs_f64() * 1000.0)
}
