//! A document that is loaded from JSON. The program adds the images that it names.

use std::error::Error;
use std::fs;

use unnamed_pdf::{Fonts, Image, bundled, json, render};

const DESIGN: &str = include_str!("invoice.json");
const LOGO: &[u8] = include_bytes!("../../../tests/images/check.svg");

fn main() -> Result<(), Box<dyn Error>> {
    let fonts = Fonts::new().family(bundled::inter()?);
    let document = json::read(DESIGN)?.image("logo", Image::new(LOGO)?);
    let output = render(&document, &fonts)?;
    for problem in &output.problems {
        eprintln!("{problem}");
    }

    fs::create_dir_all("target/examples-output")?;
    fs::write("target/examples-output/json.pdf", output.bytes)?;
    Ok(())
}
