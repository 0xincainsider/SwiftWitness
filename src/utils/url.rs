use anyhow::{bail, Context, Result};
use tracing::debug;

/// Try to determine if a string looks like a URL or needs scheme prepended.
/// If no scheme is present, try http:// first, then https://
pub fn normalize_url(input: &str) -> Result<String> {
    let input = input.trim();

    if input.is_empty() {
        bail!("Empty URL string");
    }

    // If it already has a scheme, validate and return
    if input.starts_with("http://") || input.starts_with("https://") {
        let parsed = url::Url::parse(input).context(format!("Invalid URL: {}", input))?;
        return Ok(parsed.to_string());
    }

    // Try adding https:// first (preferred), then http:// as fallback
    for scheme in &["https://", "http://"] {
        let candidate = format!("{}{}", scheme, input);
        if url::Url::parse(&candidate).is_ok() {
            debug!(url = %candidate, "Normalized URL with scheme");
            return Ok(candidate);
        }
    }

    bail!(
        "Cannot parse as URL (tried https:// and http://): {}",
        input
    )
}

/// Check if a URL responds, returning the final URL after redirects and HTTP status
pub async fn check_url(url: &str, timeout: std::time::Duration) -> Result<(String, u16)> {
    let client = reqwest::Client::builder()
        .timeout(timeout)
        .redirect(reqwest::redirect::Policy::limited(10))
        .user_agent("Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/120.0.0.0 Safari/537.36")
        .build()?;

    let response = client.get(url).send().await?;
    let status = response.status().as_u16();
    let final_url = response.url().to_string();

    Ok((final_url, status))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_normalize_url_with_scheme() {
        let result = normalize_url("https://example.com").unwrap();
        assert_eq!(result, "https://example.com/");
    }

    #[test]
    fn test_normalize_url_without_scheme() {
        let result = normalize_url("example.com").unwrap();
        assert!(result.starts_with("https://"));
        assert!(result.contains("example.com"));
    }

    #[test]
    fn test_normalize_url_empty() {
        assert!(normalize_url("").is_err());
        assert!(normalize_url("   ").is_err());
    }

    #[test]
    fn test_normalize_url_subdomain() {
        let result = normalize_url("admin.example.com").unwrap();
        assert!(result.starts_with("https://"));
    }

    #[test]
    fn test_normalize_url_http() {
        let result = normalize_url("http://example.com").unwrap();
        assert_eq!(result, "http://example.com/");
    }
}
