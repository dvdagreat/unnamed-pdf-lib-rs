//! Renders invoices on several threads for a while, as a busy server would.
//!
//! `cargo run --release -p unnamed-pdf-benchmarks --bin load -- [threads] [seconds]`

use std::env;
use std::error::Error;
use std::thread;
use std::time::{Duration, Instant};

use benchmarks::usage::{current_megabytes, megabytes, peak_megabytes};
use benchmarks::{fonts, invoice_json};
use unnamed_pdf::{Fonts, json, render};

const SECONDS: u64 = 10;
/// Later growth of the memory would be a leak.
const WARM_UP: Duration = Duration::from_secs(2);

type Failure = Box<dyn Error + Send + Sync>;

fn main() -> Result<(), Failure> {
    let start = Instant::now();
    let fonts = fonts()?;
    render_invoice(&fonts)?;
    let first = start.elapsed();

    let mut arguments = env::args().skip(1);
    let threads = match arguments.next() {
        Some(threads) => threads.parse()?,
        None => thread::available_parallelism()?.get(),
    };
    let seconds = match arguments.next() {
        Some(seconds) => seconds.parse()?,
        None => SECONDS,
    };

    let duration = Duration::from_secs(seconds);
    let (mut times, memory_after_warm_up) = thread::scope(|scope| {
        let workers: Vec<_> = (0..threads)
            .map(|_| scope.spawn(|| render_for(duration, &fonts)))
            .collect();
        thread::sleep(WARM_UP.min(duration));
        let memory = current_megabytes();
        let mut times = Vec::new();
        for worker in workers {
            times.extend(worker.join().map_err(|_| "a thread stopped")??);
        }
        Ok::<_, Failure>((times, memory))
    })?;
    times.sort_unstable();

    println!("First PDF, with loading fonts: {}", milliseconds(first));
    println!("Threads: {threads}");
    println!("PDFs per second: {}", times.len() as u64 / seconds.max(1));
    for percent in [50, 95, 99, 100] {
        let position = (times.len() * percent / 100).min(times.len() - 1);
        println!(
            "{percent} percent took at most {}",
            milliseconds(times[position])
        );
    }
    println!(
        "Memory after warming up: {}",
        megabytes(memory_after_warm_up)
    );
    println!("Memory at the end: {}", megabytes(current_megabytes()));
    println!("Peak memory: {}", megabytes(peak_megabytes()));
    Ok(())
}

fn render_for(duration: Duration, fonts: &Fonts) -> Result<Vec<Duration>, Failure> {
    let end = Instant::now() + duration;
    let mut times = Vec::new();
    while Instant::now() < end {
        let start = Instant::now();
        render_invoice(fonts)?;
        times.push(start.elapsed());
    }
    Ok(times)
}

/// Loads the design each time, because each customer has another one.
fn render_invoice(fonts: &Fonts) -> Result<(), Failure> {
    render(&json::read(invoice_json())?, fonts)?;
    Ok(())
}

fn milliseconds(time: Duration) -> String {
    format!("{:.1} ms", time.as_secs_f64() * 1000.0)
}
