use std::collections::{BTreeMap, BTreeSet};

use meilox_model::{SourcePermissionDiff, SourcePermissionsSnapshot};
use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::network::{NetworkPolicy, NetworkPolicyError};

const API1_ALLOWED_CAPABILITIES: &[&str] = &[
    "catalog.search",
    "catalog.track",
    "playback.resolve",
    "lyrics.get",
];

pub const CANONICAL_NETEASE_PACKAGE_ID: &str = "org.meilox.source.netease";
pub const CANONICAL_NETEASE_PROVIDER_ID: &str = "netease";

#[derive(Debug, Error, PartialEq, Eq)]
pub enum ManifestError {
    #[error("invalid JSON in manifest.json: {0}")]
    InvalidJson(String),
    #[error("invalid identifier '{field}': '{value}'")]
    InvalidIdentifier { field: &'static str, value: String },
    #[error("required metadata field '{0}' cannot be empty")]
    EmptyMetadataField(&'static str),
    #[error("duplicate config key '{0}'")]
    DuplicateConfigKey(String),
    #[error("invalid permission entry '{field}': '{value}'")]
    InvalidPermissionEntry { field: &'static str, value: String },
    #[error("providerId 'local' is reserved for the host")]
    ReservedLocalProvider,
    #[error(
        "providerId 'netease' is reserved for canonical package {CANONICAL_NETEASE_PACKAGE_ID}"
    )]
    ReservedNeteaseProvider,
    #[error("unsupported apiVersion {0}; only API 1 and 2 are supported")]
    UnsupportedApiVersion(u32),
    #[error("entry must be 'index.js', got '{0}'")]
    InvalidEntry(String),
    #[error("capability '{0}' is not permitted in API 1")]
    DisallowedApi1Capability(String),
    #[error("API 1 manifests cannot declare API 2 features, routes, links, or session keys")]
    Api2FieldsInApi1,
    #[error("invalid network grant: {0}")]
    NetworkGrant(#[from] NetworkPolicyError),
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PluginPermissions {
    #[serde(default)]
    pub network: Vec<String>,
    #[serde(default)]
    pub storage: bool,
    #[serde(default)]
    pub native_sdks: Vec<String>,
    #[serde(default)]
    pub effects: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PluginConfigField {
    pub key: String,
    pub label: String,
    #[serde(default)]
    pub secret: bool,
    #[serde(default)]
    pub required: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PluginManifest {
    pub id: String,
    #[serde(default)]
    pub provider_id: Option<String>,
    pub name: String,
    pub author: String,
    pub version: String,
    pub api_version: u32,
    pub entry: String,
    #[serde(default)]
    pub capabilities: Vec<String>,
    #[serde(default)]
    pub concurrent_read_operations: Vec<String>,
    #[serde(default)]
    pub concurrent_read_features: BTreeMap<String, Vec<String>>,
    #[serde(default)]
    pub catalog_batch_size: Option<u32>,
    #[serde(default)]
    pub discard_storage_keys: Vec<String>,
    #[serde(default)]
    pub permissions: PluginPermissions,
    #[serde(default)]
    pub features: BTreeMap<String, Vec<String>>,
    #[serde(default)]
    pub feature_routes: Vec<String>,
    #[serde(default)]
    pub link_hosts: Vec<String>,
    #[serde(default)]
    pub session_keys: Vec<String>,
    #[serde(default)]
    pub session_cookie_names: BTreeMap<String, Vec<String>>,
    #[serde(default)]
    pub search_types: Vec<String>,
    #[serde(default)]
    pub collection_types: Vec<String>,
    #[serde(default)]
    pub config: Vec<PluginConfigField>,
    #[serde(default)]
    pub description: Option<String>,
}

impl PluginManifest {
    pub fn is_read_only(&self, operation: &str) -> bool {
        !self.permissions.storage
            || self
                .concurrent_read_operations
                .iter()
                .any(|declared| declared == operation)
    }

    pub fn is_feature_read_only(&self, feature: &str, action: &str) -> bool {
        !self.permissions.storage
            || self
                .concurrent_read_features
                .get(feature)
                .is_some_and(|actions| actions.iter().any(|declared| declared == action))
    }

    pub fn declares_feature_action(&self, feature: &str, action: &str) -> bool {
        self.features
            .get(feature)
            .is_some_and(|actions| actions.iter().any(|declared| declared == action))
    }

    pub fn permissions_snapshot(&self) -> SourcePermissionsSnapshot {
        SourcePermissionsSnapshot {
            network: self.permissions.network.clone(),
            storage: self.permissions.storage,
            effects: self.permissions.effects.clone(),
            native_sdks: self.permissions.native_sdks.clone(),
        }
    }

    /// Computes added and removed permissions between a previously installed manifest and a candidate.
    pub fn diff_permissions(
        previous: Option<&SourcePermissionsSnapshot>,
        candidate: &SourcePermissionsSnapshot,
    ) -> SourcePermissionDiff {
        let Some(prev) = previous else {
            return SourcePermissionDiff {
                added_network: sorted_unique(&candidate.network),
                removed_network: Vec::new(),
                added_effects: sorted_unique(&candidate.effects),
                removed_effects: Vec::new(),
                added_native_sdks: sorted_unique(&candidate.native_sdks),
                removed_native_sdks: Vec::new(),
                storage_changed: candidate.storage.then_some((false, true)),
            };
        };
        let (added_network, removed_network) = diff_lists(&prev.network, &candidate.network);
        let (added_effects, removed_effects) = diff_lists(&prev.effects, &candidate.effects);
        let (added_native_sdks, removed_native_sdks) =
            diff_lists(&prev.native_sdks, &candidate.native_sdks);
        let storage_changed =
            (prev.storage != candidate.storage).then_some((prev.storage, candidate.storage));
        SourcePermissionDiff {
            added_network,
            removed_network,
            added_effects,
            removed_effects,
            added_native_sdks,
            removed_native_sdks,
            storage_changed,
        }
    }

    /// Returns the effective catalog provider ID (defaults to package `id`).
    pub fn effective_provider_id(&self) -> &str {
        self.provider_id.as_deref().unwrap_or(&self.id)
    }

    /// Parses and validates a `manifest.json` string against MeiloX API 1 & 2 rules.
    pub fn parse_and_validate(raw_json: &str) -> Result<Self, ManifestError> {
        let manifest: Self = serde_json::from_str(raw_json)
            .map_err(|e| ManifestError::InvalidJson(e.to_string()))?;
        manifest.validate()?;
        Ok(manifest)
    }

    pub fn validate(&self) -> Result<(), ManifestError> {
        if !is_valid_id(&self.id) {
            return Err(ManifestError::InvalidIdentifier {
                field: "id",
                value: self.id.clone(),
            });
        }
        let provider = self.effective_provider_id();
        if !is_valid_id(provider) {
            return Err(ManifestError::InvalidIdentifier {
                field: "providerId",
                value: provider.to_owned(),
            });
        }
        if self.name.trim().is_empty() {
            return Err(ManifestError::EmptyMetadataField("name"));
        }
        if self.author.trim().is_empty() {
            return Err(ManifestError::EmptyMetadataField("author"));
        }
        if self.version.trim().is_empty() {
            return Err(ManifestError::EmptyMetadataField("version"));
        }
        if provider == "local" {
            return Err(ManifestError::ReservedLocalProvider);
        }
        if provider == CANONICAL_NETEASE_PROVIDER_ID && self.id != CANONICAL_NETEASE_PACKAGE_ID {
            return Err(ManifestError::ReservedNeteaseProvider);
        }
        if self.entry != "index.js" {
            return Err(ManifestError::InvalidEntry(self.entry.clone()));
        }
        self.validate_declarations()?;
        match self.api_version {
            1 => {
                for cap in &self.capabilities {
                    if !API1_ALLOWED_CAPABILITIES.contains(&cap.as_str()) {
                        return Err(ManifestError::DisallowedApi1Capability(cap.clone()));
                    }
                }
                if !self.features.is_empty()
                    || !self.concurrent_read_features.is_empty()
                    || self.catalog_batch_size.is_some()
                    || !self.discard_storage_keys.is_empty()
                    || !self.feature_routes.is_empty()
                    || !self.link_hosts.is_empty()
                    || !self.session_keys.is_empty()
                    || !self.session_cookie_names.is_empty()
                    || !self.permissions.native_sdks.is_empty()
                    || !self.permissions.effects.is_empty()
                {
                    return Err(ManifestError::Api2FieldsInApi1);
                }
            }
            2 => self.validate_features()?,
            other => return Err(ManifestError::UnsupportedApiVersion(other)),
        }

        // Validate network grants using sandbox policy parser.
        let _ = NetworkPolicy::from_grants(&self.permissions.network)?;
        Ok(())
    }

    fn validate_declarations(&self) -> Result<(), ManifestError> {
        for cap in &self.capabilities {
            if cap.trim().is_empty() || cap.chars().any(char::is_whitespace) {
                return Err(ManifestError::InvalidPermissionEntry {
                    field: "capabilities",
                    value: cap.clone(),
                });
            }
        }
        for effect in &self.permissions.effects {
            if effect.trim().is_empty() || effect.chars().any(char::is_whitespace) {
                return Err(ManifestError::InvalidPermissionEntry {
                    field: "permissions.effects",
                    value: effect.clone(),
                });
            }
        }
        for sdk in &self.permissions.native_sdks {
            if sdk.trim().is_empty() || sdk.chars().any(char::is_whitespace) {
                return Err(ManifestError::InvalidPermissionEntry {
                    field: "permissions.nativeSdks",
                    value: sdk.clone(),
                });
            }
        }
        let mut config_keys = BTreeSet::new();
        for field in &self.config {
            if field.key.trim().is_empty() {
                return Err(ManifestError::EmptyMetadataField("config.key"));
            }
            if !config_keys.insert(field.key.as_str()) {
                return Err(ManifestError::DuplicateConfigKey(field.key.clone()));
            }
        }
        Ok(())
    }

    fn validate_features(&self) -> Result<(), ManifestError> {
        for (group, actions) in &self.features {
            if group.trim().is_empty() {
                return Err(ManifestError::InvalidPermissionEntry {
                    field: "features",
                    value: group.clone(),
                });
            }
            for action in actions {
                if action.trim().is_empty() || action.chars().any(char::is_whitespace) {
                    return Err(ManifestError::InvalidPermissionEntry {
                        field: "features",
                        value: format!("{group}.{action}"),
                    });
                }
            }
        }
        Ok(())
    }
}

fn sorted_unique(values: &[String]) -> Vec<String> {
    let set: BTreeSet<String> = values.iter().cloned().collect();
    set.into_iter().collect()
}

fn diff_lists(previous: &[String], candidate: &[String]) -> (Vec<String>, Vec<String>) {
    let prev_set: BTreeSet<&str> = previous.iter().map(String::as_str).collect();
    let next_set: BTreeSet<&str> = candidate.iter().map(String::as_str).collect();
    let added = next_set
        .difference(&prev_set)
        .map(|s| (*s).to_owned())
        .collect();
    let removed = prev_set
        .difference(&next_set)
        .map(|s| (*s).to_owned())
        .collect();
    (added, removed)
}

fn is_valid_id(id: &str) -> bool {
    let bytes = id.as_bytes();
    if !(3..=80).contains(&bytes.len()) {
        return false;
    }
    if !bytes[0].is_ascii_lowercase() {
        return false;
    }
    bytes
        .iter()
        .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'.' | b'_' | b'-'))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_reserved_local_and_spoofed_netease_provider() {
        let raw_local = r#"{
            "id": "org.example.local",
            "providerId": "local",
            "name": "Fake Local",
            "author": "Tester",
            "version": "1.0.0",
            "apiVersion": 2,
            "entry": "index.js"
        }"#;
        assert_eq!(
            PluginManifest::parse_and_validate(raw_local),
            Err(ManifestError::ReservedLocalProvider)
        );

        let raw_netease = r#"{
            "id": "org.evil.spoof",
            "providerId": "netease",
            "name": "Fake Netease",
            "author": "Tester",
            "version": "1.0.0",
            "apiVersion": 2,
            "entry": "index.js"
        }"#;
        assert_eq!(
            PluginManifest::parse_and_validate(raw_netease),
            Err(ManifestError::ReservedNeteaseProvider)
        );
    }

    #[test]
    fn enforces_api1_capability_ceiling() {
        let raw = r#"{
            "id": "org.example.api1",
            "name": "API 1 Plugin",
            "author": "Tester",
            "version": "1.0.0",
            "apiVersion": 1,
            "entry": "index.js",
            "capabilities": ["catalog.search", "feature.invoke"]
        }"#;
        assert_eq!(
            PluginManifest::parse_and_validate(raw),
            Err(ManifestError::DisallowedApi1Capability(
                "feature.invoke".to_owned()
            ))
        );
    }

