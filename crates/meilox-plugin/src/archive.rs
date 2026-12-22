use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::{Cursor, Read};
use std::path::Path;

use meilox_model::InstalledSourceSummary;
use sha2::{Digest, Sha256};
use thiserror::Error;
use zip::ZipArchive;

use crate::manifest::{ManifestError, PluginManifest};

const MAX_ARCHIVE_ENTRIES: usize = 64;
const MAX_SCRIPT_BYTES: usize = 256 * 1024;
const MAX_META_BYTES: usize = 64 * 1024;
const MAX_ASSET_BYTES: usize = 4 * 1024 * 1024;
const MAX_TOTAL_EXTRACTED_BYTES: usize = 8 * 1024 * 1024;

const ALLOWED_AUDIO_EXTENSIONS: &[&str] = &["wav", "mp3", "flac", "ogg", "opus", "m4a", "aac"];

#[derive(Debug, Error)]
pub enum PackageError {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("invalid zip archive: {0}")]
    InvalidZip(#[from] zip::result::ZipError),
    #[error("archive exceeds entry limit ({0} > {MAX_ARCHIVE_ENTRIES})")]
    TooManyEntries(usize),
    #[error("disallowed archive path '{0}'")]
    DisallowedPath(String),
    #[error("duplicate archive path '{0}'")]
    DuplicatePath(String),
    #[error("entry '{path}' exceeds byte limit ({size} > {limit})")]
    EntryTooLarge {
        path: String,
        size: usize,
        limit: usize,
    },
    #[error("extracted archive exceeds total 8 MiB budget")]
    TotalSizeExceeded,
    #[error("missing required file '{0}'")]
    MissingRequiredFile(&'static str),
    #[error("file '{0}' is not valid UTF-8")]
    InvalidUtf8(String),
    #[error("manifest validation failed: {0}")]
    Manifest(#[from] ManifestError),
}

#[derive(Debug, Clone)]
pub struct InspectedPackage {
    pub manifest: PluginManifest,
    pub script_source: String,
    pub license_text: Option<String>,
    pub notice_text: Option<String>,
    pub assets: BTreeMap<String, Vec<u8>>,
    pub sha256: String,
}

impl InspectedPackage {
    pub fn to_summary(&self, enabled: bool) -> InstalledSourceSummary {
        InstalledSourceSummary {
            package_id: self.manifest.id.clone(),
            provider_id: self.manifest.effective_provider_id().to_owned(),
            name: self.manifest.name.clone(),
            author: self.manifest.author.clone(),
            version: self.manifest.version.clone(),
            api_version: self.manifest.api_version,
            enabled,
            capabilities: self.manifest.capabilities.clone(),
            network_grants: self.manifest.permissions.network.clone(),
            sha256: self.sha256.clone(),
        }
    }
}

pub fn inspect_meisource_file(path: &Path) -> Result<InspectedPackage, PackageError> {
    let bytes = fs::read(path)?;
    inspect_meisource_bytes(&bytes)
}

pub fn inspect_meisource_bytes(bytes: &[u8]) -> Result<InspectedPackage, PackageError> {
    let sha256 = hex::encode(Sha256::digest(bytes));
    let mut archive = ZipArchive::new(Cursor::new(bytes))?;
    if archive.len() > MAX_ARCHIVE_ENTRIES {
        return Err(PackageError::TooManyEntries(archive.len()));
    }

    let mut seen = BTreeSet::new();
    let mut total_bytes = 0usize;
    let mut manifest_raw: Option<String> = None;
    let mut script_raw: Option<String> = None;
    let mut license_text: Option<String> = None;
    let mut notice_text: Option<String> = None;
    let mut assets = BTreeMap::new();

    for i in 0..archive.len() {
        let entry = archive.by_index(i)?;
        let name = entry.name().to_owned();
        if entry.is_dir() || name.ends_with('/') {
            return Err(PackageError::DisallowedPath(name));
        }
        if !seen.insert(name.clone()) {
            return Err(PackageError::DuplicatePath(name));
        }

        let limit = match classify_allowed_path(&name) {
            Some(EntryKind::Manifest | EntryKind::License | EntryKind::Notice) => MAX_META_BYTES,
            Some(EntryKind::Script) => MAX_SCRIPT_BYTES,
            Some(EntryKind::Asset) => MAX_ASSET_BYTES,
            None => return Err(PackageError::DisallowedPath(name)),
        };

        let mut buf = Vec::new();
        entry.take((limit + 1) as u64).read_to_end(&mut buf)?;
        if buf.len() > limit {
            return Err(PackageError::EntryTooLarge {
                path: name,
                size: buf.len(),
                limit,
            });
        }
        total_bytes = total_bytes.saturating_add(buf.len());
        if total_bytes > MAX_TOTAL_EXTRACTED_BYTES {
            return Err(PackageError::TotalSizeExceeded);
        }

        match classify_allowed_path(&name) {
            Some(EntryKind::Manifest) => {
                manifest_raw = Some(
                    String::from_utf8(buf).map_err(|_| PackageError::InvalidUtf8(name.clone()))?,
                );
            }
            Some(EntryKind::Script) => {
                script_raw = Some(
                    String::from_utf8(buf).map_err(|_| PackageError::InvalidUtf8(name.clone()))?,
                );
            }
            Some(EntryKind::License) => {
                license_text = Some(
                    String::from_utf8(buf).map_err(|_| PackageError::InvalidUtf8(name.clone()))?,
                );
            }
            Some(EntryKind::Notice) => {
                notice_text = Some(
                    String::from_utf8(buf).map_err(|_| PackageError::InvalidUtf8(name.clone()))?,
                );
            }
            Some(EntryKind::Asset) => {
                let asset_name = name
                    .strip_prefix("assets/")
                    .ok_or_else(|| PackageError::DisallowedPath(name.clone()))?
                    .to_owned();
                assets.insert(asset_name, buf);
            }
            None => unreachable!(),
        }
    }

    let manifest_str = manifest_raw.ok_or(PackageError::MissingRequiredFile("manifest.json"))?;
    let script_source = script_raw.ok_or(PackageError::MissingRequiredFile("index.js"))?;
    let manifest = PluginManifest::parse_and_validate(&manifest_str)?;

    Ok(InspectedPackage {
        manifest,
        script_source,
        license_text,
        notice_text,
        assets,
        sha256,
    })
}

enum EntryKind {
    Manifest,
    Script,
    License,
    Notice,
    Asset,
}

fn classify_allowed_path(path: &str) -> Option<EntryKind> {
    if path.starts_with('/') || path.contains('\\') || path.contains("..") {
        return None;
    }
    match path {
        "manifest.json" => Some(EntryKind::Manifest),
        "index.js" => Some(EntryKind::Script),
        "LICENSE" => Some(EntryKind::License),
        "NOTICE" => Some(EntryKind::Notice),
        other => {
            let file_name = other.strip_prefix("assets/")?;
            if file_name.is_empty() || file_name.contains('/') {
                return None;
            }
            let ext = file_name.rsplit('.').next()?.to_ascii_lowercase();
            if ALLOWED_AUDIO_EXTENSIONS.contains(&ext.as_str()) {
                Some(EntryKind::Asset)
            } else {
                None
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::io::Write;
    use std::path::PathBuf;

    use zip::write::SimpleFileOptions;

    use super::*;

    #[test]
    fn validates_upstream_offline_mock_meisource_fixture() {
        let fixture = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/plugins/offline-mock.meisource");
        let inspected = inspect_meisource_file(&fixture).expect("upstream fixture should be valid");
        assert_eq!(inspected.manifest.api_version, 1);
        assert_eq!(inspected.manifest.entry, "index.js");
        assert_ne!(inspected.script_source, "");
        assert!(inspected.assets.contains_key("tone.wav"));
        assert_eq!(inspected.sha256.len(), 64);
    }

    #[test]
    fn rejects_path_traversal_and_executable_payloads() {
        let mut cursor = Cursor::new(Vec::new());
        {
            let mut writer = zip::ZipWriter::new(&mut cursor);
            writer
                .start_file("../evil.sh", SimpleFileOptions::default())
                .expect("start file");
            writer.write_all(b"#!/bin/sh").expect("write");
            writer.finish().expect("finish");
        }
        let err = inspect_meisource_bytes(&cursor.into_inner()).unwrap_err();
        assert!(matches!(err, PackageError::DisallowedPath(_)));
    }
}
