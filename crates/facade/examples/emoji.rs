//! Color emoji in text. Needs the feature `emoji`.

use std::error::Error;
use std::fs;

use unnamed_pdf::{
    Document, Fonts, Heading, PageSize, Paragraph, Section, Span, bundled, mm, pt, render,
};

fn main() -> Result<(), Box<dyn Error>> {
    let fonts = Fonts::new()
        .family(bundled::inter()?)
        .emoji(bundled::emoji()?);

    let section = Section::new(PageSize::A4)
        .margin(mm(20.0))
        .child(Heading::new("Emoji 🎉"))
        .child(Paragraph::new(
            "Your order has shipped 📦 and arrives on Friday 🚚.",
        ))
        .child(Paragraph::new(
            "Skin tones: 👋 👋🏻 👋🏽 👋🏿, families: 👨‍👩‍👧‍👦, jobs: 👩🏽‍🚀 🧑‍🍳",
        ))
        .child(Paragraph::new("Flags: 🇮🇳 🇯🇵 🇧🇷 🏳️‍🌈 🏴󠁧󠁢󠁷󠁬󠁳󠁿, keys: 1️⃣ #️⃣"))
        .child(Paragraph::new(
            "A heart is text ❤ unless it asks to be an emoji ❤️",
        ))
        .child(Paragraph::new(
            "Digits 123 stay in the font of the text © ®",
        ))
        .child(Paragraph::new("").span(Span::new("Bold text with emoji 😀🚀").bold(true)))
        .child(Paragraph::new("😀🥳🦊🌍🍕⚽").size(pt(60.0)));
    let document = Document::new()
        .title("Emoji")
        .language("en")
        .section(section);

    fs::create_dir_all("target/examples-output")?;
    fs::write(
        "target/examples-output/emoji.pdf",
        render(&document, &fonts)?.bytes,
    )?;
    Ok(())
}
