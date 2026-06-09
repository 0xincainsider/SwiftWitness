use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::time::Duration;

/// Represents a single capture result for one URL
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CaptureResult {
    pub id: String,
    pub original_url: String,
    pub final_url: String,
    pub title: String,
    pub http_status: u16,
    pub timestamp: DateTime<Utc>,
    pub screenshot_path: Option<PathBuf>,
    pub thumbnail_path: Option<PathBuf>,
    pub duration_ms: u64,
    pub success: bool,
    pub error: Option<String>,
    pub favicon_url: Option<String>,
}

impl CaptureResult {
    /// Create a new successful capture result
    #[allow(clippy::too_many_arguments)]
    pub fn new_success(
        id: String,
        original_url: String,
        final_url: String,
        title: String,
        http_status: u16,
        screenshot_path: Option<PathBuf>,
        thumbnail_path: Option<PathBuf>,
        duration_ms: u64,
        favicon_url: Option<String>,
    ) -> Self {
        Self {
            id,
            original_url,
            final_url,
            title,
            http_status,
            timestamp: Utc::now(),
            screenshot_path,
            thumbnail_path,
            duration_ms,
            success: true,
            error: None,
            favicon_url,
        }
    }

    /// Create a new failed capture result
    pub fn new_failure(
        id: String,
        original_url: String,
        error: String,
        duration_ms: u64,
    ) -> Self {
        let final_url = original_url.clone();
        Self {
            id,
            original_url,
            final_url,
            title: String::new(),
            http_status: 0,
            timestamp: Utc::now(),
            screenshot_path: None,
            thumbnail_path: None,
            duration_ms,
            success: false,
            error: Some(error),
            favicon_url: None,
        }
    }
}

/// Overall metadata for the entire recon session
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SessionMetadata {
    pub start_time: DateTime<Utc>,
    pub end_time: DateTime<Utc>,
    pub total_duration_secs: f64,
    pub total_urls: usize,
    pub successful: usize,
    pub failed: usize,
    pub config: SessionConfig,
    pub results: Vec<CaptureResult>,
}

/// Configuration that gets serialized into metadata
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SessionConfig {
    pub input_file: String,
    pub output_dir: String,
    pub threads: usize,
    pub timeout_secs: u64,
    pub viewport_width: u32,
    pub viewport_height: u32,
    pub html_report: bool,
    pub csv_export: bool,
    pub image_format: String,
    pub ignore_ssl: bool,
}

/// Configuration for the viewport
#[derive(Debug, Clone, Copy)]
pub struct Viewport {
    pub width: u32,
    pub height: u32,
}

impl Default for Viewport {
    fn default() -> Self {
        Self {
            width: 1920,
            height: 1080,
        }
    }
}

/// Parameters for screenshot capture
#[derive(Debug, Clone)]
pub struct CaptureParams {
    pub url: String,
    pub timeout: Duration,
    pub viewport: Viewport,
    pub ignore_ssl: bool,
}
