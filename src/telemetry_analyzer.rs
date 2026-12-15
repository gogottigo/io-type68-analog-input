//! Timing and value diagnostics for live Type68 telemetry.
use crate::telemetry;
use anyhow::{Context, Result};
use std::fs::File;
use std::io::{BufWriter, Write};
use std::path::Path;
use std::time::Instant;

#[derive(Debug, Clone)]
pub struct AnalyzerOptions {
    pub duration_secs: u64,
    pub csv_path: Option<String>,
}

#[derive(Debug, Default)]
struct Stats {
    intervals_us: Vec<u64>,
    samples: u64,
    last_interval_us: Option<u64>,
    abs_delta_sum: u128,
    abs_delta_count: u64,
}

impl Stats {
    fn push_interval(&mut self, interval: u64) {
        if let Some(previous) = self.last_interval_us {
            self.abs_delta_sum += previous.abs_diff(interval) as u128;
            self.abs_delta_count += 1;
        }
        self.last_interval_us = Some(interval);
        self.intervals_us.push(interval);
    }

    fn sorted(&self) -> Vec<u64> {
        let mut values = self.intervals_us.clone();
        values.sort_unstable();
        values
    }

    fn percentile(sorted: &[u64], percentile: f64) -> Option<u64> {
        if sorted.is_empty() { return None; }
        let index = ((sorted.len() - 1) as f64 * percentile).ceil() as usize;
        sorted.get(index).copied()
    }

    fn median(&self) -> Option<u64> {
        let sorted = self.sorted();
        Self::percentile(&sorted, 0.5)
    }

    fn print(&self, elapsed_secs: f64) {
        println!();
        println!("=== Telemetry analysis ===");
        println!("Telemetry frames: {}", self.samples);
        println!("Measurement time: {:.3} s", elapsed_secs);
        if elapsed_secs > 0.0 {
            println!("Average report rate: {:.2} reports/s", self.samples as f64 / elapsed_secs);
        }
        if self.intervals_us.is_empty() {
            println!("Not enough frames to calculate report intervals.");
            return;
        }
        let sorted = self.sorted();
        let min = sorted[0];
        let max = *sorted.last().unwrap_or(&min);
        let mean = self.intervals_us.iter().map(|v| *v as f64).sum::<f64>() / self.intervals_us.len() as f64;
        let variance = self.intervals_us.iter().map(|v| {
            let d = *v as f64 - mean;
            d * d
        }).sum::<f64>() / self.intervals_us.len() as f64;
        let median = Self::percentile(&sorted, 0.5).unwrap_or(0);
        let threshold = (median as f64 * 1.5).round() as u64;
        let long_gaps = self.intervals_us.iter().filter(|v| **v > threshold).count();
        println!("Inter-report interval: min {:.3} ms | median {:.3} ms | mean {:.3} ms | p95 {:.3} ms | p99 {:.3} ms | max {:.3} ms",
            min as f64 / 1000.0, median as f64 / 1000.0, mean / 1000.0,
            Self::percentile(&sorted, 0.95).unwrap_or(0) as f64 / 1000.0,
            Self::percentile(&sorted, 0.99).unwrap_or(0) as f64 / 1000.0,
            max as f64 / 1000.0);
        println!("Interval standard deviation: {:.3} ms", variance.sqrt() / 1000.0);
        if self.abs_delta_count > 0 {
            println!("Mean absolute interval-to-interval change: {:.3} ms",
                self.abs_delta_sum as f64 / self.abs_delta_count as f64 / 1000.0);
        }
        println!("Long intervals (>1.5× median): {long_gaps}");
        println!("Note: long intervals are timing gaps, not proof of lost USB packets.");
    }
}

pub fn parse_options(args: &[String]) -> Result<AnalyzerOptions> {
    let mut options = AnalyzerOptions { duration_secs: 30, csv_path: None };
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--duration" => {
                let value = args.get(i + 1).context("--duration requires seconds")?;
                let seconds: u64 = value.parse().context("invalid --duration value")?;
                anyhow::ensure!((1..=3600).contains(&seconds), "--duration must be between 1 and 3600 seconds");
                options.duration_secs = seconds;
                i += 1;
            }
            "--csv" => {
                let value = args.get(i + 1).context("--csv requires a file path")?;
                options.csv_path = Some(value.clone());
                i += 1;
            }
            other => anyhow::bail!("unknown analyze option: {other}"),
        }
        i += 1;
    }
    Ok(options)
}

pub fn run(device: &hidapi::HidDevice, running: &std::sync::atomic::AtomicBool, options: &AnalyzerOptions) -> Result<()> {
    use std::sync::atomic::Ordering;
    let mut buffer = [0u8; 65];
    let started = Instant::now();
    let deadline = started + std::time::Duration::from_secs(options.duration_secs);
    let mut stats = Stats::default();
    let mut other_reports = 0u64;
    let mut previous_timestamp: Option<u64> = None;
    let mut csv = if let Some(path) = &options.csv_path {
        let file = File::create(Path::new(path)).with_context(|| format!("could not create CSV file: {path}"))?;
        let mut writer = BufWriter::new(file);
        writeln!(writer, "timestamp_us,interval_us,key_index,status,stroke_raw,stroke_mm,current_value,min_value,max_value,max_stroke_raw")?;
        Some(writer)
    } else { None };

    println!("Collecting telemetry for up to {} seconds. Press Ctrl+C to stop early.", options.duration_secs);
    println!("Press and release keys during the test; use a consistent action when comparing runs.");

    while running.load(Ordering::SeqCst) && Instant::now() < deadline {
        let Some(report) = crate::hid::read_report(device, &mut buffer, 100)? else { continue; };
        let timestamp_us = started.elapsed().as_micros() as u64;
        if let Some(frame) = telemetry::decode(&report) {
            stats.samples += 1;
            let interval = previous_timestamp.map(|previous| timestamp_us.saturating_sub(previous));
            if let Some(value) = interval { stats.push_interval(value); }
            previous_timestamp = Some(timestamp_us);

            if let Some(writer) = csv.as_mut() {
                let interval_field = interval.map(|v| v.to_string()).unwrap_or_default();
                writeln!(writer, "{timestamp_us},{interval_field},{},{},{},{:.2},{},{},{},{}",
                    frame.key_index, frame.status, frame.stroke_raw, frame.stroke_mm(),
                    frame.current_value, frame.min_value, frame.max_value, frame.max_stroke_raw)?;
            }
        } else {
            other_reports += 1;
        }
    }

    if let Some(mut writer) = csv {
        writer.flush().context("failed to flush CSV output")?;
        println!("CSV saved to: {}", options.csv_path.as_deref().unwrap_or("(unknown)"));
    }
    stats.print(started.elapsed().as_secs_f64());
    println!("Other HID reports: {other_reports}");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn interval_stats_track_jitter_and_long_gaps() {
        let mut stats = Stats::default();
        stats.push_interval(1000);
        stats.push_interval(1100);
        stats.push_interval(3000);
        assert_eq!(stats.median(), Some(1100));
        assert_eq!(stats.abs_delta_count, 2);
    }

    #[test]
    fn parses_duration_and_csv() {
        let args = vec!["--duration".into(), "45".into(), "--csv".into(), "run.csv".into()];
        let options = parse_options(&args).unwrap();
        assert_eq!(options.duration_secs, 45);
        assert_eq!(options.csv_path.as_deref(), Some("run.csv"));
    }
}
