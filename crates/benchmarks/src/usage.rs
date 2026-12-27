//! How much memory the program uses, as the operating system sees it.

const STATUS: &str = "/proc/self/status";

/// The most memory that was in use at one time, in megabytes. Only on Linux.
#[must_use]
pub fn peak_megabytes() -> Option<f64> {
    read("VmHWM:")
}

/// The memory in use now, in megabytes. Only on Linux.
#[must_use]
pub fn current_megabytes() -> Option<f64> {
    read("VmRSS:")
}

fn read(name: &str) -> Option<f64> {
    let status = std::fs::read_to_string(STATUS).ok()?;
    let line = status.lines().find_map(|line| line.strip_prefix(name))?;
    let kilobytes: f64 = line.trim().strip_suffix(" kB")?.parse().ok()?;
    Some(kilobytes / 1024.0)
}

/// A number of megabytes for a table, or a dash.
#[must_use]
pub fn megabytes(value: Option<f64>) -> String {
    value.map_or_else(|| "-".to_owned(), |value| format!("{value:.0} MB"))
}