    #[test]
    fn parses_api2_extended_fields_and_computes_permission_diff() {
        let raw = r#"{
            "id": "org.meilox.source.netease",
            "providerId": "netease",
            "name": "网易云音乐",
            "author": "MeiloX contributors",
            "version": "0.1.23",
            "apiVersion": 2,
            "entry": "index.js",
            "catalogBatchSize": 1000,
            "concurrentReadOperations": ["catalog.search"],
            "concurrentReadFeatures": { "login": ["sessionState"] },
            "discardStorageKeys": ["userId"],
            "capabilities": ["catalog.search", "feature.invoke"],
            "permissions": {
                "network": ["music.163.com", "interface.music.163.com"],
                "storage": true,
                "nativeSdks": ["netease.transport"],
                "effects": ["web.auth"]
            },
            "features": { "login": ["qrKey", "sessionState"] },
            "sessionKeys": ["cookie", "sessionType"],
            "sessionCookieNames": { "cookie": ["MUSIC_U"] }
        }"#;
        let manifest = PluginManifest::parse_and_validate(raw).expect("valid API 2 manifest");
        assert_eq!(manifest.catalog_batch_size, Some(1000));
        assert!(manifest.is_feature_read_only("login", "sessionState"));
        assert!(!manifest.is_feature_read_only("login", "qrKey"));

