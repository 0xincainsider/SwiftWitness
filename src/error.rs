use thiserror::Error;

/// Unified error type for ReconShot operations
#[derive(Error, Debug)]
pub enum ReconShotError {
    /// Error reading the input file
    #[error("Failed to read input file: {0}")]
    FileReadError(String),

    /// Error creating output directory
    #[error("Failed to create output directory: {0}")]
    OutputDirError(String),

    /// Error launching the browser
    #[error("Browser launch failed: {0}")]
    BrowserLaunchError(String),

    /// Error during page navigation
    #[error("Navigation failed for {url}: {source}")]
    NavigationError {
        url: String,
        #[source]
        source: Box<dyn std::error::Error + Send + Sync>,
    },

    /// Error during screenshot capture
    #[error("Screenshot failed for {url}: {source}")]
    ScreenshotError {
        url: String,
        #[source]
        source: Box<dyn std::error::Error + Send + Sync>,
    },

    /// Error writing output files
    #[error("Output write error: {0}")]
    OutputWriteError(String),

    /// Error serializing metadata
    #[error("Serialization error: {0}")]
    SerializationError(String),

    /// Error parsing URL
    #[error("Invalid URL '{url}': {message}")]
    InvalidUrl { url: String, message: String },

    /// Timeout occurred
    #[error("Timeout after {secs}s for {url}")]
    Timeout { url: String, secs: u64 },

    /// Generic internal error
    #[error("Internal error: {0}")]
    Internal(String),
}

/// Convenience alias for Result with our error type
pub type Result<T> = std::result::Result<T, ReconShotError>;
