//! Text in several scripts. Characters that the first font lacks come from the others.

use std::error::Error;
use std::fs;
use std::path::Path;

use unnamed_pdf::{
    Container, Document, FontFamily, Fonts, Heading, PageSize, Paragraph, Section, TextAlign,
    TextStyle, bundled, mm, pt, render,
};

const FONT_FOLDER: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../tests/fonts");

fn main() -> Result<(), Box<dyn Error>> {
    let mut fonts = Fonts::new().family(bundled::noto_sans()?);
    for (name, file) in [
        ("Noto Sans Devanagari", "NotoSansDevanagari-Regular.ttf"),
        ("Noto Sans Arabic", "NotoSansArabic-Regular.ttf"),
        ("Noto Sans Hebrew", "NotoSansHebrew-Regular.ttf"),
        ("Noto Sans Thai", "NotoSansThai-Regular.ttf"),
        ("Noto Sans JP", "NotoSansJP-Subset.ttf"),
    ] {
        let bytes = fs::read(Path::new(FONT_FOLDER).join(file))?;
        fonts = fonts.family(FontFamily::new(name, bytes)?);
    }

    let samples = [
        "English: Thank you for your order.",
        "Русский: Спасибо за ваш заказ.",
        "Ελληνικά: Ευχαριστούμε για την παραγγελία σας.",
        "हिन्दी: आपके ऑर्डर के लिए धन्यवाद। कृपया तीस दिनों के भीतर भुगतान करें।",
        "العربية: شكرا لطلبك رقم 12345 من متجرنا. يرجى الدفع خلال ثلاثين يوما.",
        "עברית: תודה על ההזמנה שלך מספר 12345. נא לשלם תוך שלושים יום.",
        "ไทย: ขอบคุณสำหรับคำสั่งซื้อของคุณ กรุณาชำระเงินภายในสามสิบวัน",
        "日本語の文章は、単語の間に空白を入れません。請求金額は円です。",
        "Mixed: the word שלום means hello, and مرحبا does too.",
    ];
    let mut section = Section::new(PageSize::A5)
        .margin(mm(15.0))
        .child(Heading::new("Languages"));
    for sample in samples {
        section = section
            .child(Container::new().height(mm(5.0)))
            .child(Paragraph::new(sample).align(TextAlign::Start));
    }
    let document = Document::new()
        .title("Languages")
        .language("en")
        .text_style(TextStyle {
            size: Some(pt(12.0)),
            ..TextStyle::default()
        })
        .section(section);

    fs::create_dir_all("target/examples-output")?;
    fs::write(
        "target/examples-output/languages.pdf",
        render(&document, &fonts)?.bytes,
    )?;
    Ok(())
}