        let prev = SourcePermissionsSnapshot {
            network: vec!["music.163.com".into()],
            storage: false,
            effects: vec![],
            native_sdks: vec!["netease.transport".into()],
        };
        let next = manifest.permissions_snapshot();
        let diff = PluginManifest::diff_permissions(Some(&prev), &next);
        assert!(diff.has_expansion());
        assert_eq!(diff.added_network, vec!["interface.music.163.com"]);
        assert_eq!(diff.added_effects, vec!["web.auth"]);
        assert_eq!(diff.storage_changed, Some((false, true)));
    }

    #[test]
    fn rejects_empty_metadata_and_duplicate_config_keys() {
        let empty_name = r#"{
            "id": "org.example.bad",
            "name": "   ",
            "author": "Tester",
            "version": "1.0.0",
            "apiVersion": 2,
            "entry": "index.js"
        }"#;
        assert_eq!(
            PluginManifest::parse_and_validate(empty_name),
            Err(ManifestError::EmptyMetadataField("name"))
        );

        let dup_config = r#"{
            "id": "org.example.dup",
            "name": "Dup",
            "author": "Tester",
            "version": "1.0.0",
            "apiVersion": 2,
            "entry": "index.js",
            "config": [
                { "key": "cookie", "label": "A", "secret": true },
                { "key": "cookie", "label": "B", "secret": true }
            ]
        }"#;
        assert_eq!(
            PluginManifest::parse_and_validate(dup_config),
            Err(ManifestError::DuplicateConfigKey("cookie".to_owned()))
        );
    }
}
