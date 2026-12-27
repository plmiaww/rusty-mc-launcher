//! HTTP layer: JSON fetching and file downloads with SHA-1 verification.

use std::path::{Path, PathBuf};

use anyhow::Context;
use serde::de::DeserializeOwned;

use crate::error::{AppError, Result};
use crate::util;

pub const USER_AGENT: &str = "RustyLauncher/1.0 (+https://github.com/plmiaww)";

/// Thin wrapper around `reqwest::Client` with a launcher user agent.
#[derive(Clone)]
pub struct Downloader {
    client: reqwest::Client,
}

impl Downloader {
    pub fn new() -> Result<Self> {
        let client = reqwest::Client::builder()
            .user_agent(USER_AGENT)
            .build()
            .context("nie udało się utworzyć klienta HTTP")?;
        Ok(Self { client })
    }

    pub async fn get_json<T: DeserializeOwned>(&self, url: &str) -> Result<T> {
        Ok(self.client
            .get(url)
            .send()
            .await
            .with_context(|| format!("request failed: {url}"))?
            .error_for_status()
            .with_context(|| format!("HTTP error for {url}"))?
            .json::<T>()
            .await
            .with_context(|| format!("invalid JSON from {url}"))?)
    }

    pub async fn get_text(&self, url: &str) -> Result<String> {
        Ok(self.client
            .get(url)
            .send()
            .await
            .with_context(|| format!("request failed: {url}"))?
            .error_for_status()
            .with_context(|| format!("HTTP error for {url}"))?
            .text()
            .await
            .context("empty response body")?)
    }

    pub async fn get_bytes(&self, url: &str) -> Result<Vec<u8>> {
        Ok(self
            .client
            .get(url)
            .send()
            .await
            .with_context(|| format!("request failed: {url}"))?
            .error_for_status()
            .with_context(|| format!("HTTP error for {url}"))?
            .bytes()
            .await
            .context("empty response body")?
            .to_vec())
    }

    /// Downloads `url` into `dest` (with SHA-1 verification when `sha1` is given).
    /// Skips the download when the file already exists and matches.
    /// Tries fallback mirrors when the primary URL fails (e.g. old libraries
    /// no longer hosted on libraries.minecraft.net).
    pub async fn download_file(
        &self,
        url: &str,
        dest: &Path,
        sha1: Option<&str>,
        expected_size: Option<u64>,
    ) -> Result<()> {
        if let Some(parent) = dest.parent() {
            tokio::fs::create_dir_all(parent).await?;
        }
        if file_matches(dest, sha1, expected_size).await {
            return Ok(());
        }

        // Build list of URLs to try: primary first, then fallbacks.
        let mut urls: Vec<String> = Vec::new();
        urls.push(url.to_string());
        for fallback in generate_fallback_urls(url) {
            urls.push(fallback);
        }

        let mut last_error = None;
        for attempt_url in &urls {
            for _attempt in 0..2 {
                match self.get_bytes(attempt_url).await {
                    Ok(bytes) => {
                        if let Some(expected) = sha1 {
                            let actual = util::sha1_hex(&bytes);
                            if actual != expected {
                                last_error = Some(AppError::Sha1Mismatch {
                                    path: dest.display().to_string(),
                                    expected: expected.to_string(),
                                    actual,
                                });
                                continue;
                            }
                        }
                        let temp = temp_path(dest);
                        tokio::fs::write(&temp, &bytes).await?;
                        tokio::fs::rename(&temp, dest).await?;
                        return Ok(());
                    }
                    Err(error) => {
                        last_error = Some(error);
                        tokio::time::sleep(std::time::Duration::from_millis(300)).await;
                    }
                }
            }
        }
        Err(last_error.unwrap_or_else(|| AppError::Other("download failed".into())))
    }

    pub async fn download_to_string_if_missing(&self, url: &str, dest: &Path) -> Result<String> {
        if let Ok(existing) = tokio::fs::read_to_string(dest).await {
            return Ok(existing);
        }
        let text = self.get_text(url).await?;
        if let Some(parent) = dest.parent() {
            tokio::fs::create_dir_all(parent).await?;
        }
        tokio::fs::write(dest, &text).await?;
        Ok(text)
    }
}

fn temp_path(dest: &Path) -> PathBuf {
    let mut name = dest.file_name().map(|n| n.to_os_string()).unwrap_or_default();
    name.push(".part");
    dest.with_file_name(name)
}

async fn file_matches(dest: &Path, sha1: Option<&str>, expected_size: Option<u64>) -> bool {
    match tokio::fs::metadata(dest).await {
        Ok(meta) => {
            if let Some(size) = expected_size {
                if meta.len() != size {
                    return false;
                }
            }
            match sha1 {
                Some(expected) => util::sha1_hex_of_file(dest).ok().as_deref() == Some(expected),
                None => meta.len() > 0,
            }
        }
        Err(_) => false,
    }
}

/// Generates fallback download URLs when the primary mirror fails.
/// For `libraries.minecraft.net` URLs, also tries Maven Central and other mirrors.
fn generate_fallback_urls(url: &str) -> Vec<String> {
    let mut fallbacks = Vec::new();

    // If URL is on libraries.minecraft.net, try Maven Central and other mirrors.
    if let Some(rest) = url.strip_prefix("https://libraries.minecraft.net/") {
        fallbacks.push(format!("https://repo.maven.apache.org/maven2/{rest}"));
        fallbacks.push(format!("https://libraries.minecraft.net/{rest}")); // retry once more
    }

    fallbacks
}
