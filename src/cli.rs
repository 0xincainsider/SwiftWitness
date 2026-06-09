use clap::Parser;
use std::path::PathBuf;

/// ReconShot — A professional tool for concurrent headless screenshots and report generation
///
/// Takes a list of subdomains or URLs, visits each concurrently via a headless Chromium
/// browser, captures full-page screenshots, and generates navigable HTML reports.
#[derive(Parser, Debug)]
#[command(
    name = "reconshot",
    author,
    version,
    about,
    long_about = None,
    propagate_version = true,
)]
pub struct Args {
    /// Path to input file containing URLs/subdomains (one per line)
    pub input: PathBuf,

    /// Output directory for screenshots, reports, and logs
    #[arg(short, long, default_value = "output")]
    pub output: PathBuf,

    /// Number of concurrent browser workers
    #[arg(short = 'j', long = "threads", default_value_t = 5)]
    pub workers: usize,

    /// Timeout in seconds for each page load
    #[arg(short = 'T', long, default_value_t = 30)]
    pub timeout: u64,

    /// Viewport width in pixels
    #[arg(long = "width", default_value_t = 1920)]
    pub viewport_width: u32,

    /// Viewport height in pixels
    #[arg(long = "height", default_value_t = 1080)]
    pub viewport_height: u32,

    /// Generate an HTML report (gallery view)
    #[arg(long = "html-report")]
    pub html_report: bool,

    /// Export results as CSV
    #[arg(long = "csv")]
    pub csv_export: bool,

    /// Image format: png or jpeg
    #[arg(long = "format", default_value = "png")]
    pub image_format: String,

    /// Ignore SSL certificate errors
    #[arg(long = "ignore-ssl")]
    pub ignore_ssl: bool,

    /// Chromium/Chrome binary path (optional, auto-detected if not provided)
    #[arg(long = "chromium-path")]
    pub chromium_path: Option<PathBuf>,

    /// Log level (trace, debug, info, warn, error)
    #[arg(long = "log-level", default_value = "info")]
    pub log_level: String,
}
