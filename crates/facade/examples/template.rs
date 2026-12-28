//! One design that is filled with the data of two customers.

use std::error::Error;
use std::fs;

use serde_json::{Value, json};
use unnamed_pdf::json::Template;
use unnamed_pdf::{Fonts, bundled, render};

const DESIGN: &str = include_str!("invoice_template.json");

fn main() -> Result<(), Box<dyn Error>> {
    let fonts = Fonts::new().family(bundled::inter()?);
    let template = Template::read(DESIGN)?;

    fs::create_dir_all("target/examples-output")?;
    for (name, data) in [("company", company()), ("person", person())] {
        let output = render(&template.fill(&data)?, &fonts)?;
        for problem in &output.problems {
            eprintln!("{name}: {problem}");
        }
        fs::write(
            format!("target/examples-output/template_{name}.pdf"),
            output.bytes,
        )?;
    }
    Ok(())
}

/// The program formats dates and money, and the design only places them.
fn company() -> Value {
    json!({
        "number": 2041,
        "date": "29 December 2026",
        "due": "12 January 2027",
        "customer": {
            "name": "Asha Textiles",
            "address": ["14 Park Street", "Kolkata 700016"],
            "vatNumber": "27AAPFU0939F1ZV",
            "reference": "PO-88",
        },
        "items": [
            { "name": "Website design", "quantity": 1, "amount": "₹1,96,540.80" },
            { "name": "Support", "note": "October to December", "quantity": 6, "amount": "₹48,000.00" },
        ],
        "discount": { "reason": "early payment", "amount": "₹4,540.80" },
        "total": "₹2,40,000.00",
        "paymentLink": "https://example.com/pay/2041",
    })
}

/// A long order without a discount. The reference is missing and gets reported.
fn person() -> Value {
    let items: Vec<Value> = (1..=30)
        .map(|index| json!({ "name": format!("Product {index}"), "quantity": index % 3 + 1, "amount": "40.00 €" }))
        .collect();
    json!({
        "number": 2042,
        "date": "29.12.2026",
        "due": "12.01.2027",
        "customer": { "name": "Boris {{Berg}}", "address": ["Hauptstraße 5", "10115 Berlin", "Germany"] },
        "items": items,
        "total": "1.200,00 €",
        "paymentLink": "https://example.com/pay/2042",
        "isDraft": true,
    })
}
