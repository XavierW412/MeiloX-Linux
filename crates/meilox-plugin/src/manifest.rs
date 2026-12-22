use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::network::{NetworkPolicy, NetworkPolicyError};

const API1_ALLOWED_CAPABILITIES: &[&str] = &[
    "catalog.search",
    "catalog.track",
    "playback.resolve",
    "lyrics.get",
];

const CANONICAL_NETEASE_PACKAGE_ID: &str = "org.meilox.source.netease";

#[derive(Debug, Error, PartialEq, Eq)]
pub enum ManifestError {
    #[error("invalid JSON in manifest.json: {0}")]
    InvalidJson(String),
    #[error("invalid identifier '{field}': '{value}'")]
    InvalidIdentifier { field: &'static str, value: String },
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

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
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
    pub config: Vec<PluginConfigField>,
    #[serde(default)]
    pub description: Option<String>,
}

impl PluginManifest {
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
        if provider == "local" {
            return Err(ManifestError::ReservedLocalProvider);
        }
        if provider == "netease" && self.id != CANONICAL_NETEASE_PACKAGE_ID {
            return Err(ManifestError::ReservedNeteaseProvider);
        }
        if self.entry != "index.js" {
            return Err(ManifestError::InvalidEntry(self.entry.clone()));
        }
        match self.api_version {
            1 => {
                for cap in &self.capabilities {
                    if !API1_ALLOWED_CAPABILITIES.contains(&cap.as_str()) {
                        return Err(ManifestError::DisallowedApi1Capability(cap.clone()));
                    }
                }
                if !self.features.is_empty()
                    || !self.feature_routes.is_empty()
                    || !self.link_hosts.is_empty()
                    || !self.session_keys.is_empty()
                    || !self.permissions.native_sdks.is_empty()
                    || !self.permissions.effects.is_empty()
                {
                    return Err(ManifestError::Api2FieldsInApi1);
                }
            }
            2 => {}
            other => return Err(ManifestError::UnsupportedApiVersion(other)),
        }

        // Validate network grants using sandbox policy parser.
        let _ = NetworkPolicy::from_grants(&self.permissions.network)?;
        Ok(())
    }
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
}
