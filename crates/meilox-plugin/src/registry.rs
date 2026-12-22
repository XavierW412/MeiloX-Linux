//! Community & Official `MeiloX-Source-Registry` marketplace client and atomic package installer.

use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use reqwest::blocking::Client;
use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::archive::{
    InspectedPackage, PackageError, inspect_meisource_bytes, inspect_meisource_file,
};
use crate::manifest::{CANONICAL_NETEASE_PACKAGE_ID, CANONICAL_NETEASE_PROVIDER_ID};

const MAX_PACKAGE_BYTES: u64 = 9 * 1024 * 1024;
const OFFICIAL_GITHUB_ORG_PREFIX: &str = "https://github.com/MeiloX/";

pub const OFFICIAL_REGISTRY_INDEX_URL: &str =
    "https://raw.githubusercontent.com/MeiloX/MeiloX-Source-Registry/main/index.json";

#[derive(Debug, Error)]
pub enum RegistryError {
    #[error("network error fetching registry or package: {0}")]
    Network(String),
    #[error("invalid registry JSON: {0}")]
    Json(String),
    #[error("untrusted or unsupported official source repository: {0}")]
    UntrustedSource(String),
    #[error("package digest mismatch: expected {expected}, got {actual}")]
    DigestMismatch { expected: String, actual: String },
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
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expected_sha256: Option<String>,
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
                package_id: CANONICAL_NETEASE_PACKAGE_ID.to_owned(),
                provider_id: CANONICAL_NETEASE_PROVIDER_ID.to_owned(),
                name: "网易云音乐".to_owned(),
                repository: "https://github.com/MeiloX/MeiloX-Netease-Source".to_owned(),
                package_path: "netease.meisource".to_owned(),
                api_version: 2,
                expected_sha256: None,
            },
            RegistrySourceEntry {
                package_id: "org.meilox.qqmusic".to_owned(),
                provider_id: "qqmusic".to_owned(),
                name: "QQ 音乐".to_owned(),
                repository: "https://github.com/MeiloX/MeiloX-QQMusic-Source".to_owned(),
                package_path: "qq-music.meisource".to_owned(),
                api_version: 2,
                expected_sha256: None,
            },
            RegistrySourceEntry {
                package_id: "org.meilox.kugou".to_owned(),
                provider_id: "kugou".to_owned(),
                name: "酷狗概念版".to_owned(),
                repository: "https://github.com/MeiloX/MeiloX-Kugou-Source".to_owned(),
                package_path: "kugou.meisource".to_owned(),
                api_version: 2,
                expected_sha256: None,
            },
        ],
    }
}

/// Fetches the live `MeiloX-Source-Registry` index over HTTPS without swallowing network errors.
pub fn fetch_registry_index_strict() -> Result<RegistryIndex, RegistryError> {
    let client = Client::builder()
        .connect_timeout(Duration::from_secs(6))
        .timeout(Duration::from_secs(12))
        .build()
        .map_err(|e| RegistryError::Network(e.to_string()))?;
    let resp = client
        .get(OFFICIAL_REGISTRY_INDEX_URL)
        .send()
        .map_err(|e| RegistryError::Network(e.to_string()))?;
    if !resp.status().is_success() {
        return Err(RegistryError::Network(format!("HTTP {}", resp.status())));
    }
    let index = resp
        .json::<RegistryIndex>()
        .map_err(|e| RegistryError::Json(e.to_string()))?;
    if index.schema_version == 0 || index.sources.is_empty() {
        return Err(RegistryError::Json(
            "registry index is empty or unsupported".to_owned(),
        ));
    }
    Ok(index)
}

/// Fetches the live `MeiloX-Source-Registry` index over HTTPS, falling back gracefully on offline errors.
pub fn fetch_registry_index() -> RegistryIndex {
    fetch_registry_index_strict().unwrap_or_else(|_| bundled_registry_fallback())
}

/// Resolves the official raw GitHub download URL for a verified official MeiloX registry entry.
pub fn resolve_package_download_url(entry: &RegistrySourceEntry) -> Option<String> {
    let repo_trimmed = entry.repository.trim_end_matches('/');
    let repo_name = repo_trimmed.strip_prefix(OFFICIAL_GITHUB_ORG_PREFIX)?;
    if repo_name.is_empty()
        || repo_name.contains('/')
        || repo_name.contains("..")
        || repo_name.contains('?')
        || repo_name.contains('#')
    {
        return None;
    }
    if entry.package_path.is_empty()
        || entry.package_path.contains("..")
        || entry.package_path.starts_with('/')
        || entry.package_path.contains('\\')
        || entry.package_path.contains('?')
        || entry.package_path.contains('#')
        || !entry.package_path.ends_with(".meisource")
    {
        return None;
    }
    Some(format!(
        "https://raw.githubusercontent.com/MeiloX/{repo_name}/HEAD/{}",
        entry.package_path
    ))
}

