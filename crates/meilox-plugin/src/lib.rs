//! MeiloX `.meisource` API 1 & API 2 package validator, network sandbox policy,
//! and plugin metadata registry.

pub mod archive;
pub mod manifest;
pub mod network;

pub use archive::{
    InspectedPackage, PackageError, inspect_meisource_bytes, inspect_meisource_file,
};
pub use manifest::{ManifestError, PluginManifest, PluginPermissions};
pub use network::{NetworkPolicy, NetworkPolicyError};
