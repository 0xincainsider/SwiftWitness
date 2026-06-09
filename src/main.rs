mod browser;
mod capture;
mod cli;
mod config;
mod error;
mod models;
mod output;
mod utils;

use std::sync::Arc;

use chrono::Utc;
use clap::Parser;
use futures::stream::{self, StreamExt};
use tokio::sync::oneshot;
use tracing::{error, info, warn};

use crate::browser::pool::{BrowserPool, BrowserPoolConfig, UrlTask};
use crate::cli::Args;
use crate::config::Config;
use crate::models::types::CaptureResult;
use crate::output::filesystem::create_output_directories;
use crate::output::metadata::{build_metadata, write_metadata};
use crate::utils::progress::{create_progress_bar, finish_progress, update_progress};
use crate::utils::url::normalize_url;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    // Parse CLI arguments
    let args = Args::parse();

    // Initialize tracing/logging
    init_logging(&args.log_level);

    info!("ReconShot v{} starting", env!("CARGO_PKG_VERSION"));

    // Build configuration
    let config = Arc::new(Config::from_args(&args));

    // Create output directories
    create_output_directories(&config)?;

    // Read input file
    let urls = read_input_file(&config.input_file).await?;
    let total_urls = urls.len();

    if urls.is_empty() {
        warn!("No URLs found in input file: {}", config.input_file.display());
        return Ok(());
    }

    info!(
        urls = total_urls,
        workers = config.max_workers,
        output = %config.output_dir.display(),
        "Starting capture session"
    );

    // Initialize browser pool (launches persistent browser workers)
    let pool_config = BrowserPoolConfig {
        chromium_path: config.chromium_path.clone(),
        ignore_ssl: config.ignore_ssl,
        headless: true,
        window_width: config.viewport.width,
        window_height: config.viewport.height,
    };
    let pool = BrowserPool::new(config.max_workers, pool_config, config.clone());

    // Setup progress bar
    let pb = create_progress_bar(total_urls as u64, "Submitting tasks...");
    pb.set_draw_target(indicatif::ProgressDrawTarget::stderr());

    // Record start time
    let start_time = Utc::now();

    // Submit all URL tasks and collect their result receivers
    let mut result_receivers: Vec<oneshot::Receiver<CaptureResult>> = Vec::with_capacity(total_urls);

    for (index, url) in urls.into_iter().enumerate() {
        update_progress(&pb, &url, index + 1, total_urls);

        // Normalize URL (add https:// if missing)
        let normalized_url = match normalize_url(&url) {
            Ok(u) => u,
            Err(e) => {
                warn!(url = %url, error = %e, "Failed to normalize URL");
                let (tx, rx) = oneshot::channel();
                let _ = tx.send(CaptureResult::new_failure(
                    uuid::Uuid::new_v4().to_string(),
                    url,
                    format!("URL normalization failed: {}", e),
                    0,
                ));
                result_receivers.push(rx);
                continue;
            }
        };

        let (result_sender, result_receiver) = oneshot::channel();

        let task = UrlTask {
            url: normalized_url.clone(),
            result_sender,
        };

        // UnboundedSender::send is synchronous, no .await needed
        if let Err(e) = pool.task_sender.send(task) {
            error!(error = %e, "Failed to send task to browser pool");
            let (tx, rx) = oneshot::channel();
            let _ = tx.send(CaptureResult::new_failure(
                uuid::Uuid::new_v4().to_string(),
                normalized_url,
                format!("Pool submission failed: {}", e),
                0,
            ));
            result_receivers.push(rx);
            continue;
        }

        result_receivers.push(result_receiver);
    }

    finish_progress(pb.clone(), "All tasks submitted!");

    // Collect results as they complete
    let num_receivers = result_receivers.len();
    let pb2 = create_progress_bar(num_receivers as u64, "Collecting results...");
    pb2.set_draw_target(indicatif::ProgressDrawTarget::stderr());

    let results: Vec<CaptureResult> = stream::iter(result_receivers.into_iter())
        .enumerate()
        .map(|(i, rx)| {
            let pb2 = pb2.clone();
            async move {
                pb2.inc(1);
                match rx.await {
                    Ok(result) => result,
                    Err(e) => {
                        error!("Failed to receive result from worker: {:?}", e);
                        CaptureResult::new_failure(
                            uuid::Uuid::new_v4().to_string(),
                            "unknown".to_string(),
                            format!("Channel error: {}", e),
                            0,
                        )
                    }
                }
            }
        })
        .buffer_unordered(config.max_workers)
        .collect()
        .await;

    // Finish progress bar
    finish_progress(pb2.clone(), "All results collected!");

    // Calculate summary
    let successful = results.iter().filter(|r| r.success).count();
    let failed = results.iter().filter(|r| !r.success).count();

    info!(
        total = results.len(),
        successful = successful,
        failed = failed,
        "Capture session completed"
    );

    // Print summary to console
    let total_duration_secs = (Utc::now() - start_time).num_milliseconds() as f64 / 1000.0;

    println!();
    println!("═══════════════════════════════════════");
    println!("  ReconShot - Capture Complete");
    println!("═══════════════════════════════════════");
    println!("  Total URLs:       {}", total_urls);
    println!("  Successful:       {}", successful);
    println!("  Failed:           {}", failed);
    println!("  Total time:       {:.1}s", total_duration_secs);
    println!("  Output directory: {}", config.output_dir.display());
    if config.html_report {
        println!("  HTML Report:      {}/report.html", config.output_dir.display());
    }
    if config.csv_export {
        println!("  CSV Export:       {}/results.csv", config.output_dir.display());
    }
    println!("═══════════════════════════════════════");

    // Build and write metadata
    let metadata = build_metadata(start_time, &results, &config);
    write_metadata(&metadata, &config.output_dir).await?;

    // Generate HTML report if requested
    if config.html_report {
        output::report::generate_html_report(&results, &config, total_duration_secs).await?;
    }

    // Export CSV if requested
    if config.csv_export {
        output::csv::export_csv(&results, &config.output_dir).await?;
    }

    info!("ReconShot finished successfully");
    Ok(())
}

