use std::path::PathBuf;
use std::sync::Arc;
use std::time::Instant;

use anyhow::{Context, Result};
use chromiumoxide::browser::Browser;
use chromiumoxide::page::ScreenshotParams;
use tokio::time::timeout;
use tracing::{debug, warn};

use crate::config::Config;
use crate::models::types::CaptureResult;
use uuid::Uuid;

/// Capture a screenshot of a single URL using a persistent browser instance.
///
/// The browser is reused across multiple URLs for efficiency.
/// A new tab is created for each URL and closed after capture.
pub async fn capture_url_with_browser(
    browser: &Browser,
    url: &str,
    config: &Arc<Config>,
) -> CaptureResult {
    let start = Instant::now();
    let id = Uuid::new_v4().to_string();
    let original_url = url.to_string();

    debug!(url = %url, "Starting capture");

    // Apply navigation timeout via tokio::time::timeout
    let result = timeout(config.timeout, capture_inner(browser, url, &id, config)).await;

    match result {
        Ok(Ok(capture_result)) => {
            let duration_ms = start.elapsed().as_millis() as u64;
            let mut result = capture_result;
            result.duration_ms = duration_ms;
            debug!(url = %url, duration_ms = %duration_ms, "Capture successful");
            result
        }
        Ok(Err(e)) => {
            let duration_ms = start.elapsed().as_millis() as u64;
            warn!(url = %url, error = %e, "Capture failed");
            CaptureResult::new_failure(id, original_url, format!("{:?}", e), duration_ms)
        }
        Err(_) => {
            let duration_ms = start.elapsed().as_millis() as u64;
            warn!(url = %url, "Capture timed out");
            CaptureResult::new_failure(
                id,
                original_url,
                format!("Timeout after {}s", config.timeout.as_secs()),
                duration_ms,
            )
        }
    }
}

/// Inner capture logic (not wrapped in timeout)
async fn capture_inner(
    browser: &Browser,
    url: &str,
    id: &str,
    config: &Arc<Config>,
) -> Result<CaptureResult> {
    let start = Instant::now();

    // Create a new tab for this URL
    let page = browser
        .new_page("about:blank")
        .await
        .context("Failed to create new page")?;

    // Navigate to the URL (redirects handled automatically by Chromium).
    let _goto_result = page.goto(url).await;

    // Get the final URL after redirects.
    // url() returns Result<Option<String>>, so we need double unwrap.
    let final_url: String = page
        .url()
        .await
        .unwrap_or_default()
        .unwrap_or_else(|| url.to_string());

    // Get the page title.
    // get_title() returns Result<Option<String>>.
    let title: String = page
        .get_title()
        .await
        .unwrap_or_default()
        .unwrap_or_default();

    // HTTP status code - not directly exposed by chromiumoxide's goto().
    // Default to 0 (shown as "N/A" in reports).
    let http_status: u16 = 0;

    // Determine file extension
    let ext = &config.image_format;

    // Build screenshot filename
    let screenshot_filename = format!("{}_{}.{}", sanitize_for_filename(url), id, ext);
    let screenshot_path = config.screenshots_dir.join(&screenshot_filename);

    // Capture full-page screenshot
    let screenshot_format = if ext == "jpg" {
        chromiumoxide::cdp::browser_protocol::page::CaptureScreenshotFormat::Jpeg
    } else {
        chromiumoxide::cdp::browser_protocol::page::CaptureScreenshotFormat::Png
    };

    let screenshot_data = page
        .screenshot(
            ScreenshotParams::builder()
                .full_page(true)
                .format(screenshot_format)
                .build(),
        )
        .await?;

    // Write screenshot to disk
    tokio::fs::write(&screenshot_path, &screenshot_data)
        .await
        .context("Failed to write screenshot file")?;

    // Generate thumbnail (saved copy; true resizing requires the `image` crate)
    let thumbnail_path = generate_thumbnail(&screenshot_data, id, url, config).await;

    let duration_ms = start.elapsed().as_millis() as u64;

    // Close the page to free resources
    if let Err(e) = page.close().await {
        warn!(error = %e, "Failed to close page");
    }

    Ok(CaptureResult::new_success(
        id.to_string(),
        url.to_string(),
        final_url,
        title,
        http_status,
        Some(screenshot_path),
        thumbnail_path,
        duration_ms,
        None, // favicon: not implemented in this version
    ))
}

/// Generate a thumbnail version of the screenshot.
/// Currently saves a copy; for true resizing, add the `image` crate.
async fn generate_thumbnail(
    screenshot_data: &[u8],
    id: &str,
    url: &str,
    config: &Arc<Config>,
) -> Option<PathBuf> {
    let ext = &config.image_format;
    let thumbnail_filename = format!("thumb_{}_{}.{}", sanitize_for_filename(url), id, ext);
    let thumbnail_path = config.thumbnails_dir.join(&thumbnail_filename);

    match tokio::fs::write(&thumbnail_path, screenshot_data).await {
        Ok(_) => Some(thumbnail_path),
        Err(e) => {
            warn!(error = %e, "Failed to write thumbnail");
            None
        }
    }
}

/// Sanitize a URL string for use as part of a filename
fn sanitize_for_filename(url: &str) -> String {
    url.chars()
        .map(|c| match c {
            '/' | ':' | '?' | '&' | '=' | '%' | '#' | '@' | '!' | '$' | '\'' | '(' | ')'
            | '*' | '+' | ',' | ';' | '~' | ' ' => '_',
            _ => c,
        })
        .take(100) // Limit length to avoid filesystem issues
        .collect::<String>()
        .trim_end_matches('_')
        .to_string()
}
