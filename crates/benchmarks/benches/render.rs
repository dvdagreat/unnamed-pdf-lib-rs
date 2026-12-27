//! How long typical documents take. Run with `cargo bench`.
#![allow(clippy::unwrap_used)]

use std::hint::black_box;

use benchmarks::{cards, fonts, invoice_design, invoice_json, report, table};
use criterion::{Criterion, criterion_group, criterion_main};
use unnamed_pdf::{json, render};

fn documents(criterion: &mut Criterion) {
    let fonts = fonts().unwrap();
    let documents = [
        ("invoice, 1 page", invoice_design().unwrap()),
        ("report, 100 paragraphs", report(100)),
        ("table, 1000 rows", table(1000)),
        ("cards, 60 with images", cards(60).unwrap()),
    ];
    let mut group = criterion.benchmark_group("render");
    group.sample_size(20);
    for (name, document) in &documents {
        group.bench_function(*name, |bencher| {
            bencher.iter(|| render(black_box(document), &fonts).unwrap());
        });
    }
    group.finish();
}

fn loading(criterion: &mut Criterion) {
    let mut group = criterion.benchmark_group("load");
    group.bench_function("invoice from JSON", |bencher| {
        bencher.iter(|| json::read(black_box(invoice_json())).unwrap());
    });
    group.bench_function("Inter, 4 styles", |bencher| {
        bencher.iter(|| fonts().unwrap());
    });
    group.finish();
}

criterion_group!(benches, documents, loading);
criterion_main!(benches);
