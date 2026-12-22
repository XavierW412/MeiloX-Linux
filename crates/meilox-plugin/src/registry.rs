//! Community & Official `MeiloX-Source-Registry` marketplace client and atomic package installer.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use reqwest::blocking::Client;
use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::archive::{
    InspectedPackage, PackageError, inspect_meisource_bytes, inspect_meisource_file,
};

pub const OFFICIAL_REGISTRY_INDEX_URL: &str =
    "https://raw.githubusercontent.com/MeiloX/MeiloX-Source-Registry/main/index.json";

#[derive(Debug, Error)]
pub enum RegistryError {
    #[error("network error fetching registry or package: {0}")]
    Network(String),
    #[error("invalid registry JSON: {0}")]
    Json(String),
    #[error("invalid package archive: {0}")]
    Package(#[from] PackageError),
    #[error("I/O error installing package: {0}")]
    Io(#[from] std::io::Error),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RegistrySourceEntry {
    pub package_id: String,
    pub provider_id: String,
    pub name: String,
    pub repository: String,
    pub package_path: String,
    pub api_version: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RegistryIndex {
    pub schema_version: u32,
    pub sources: Vec<RegistrySourceEntry>,
}

/// Returns the bundled official MeiloX registry snapshot for instant/offline browsing.
pub fn bundled_registry_fallback() -> RegistryIndex {
    RegistryIndex {
        schema_version: 2,
        sources: vec![
            RegistrySourceEntry {
                package_id: "org.meilox.source.netease".to_owned(),
                provider_id: "netease".to_owned(),
                name: "网易云音乐".to_owned(),
                repository: "https://github.com/MeiloX/MeiloX-Netease-Source".to_owned(),
                package_path: "netease.meisource".to_owned(),
                api_version: 2,
            },
            RegistrySourceEntry {
                package_id: "org.meilox.qqmusic".to_owned(),
                provider_id: "qqmusic".to_owned(),
                name: "QQ 音乐".to_owned(),
                repository: "https://github.com/MeiloX/MeiloX-QQMusic-Source".to_owned(),
                package_path: "qq-music.meisource".to_owned(),
                api_version: 2,
            },
            RegistrySourceEntry {
                package_id: "org.meilox.kugou".to_owned(),
                provider_id: "kugou".to_owned(),
                name: "酷狗概念版".to_owned(),
                repository: "https://github.com/MeiloX/MeiloX-Kugou-Source".to_owned(),
                package_path: "kugou.meisource".to_owned(),
                api_version: 2,
            },
        ],
    }
}

/// Fetches the live `MeiloX-Source-Registry` index over HTTPS, falling back gracefully on offline errors.
pub fn fetch_registry_index() -> RegistryIndex {
    let Ok(client) = Client::builder()
        .connect_timeout(Duration::from_secs(6))
        .timeout(Duration::from_secs(12))
        .build()
    else {
        return bundled_registry_fallback();
    };
    let Ok(resp) = client.get(OFFICIAL_REGISTRY_INDEX_URL).send() else {
        return bundled_registry_fallback();
    };
    if !resp.status().is_success() {
        return bundled_registry_fallback();
    }
    resp.json::<RegistryIndex>()
        .unwrap_or_else(|_| bundled_registry_fallback())
}

/// Resolves the immutable raw GitHub download URL for a registry entry.
pub fn resolve_package_download_url(entry: &RegistrySourceEntry) -> Option<String> {
    let repo_trimmed = entry.repository.trim_end_matches('/');
    let slug = repo_trimmed.strip_prefix("https://github.com/")?;
    if slug.is_empty() || entry.package_path.contains("..") || entry.package_path.starts_with('/') {
        return None;
    }
    Some(format!(
        "https://raw.githubusercontent.com/{slug}/HEAD/{}",
        entry.package_path
    ))
}

/// Downloads and validates a `.meisource` package from an official registry entry.
pub fn download_registry_package(
    entry: &RegistrySourceEntry,
) -> Result<(Vec<u8>, InspectedPackage), RegistryError> {
    let url = resolve_package_download_url(entry)
        .ok_or_else(|| RegistryError::Network("unsupported repository URL".to_owned()))?;
    let client = Client::builder()
        .connect_timeout(Duration::from_secs(8))
        .timeout(Duration::from_secs(20))
        .build()
        .map_err(|e| RegistryError::Network(e.to_string()))?;
    let resp = client
        .get(&url)
        .send()
        .map_err(|e| RegistryError::Network(e.to_string()))?;
    if !resp.status().is_success() {
        return Err(RegistryError::Network(format!("HTTP {}", resp.status())));
    }
    let bytes = resp
        .bytes()
        .map_err(|e| RegistryError::Network(e.to_string()))?
        .to_vec();
    let inspected = inspect_meisource_bytes(&bytes)?;
    Ok((bytes, inspected))
}

/// Atomically installs verified `.meisource` bytes & its assets into `plugins_root/<package_id>/`.
pub fn install_package_atomically(
    plugins_root: &Path,
    raw_bytes: &[u8],
) -> Result<(InspectedPackage, PathBuf), RegistryError> {
    let inspected = inspect_meisource_bytes(raw_bytes)?;
    let pkg_dir = plugins_root.join(&inspected.manifest.id);
    fs::create_dir_all(&pkg_dir)?;

    let final_archive = pkg_dir.join("package.meisource");
    let tmp_archive = pkg_dir.join("package.meisource.tmp");
    fs::write(&tmp_archive, raw_bytes)?;
    fs::rename(&tmp_archive, &final_archive)?;

    if !inspected.assets.is_empty() {
        let assets_dir = pkg_dir.join("assets");
        fs::create_dir_all(&assets_dir)?;
        for (asset_name, bytes) in &inspected.assets {
            let asset_path = assets_dir.join(asset_name);
            fs::write(asset_path, bytes)?;
        }
    }

    Ok((inspected, final_archive))
}

/// Loads an already-installed `.meisource` package from disk.
pub fn load_installed_package(
    plugins_root: &Path,
    package_id: &str,
) -> Result<InspectedPackage, RegistryError> {
    let archive_path = plugins_root.join(package_id).join("package.meisource");
    Ok(inspect_meisource_file(&archive_path)?)
}

/// Resolves an `asset://<name>` URI inside an installed package directory safely.
pub fn resolve_package_asset_path(
    plugins_root: &Path,
    package_id: &str,
    asset_uri: &str,
) -> Option<PathBuf> {
    let name = asset_uri.strip_prefix("asset://")?;
    if name.is_empty() || name.contains('/') || name.contains('\\') || name.contains("..") {
        return None;
    }
    let path = plugins_root.join(package_id).join("assets").join(name);
    path.is_file().then_some(path)
}

#[cfg(test)]
mod tests {
    use tempfile::tempdir;

    use super::*;

    #[test]
    fn installs_offline_mock_atomically_and_resolves_packaged_asset() {
        let dir = tempdir().expect("tempdir");
        let fixture = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/plugins/offline-mock.meisource");
        let raw = fs::read(&fixture).expect("read fixture");

        let (inspected, archive_path) =
            install_package_atomically(dir.path(), &raw).expect("install package");
        assert!(archive_path.is_file());
        assert_eq!(inspected.manifest.id, "org.meilox.mock");

        let reloaded = load_installed_package(dir.path(), "org.meilox.mock").expect("reload");
        assert_eq!(reloaded.sha256, inspected.sha256);

        let asset = resolve_package_asset_path(dir.path(), "org.meilox.mock", "asset://tone.wav")
            .expect("resolve tone.wav");
        assert!(asset.is_file());
        assert!(
            resolve_package_asset_path(dir.path(), "org.meilox.mock", "asset://../escape.wav")
                .is_none()
        );
    }

    #[test]
    fn resolves_github_raw_url_from_registry_entry() {
        let index = bundled_registry_fallback();
        let url = resolve_package_download_url(&index.sources[0]).expect("url");
        assert_eq!(
            url,
            "https://raw.githubusercontent.com/MeiloX/MeiloX-Netease-Source/HEAD/netease.meisource"
        );
    }
}
