//! Auto-updater: checks the GitHub repository for newer releases.
//!
//! Queries the GitHub Releases API for the latest version tag and compares it
//! against the current build version. Returns a download URL when a newer
//! release is available.

use semver::Version;

/// The GitHub repository that hosts Orbit releases.
const REPO_OWNER: &str = "notkaiyoki";
const REPO_NAME: &str = "orbit";
/// The current version (kept in sync with `Cargo.toml`).
pub const CURRENT_VERSION: &str = env!("CARGO_PKG_VERSION");

/// A newer release, if one is available.
#[derive(Debug, Clone)]
pub struct Update {
    pub version: Version,
    pub download_url: String,
    pub notes: String,
}

/// Check GitHub for a newer release. Returns `Ok(None)` when up to date.
pub fn check_for_update() -> anyhow::Result<Option<Update>> {
    let current = Version::parse(CURRENT_VERSION)?;

    let url = format!(
        "https://api.github.com/repos/{REPO_OWNER}/{REPO_NAME}/releases/latest"
    );

    let response = ureq::get(&url)
        .set("User-Agent", "orbit-updater")
        .set("Accept", "application/vnd.github+json")
        .call()?;

    let body = response.into_string()?;
    let json: serde_json::Value = serde_json::from_str(&body)?;

    let tag = json
        .get("tag_name")
        .and_then(|v| v.as_str())
        .unwrap_or_default()
        .to_string();

    // Strip a leading 'v' from the tag to parse as a semver version.
    let version_str = tag.trim_start_matches('v');
    let Ok(latest) = Version::parse(version_str) else {
        return Ok(None);
    };

    if latest <= current {
        return Ok(None);
    }

    // Find the Windows installer or binary asset.
    let download_url = json
        .get("assets")
        .and_then(|a| a.as_array())
        .and_then(|assets| {
            assets
                .iter()
                .find(|asset| {
                    let name = asset.get("name").and_then(|n| n.as_str()).unwrap_or_default();
                    name.ends_with(".exe")
                })
                .and_then(|asset| asset.get("browser_download_url"))
                .and_then(|u| u.as_str())
        })
        .unwrap_or_default()
        .to_string();

    let notes = json
        .get("body")
        .and_then(|b| b.as_str())
        .unwrap_or_default()
        .to_string();

    Ok(Some(Update {
        version: latest,
        download_url,
        notes,
    }))
}
