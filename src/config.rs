use std::path::PathBuf;
use std::time::Duration;

use crate::cli::Args;
use crate::models::types::{SessionConfig, Viewport};

/// Application configuration derived from CLI args
#[derive(Debug, Clone)]
pub struct Config {
    /// Path to the input file
    pub input_file: PathBuf,
    /// Directory for all output
    pub output_dir: PathBuf,
    /// Screenshots subdirectory
    pub screenshots_dir: PathBuf,
    /// Thumbnails subdirectory
    pub thumbnails_dir: PathBuf,
    /// Logs subdirectory
    pub logs_dir: PathBuf,
    /// Maximum concurrent browser workers
    pub max_workers: usize,
    /// Default timeout per page load
    pub timeout: Duration,
    /// Viewport configuration
    pub viewport: Viewport,
    /// Whether to generate HTML report
    pub html_report: bool,
    /// Whether to export CSV
    pub csv_export: bool,
    /// Image file extension
    pub image_format: String,
    /// Whether to ignore SSL errors
    pub ignore_ssl: bool,
    /// Optional path to Chromium binary
    pub chromium_path: Option<PathBuf>,
}

impl Config {
    /// Build configuration from CLI arguments
    pub fn from_args(args: &Args) -> Self {
        let output_dir = args.output.clone();
        let screenshots_dir = output_dir.join("screenshots");
        let thumbnails_dir = output_dir.join("thumbnails");
        let logs_dir = output_dir.join("logs");

        let viewport = Viewport {
            width: args.viewport_width,
            height: args.viewport_height,
        };

        let timeout = Duration::from_secs(args.timeout);

        let image_format = if args.image_format == "jpeg" || args.image_format == "jpg" {
            "jpg".to_string()
        } else {
            "png".to_string()
        };

        Self {
            input_file: args.input.clone(),
            output_dir,
            screenshots_dir,
            thumbnails_dir,
            logs_dir,
            max_workers: args.workers,
            timeout,
            viewport,
            html_report: args.html_report,
            csv_export: args.csv_export,
            image_format,
            ignore_ssl: args.ignore_ssl,
            chromium_path: args.chromium_path.clone(),
        }
    }

    /// Get the session config for metadata serialization
    pub fn to_session_config(&self) -> SessionConfig {
        SessionConfig {
            input_file: self.input_file.to_string_lossy().to_string(),
            output_dir: self.output_dir.to_string_lossy().to_string(),
            threads: self.max_workers,
            timeout_secs: self.timeout.as_secs(),
            viewport_width: self.viewport.width,
            viewport_height: self.viewport.height,
            html_report: self.html_report,
            csv_export: self.csv_export,
            image_format: self.image_format.clone(),
            ignore_ssl: self.ignore_ssl,
        }
    }
}
