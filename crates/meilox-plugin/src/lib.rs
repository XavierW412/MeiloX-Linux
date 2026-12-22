//! MeiloX `.meisource` API 1 & API 2 sandbox runtime, validator, pure-Rust `netease.transport`
//! wire codec, AES-256-GCM secret vault, and `MeiloX-Source-Registry` marketplace client.

pub mod archive;
pub mod codec;
pub mod manifest;
pub mod network;
pub mod registry;
pub mod runtime;
pub mod vault;

pub use archive::{
    InspectedPackage, PackageError, inspect_meisource_bytes, inspect_meisource_file,
};
pub use codec::{
    CodecError, EapiEncoded, WeapiEncoded, decrypt_eapi_bytes, encrypt_eapi, encrypt_weapi,
};
pub use manifest::{ManifestError, PluginConfigField, PluginManifest, PluginPermissions};
pub use network::{NetworkPolicy, NetworkPolicyError};
pub use registry::{
    OFFICIAL_REGISTRY_INDEX_URL, RegistryError, RegistryIndex, RegistrySourceEntry,
    bundled_registry_fallback, download_registry_package, fetch_registry_index,
    install_package_atomically, load_installed_package, resolve_package_asset_path,
};
pub use runtime::{InvocationContext, InvocationOutput, RuntimeError, execute_operation};
pub use vault::{PluginVault, VaultError};