/// Verifies downloaded bytes against registry identity metadata and optional SHA-256 digest.
pub fn verify_registry_package_bytes(
    entry: &RegistrySourceEntry,
    bytes: &[u8],
) -> Result<InspectedPackage, RegistryError> {
    if bytes.len() as u64 > MAX_PACKAGE_BYTES {
        return Err(RegistryError::Network(
            "package exceeds archive limit".into(),
        ));
    }
    let inspected = inspect_meisource_bytes(bytes)?;
    if let Some(expected) = entry.expected_sha256.as_deref() {
        let normalized = expected.trim().to_ascii_lowercase();
        if !normalized.is_empty() && inspected.sha256 != normalized {
            return Err(RegistryError::DigestMismatch {
                expected: normalized,
                actual: inspected.sha256,
            });
        }
    }
    if inspected.manifest.id != entry.package_id
        || inspected.manifest.effective_provider_id() != entry.provider_id
        || inspected.manifest.api_version != entry.api_version
    {
        return Err(RegistryError::Json(
            "package identity does not match registry entry".into(),
        ));
    }
    Ok(inspected)
}

/// Downloads and validates a `.meisource` package from an official registry entry.
pub fn download_registry_package(
    entry: &RegistrySourceEntry,
) -> Result<(Vec<u8>, InspectedPackage), RegistryError> {
    let url = resolve_package_download_url(entry)
        .ok_or_else(|| RegistryError::UntrustedSource(entry.repository.clone()))?;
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
    let mut bytes = Vec::new();
    resp.take(MAX_PACKAGE_BYTES + 1).read_to_end(&mut bytes)?;
    let inspected = verify_registry_package_bytes(entry, &bytes)?;
    Ok((bytes, inspected))
}

/// Atomically installs or upgrades verified `.meisource` bytes & assets into
/// `plugins_root/<package_id>/`, preserving the previous working version if any step fails.
pub fn install_package_atomically(
    plugins_root: &Path,
    raw_bytes: &[u8],
) -> Result<(InspectedPackage, PathBuf), RegistryError> {
    let inspected = inspect_meisource_bytes(raw_bytes)?;
    fs::create_dir_all(plugins_root)?;

    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    let pkg_id = &inspected.manifest.id;
    let staging_dir = plugins_root.join(format!(".staging-{pkg_id}-{nonce}"));
    let backup_dir = plugins_root.join(format!(".backup-{pkg_id}-{nonce}"));
    let target_dir = plugins_root.join(pkg_id);

    let stage_result = (|| -> Result<(), RegistryError> {
        fs::create_dir_all(&staging_dir)?;
        let staged_archive = staging_dir.join("package.meisource");
        fs::write(&staged_archive, raw_bytes)?;
        if !inspected.assets.is_empty() {
            let assets_dir = staging_dir.join("assets");
            fs::create_dir_all(&assets_dir)?;
            for (asset_name, bytes) in &inspected.assets {
                fs::write(assets_dir.join(asset_name), bytes)?;
            }
        }
        // Re-verify staged archive on disk before swapping live directory.
        let verified = inspect_meisource_file(&staged_archive)?;
        if verified.sha256 != inspected.sha256 {
            return Err(RegistryError::DigestMismatch {
                expected: inspected.sha256.clone(),
                actual: verified.sha256,
            });
        }
        Ok(())
    })();
    if let Err(err) = stage_result {
        let _ = fs::remove_dir_all(&staging_dir);
        return Err(err);
    }

    let had_existing = target_dir.exists();
    if had_existing && let Err(err) = fs::rename(&target_dir, &backup_dir) {
        let _ = fs::remove_dir_all(&staging_dir);
        return Err(err.into());
    }

    if let Err(err) = fs::rename(&staging_dir, &target_dir) {
        if had_existing {
            let _ = fs::rename(&backup_dir, &target_dir);
        }
        let _ = fs::remove_dir_all(&staging_dir);
        return Err(err.into());
    }

    if had_existing {
        let _ = fs::remove_dir_all(&backup_dir);
    }

    let final_archive = target_dir.join("package.meisource");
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

    #[test]
    fn rejects_untrusted_repository_and_digest_mismatch() {
        let mut bad_repo = bundled_registry_fallback().sources[0].clone();
        bad_repo.repository = "https://github.com/evil-org/fake-netease".to_owned();
        assert!(resolve_package_download_url(&bad_repo).is_none());

        let fixture = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/plugins/offline-mock.meisource");
        let raw = fs::read(&fixture).expect("read fixture");
        let entry = RegistrySourceEntry {
            package_id: "org.meilox.mock".to_owned(),
            provider_id: "org.meilox.mock".to_owned(),
            name: "Mock".to_owned(),
            repository: "https://github.com/MeiloX/MeiloX-Mock".to_owned(),
            package_path: "offline-mock.meisource".to_owned(),
            api_version: 1,
            expected_sha256: Some("0".repeat(64)),
        };
        assert!(matches!(
            verify_registry_package_bytes(&entry, &raw),
            Err(RegistryError::DigestMismatch { .. })
        ));
    }

    #[test]
    fn failed_corrupt_upgrade_preserves_previous_installed_package() {
        let dir = tempdir().expect("tempdir");
        let fixture = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/plugins/offline-mock.meisource");
        let raw = fs::read(&fixture).expect("read fixture");

        let (initial, _) = install_package_atomically(dir.path(), &raw).expect("initial install");
        assert!(install_package_atomically(dir.path(), b"corrupt-bytes").is_err());

        let still_valid =
            load_installed_package(dir.path(), "org.meilox.mock").expect("previous stays intact");
        assert_eq!(still_valid.sha256, initial.sha256);
    }
}
