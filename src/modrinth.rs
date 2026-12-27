//! Modrinth API integration for browsing and downloading mods.

use serde::Deserialize;

use crate::download::Downloader;
use crate::error::Result;

/// A single Modrinth search hit.
#[derive(Debug, Clone, Deserialize)]
pub struct ModHit {
    pub title: String,
    pub slug: String,
    pub description: Option<String>,
    pub versions: Vec<String>,
    pub loaders: Vec<String>,
    pub downloads: u64,
    pub icon_url: Option<String>,
}

impl ModHit {
    pub fn new(title: &str, slug: &str) -> Self {
        Self {
            title: title.to_string(),
            slug: slug.to_string(),
            description: None,
            versions: Vec::new(),
            loaders: Vec::new(),
            downloads: 0,
            icon_url: None,
        }
    }
}

/// A single Modrinth version file.
#[derive(Debug, Clone, Deserialize)]
pub struct ModVersionFile {
    pub filename: String,
    pub url: String,
    pub size: Option<u64>,
    pub sha1: Option<String>,
}

/// A single Modrinth version.
#[derive(Debug, Clone, Deserialize)]
pub struct ModVersion {
    pub version_number: String,
    pub files: Vec<ModVersionFile>,
    pub loaders: Vec<String>,
    pub game_versions: Vec<String>,
}

/// Search Modrinth for mods matching the query.
pub async fn search_mods(
    d: &Downloader,
    query: &str,
    limit: usize,
) -> Result<Vec<ModHit>> {
    let url = format!(
        "https://api.modrinth.com/v2/search?query={}&limit={}&facets=[]",
        urlencoding::encode(query),
        limit
    );
    #[derive(Deserialize)]
    struct SearchResponse {
        hits: Vec<ModHit>,
    }
    let resp: SearchResponse = d.get_json(&url).await?;
    Ok(resp.hits)
}

/// Get available versions for a mod slug.
pub async fn get_mod_versions(d: &Downloader, slug: &str) -> Result<Vec<ModVersion>> {
    let url = format!("https://api.modrinth.com/v2/project/{}/version", slug);
    let versions: Vec<ModVersion> = d.get_json(&url).await?;
    Ok(versions)
}