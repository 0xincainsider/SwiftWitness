use std::path::PathBuf;
use std::sync::Arc;

use anyhow::{Context, Result};
use chromiumoxide::browser::{Browser, BrowserConfig};
use futures::StreamExt;
use tracing::{debug, error, info, warn};

use crate::config::Config;
use crate::models::types::CaptureResult;

/// Maximum number of URLs a single browser processes before being recycled
const URLS_PER_BROWSER_BEFORE_RECYCLE: usize = 50;

/// A task sent to a browser worker
pub struct UrlTask {
    pub url: String,
    pub result_sender: tokio::sync::oneshot::Sender<CaptureResult>,
}

/// Manages a pool of persistent browser workers.
///
/// Each worker holds a Chromium instance and processes URLs sequentially,
/// recycling the browser after a configurable number of requests.
/// This avoids the overhead of launching a new browser per URL.
pub struct BrowserPool {
    /// Sender for submitting URL tasks to the pool
    pub task_sender: tokio::sync::mpsc::UnboundedSender<UrlTask>,
}

/// Configuration for browser instances
#[derive(Debug, Clone)]
pub struct BrowserPoolConfig {
    pub chromium_path: Option<PathBuf>,
    pub ignore_ssl: bool,
    pub headless: bool,
    pub window_width: u32,
    pub window_height: u32,
}

impl BrowserPool {
    /// Create a new browser pool with `num_workers` persistent browser instances.
    /// Workers are launched immediately and pull tasks from a shared queue.
    pub fn new(num_workers: usize, pool_config: BrowserPoolConfig, app_config: Arc<Config>) -> Self {
        info!(
            workers = num_workers,
            "Launching persistent browser workers"
        );

        // Create per-worker channels
        let mut worker_senders: Vec<tokio::sync::mpsc::UnboundedSender<UrlTask>> =
            Vec::with_capacity(num_workers);

        for _ in 0..num_workers {
            let (tx, rx) = tokio::sync::mpsc::unbounded_channel();
            let pool_config = pool_config.clone();
            let app_config = app_config.clone();
            tokio::spawn(async move {
                if let Err(e) = run_worker(rx, pool_config, app_config).await {
                    error!(error = ?e, "Browser worker terminated with error");
                }
            });
            worker_senders.push(tx);
        }

        // Create the main task submission channel
        let (task_sender, mut task_receiver) =
            tokio::sync::mpsc::unbounded_channel::<UrlTask>();

        // Spawn distributor that round-robins tasks to workers
        tokio::spawn(async move {
            let mut workers = worker_senders;
            let mut index: usize = 0;

            while let Some(task) = task_receiver.recv().await {
                if workers.is_empty() {
                    warn!("No workers available, dropping task");
                    continue;
                }
                let idx = index % workers.len();
                index += 1;

                if let Err(e) = workers[idx].send(task) {
                    warn!(worker = idx, "Failed to send task to worker: {:?}", e);
                    // Remove dead worker
                    workers.remove(idx);
                    if workers.is_empty() {
                        error!("All workers have died");
                        break;
                    }
                    // Adjust index since we removed one
                    if idx < index { index = index.saturating_sub(1); }
                }
            }
        });

        Self { task_sender }
    }
}

/// Run a single persistent browser worker
async fn run_worker(
    mut task_receiver: tokio::sync::mpsc::UnboundedReceiver<UrlTask>,
    pool_config: BrowserPoolConfig,
    app_config: Arc<Config>,
) -> Result<()> {
    info!("Browser worker started");

    let mut browser = launch_browser(&pool_config).await?;
    let mut urls_processed: usize = 0;

    while let Some(task) = task_receiver.recv().await {
        // Recycle browser if it has processed too many URLs
        if urls_processed >= URLS_PER_BROWSER_BEFORE_RECYCLE {
            debug!("Recycling browser after {} URLs", urls_processed);
            if let Err(e) = browser.close().await {
                warn!(error = %e, "Error closing browser for recycling");
            }
            match launch_browser(&pool_config).await {
                Ok(new_browser) => {
                    browser = new_browser;
                    urls_processed = 0;
                }
                Err(e) => {
                    error!(error = %e, "Failed to relaunch browser");
                    let result = CaptureResult::new_failure(
                        uuid::Uuid::new_v4().to_string(),
                        task.url,
                        format!("Browser recycle failed: {}", e),
                        0,
                    );
                    let _ = task.result_sender.send(result);
                    continue;
                }
            }
        }

        // Process the URL with this browser
        let result = crate::capture::worker::capture_url_with_browser(
            &browser,
            &task.url,
            &app_config,
        )
        .await;

        let _ = task.result_sender.send(result);
        urls_processed += 1;
    }

    // Close browser on shutdown
    if let Err(e) = browser.close().await {
        warn!(error = %e, "Error closing browser on shutdown");
    }

    info!("Browser worker shutting down");
    Ok(())
}

/// Launch a single Chromium browser instance with a unique user data directory
/// to prevent SingletonLock conflicts when running multiple workers concurrently.
async fn launch_browser(config: &BrowserPoolConfig) -> Result<Browser> {
    // Create a unique temporary user data directory per browser instance.
    // This prevents SingletonLock conflicts when multiple workers launch
    // Chromium concurrently. Using a UUID-based path ensures uniqueness
    // across all workers.
    let user_data_dir = std::env::temp_dir().join(format!(
        "reconshot-{}",
        uuid::Uuid::new_v4()
    ));
    std::fs::create_dir_all(&user_data_dir)
        .context("Failed to create temporary user data directory")?;

    let mut config_builder = BrowserConfig::builder()
        .no_sandbox()
        .user_data_dir(user_data_dir)
        .window_size(
            config.window_width,
            config.window_height,
        );

    if let Some(ref path) = config.chromium_path {
        config_builder = config_builder.chrome_executable(path);
    }

    // Add Chrome arguments for performance, SSL, and isolation
    // Note: --headless is not needed here; .with_head() is called above.
    let mut args: Vec<&str> = vec![
        "--disable-gpu",
        "--disable-dev-shm-usage",
        "--no-first-run",
        "--disable-default-apps",
        "--disable-extensions",
        "--disable-background-networking",
        "--disable-sync",
        "--disable-translate",
        "--hide-scrollbars",
        "--mute-audio",
    ];

    if config.ignore_ssl {
        args.push("--ignore-certificate-errors");
    }

    config_builder = config_builder.args(args);

    let cfg = config_builder
        .build()
        .map_err(|e| anyhow::anyhow!("Failed to build browser configuration: {}", e))?;

    let (browser, mut handler) = Browser::launch(cfg)
        .await
        .map_err(|e| anyhow::anyhow!("Failed to launch Chromium browser: {}", e))?;

    // Spawn the CDP event handler
    tokio::task::spawn(async move {
        while let Some(event) = handler.next().await {
            if let Err(e) = event {
                debug!("Browser handler event error: {:?}", e);
                break;
            }
        }
    });

    Ok(browser)
}