/// Initialize structured logging with tracing
fn init_logging(log_level: &str) {
    use tracing_subscriber::fmt;
    use tracing_subscriber::prelude::*;
    use tracing_subscriber::EnvFilter;

    let filter = EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| EnvFilter::new(log_level));

    tracing_subscriber::registry()
        .with(fmt::layer().with_writer(std::io::stderr))
        .with(filter)
        .init();
}

/// Read URLs from the input file, one per line
async fn read_input_file(path: &std::path::Path) -> anyhow::Result<Vec<String>> {
    let content = tokio::fs::read_to_string(path)
        .await
        .map_err(|e| anyhow::anyhow!("Failed to read input file '{}': {}", path.display(), e))?;

    let urls: Vec<String> = content
        .lines()
        .map(|line| line.trim().to_string())
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .collect();

    info!(path = %path.display(), count = urls.len(), "Read input file");
    Ok(urls)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_read_input_file() {
        use std::io::Write;
        let mut temp = tempfile::NamedTempFile::new().unwrap();
        writeln!(temp, "https://example.com").unwrap();
        writeln!(temp, "https://test.com").unwrap();
        writeln!(temp, "# this is a comment").unwrap();
        writeln!(temp, "").unwrap();
        writeln!(temp, "https://final.com").unwrap();

        let urls = read_input_file(temp.path()).await.unwrap();
        assert_eq!(urls.len(), 3);
        assert_eq!(urls[0], "https://example.com");
        assert_eq!(urls[2], "https://final.com");
    }

    #[test]
    fn test_cli_args_defaults() {
        let args = Args::parse_from(["reconshot", "urls.txt"]);
        assert_eq!(args.input.to_str().unwrap(), "urls.txt");
        assert_eq!(args.workers, 5);
        assert_eq!(args.timeout, 30);
        assert_eq!(args.viewport_width, 1920);
        assert_eq!(args.viewport_height, 1080);
    }

    #[test]
    fn test_cli_args_custom() {
        let args = Args::parse_from([
            "reconshot",
            "urls.txt",
            "--threads",
            "20",
            "--timeout",
            "15",
            "--output",
            "screenshots/",
            "--width",
            "1366",
            "--height",
            "768",
            "--html-report",
            "--csv",
            "--format",
            "jpeg",
            "--ignore-ssl",
        ]);
        assert_eq!(args.workers, 20);
        assert_eq!(args.timeout, 15);
        assert_eq!(args.output.to_str().unwrap(), "screenshots/");
        assert_eq!(args.viewport_width, 1366);
        assert_eq!(args.viewport_height, 768);
        assert!(args.html_report);
        assert!(args.csv_export);
        assert_eq!(args.image_format, "jpeg");
        assert!(args.ignore_ssl);
    }
}
