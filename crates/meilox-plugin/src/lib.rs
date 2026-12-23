//! MeiloX `.meisource` API 1 & API 2 sandbox runtime, validator, pure-Rust `netease.transport`
//! wire codec, AES-256-GCM secret vault, and `MeiloX-Source-Registry` marketplace client.

pub mod archive;
pub mod codec;
pub mod effects;
pub mod lyrics_fetch;
pub mod manifest;
pub mod media;
pub mod network;
pub mod registry;
pub mod runtime;
pub mod vault;

pub use archive::{
    InspectedPackage, PackageError, inspect_meisource_bytes, inspect_meisource_file,
    pack_meisource_bytes,
};
pub use codec::{
    CodecError, EapiEncoded, WeapiEncoded, decrypt_eapi_bytes, encode_api_form_fields,
    encrypt_eapi, encrypt_weapi,
};
pub use effects::{
    BUILTIN_CONTINUE_EFFECT, ContinuationBinding, ContinuationError, ContinuationStore,
    HostEffectOutcome, HostEffectRequest, IssueContinuationParams, MAX_EFFECT_STEPS,
    PendingContinuation, PluginErrorEnvelope, build_continuation_parameters,
    parse_source_error_code,
};
pub use manifest::{
    CANONICAL_NETEASE_PACKAGE_ID, CANONICAL_NETEASE_PROVIDER_ID, ManifestError, PluginConfigField,
    PluginManifest, PluginPermissions,
};
pub use network::{NetworkPolicy, NetworkPolicyError};
pub use registry::{
    OFFICIAL_REGISTRY_INDEX_URL, RegistryError, RegistryIndex, RegistrySourceEntry,
    bundled_registry_fallback, download_registry_package, fetch_registry_index,
    fetch_registry_index_strict, install_package_atomically, load_installed_package,
    resolve_package_asset_path, resolve_package_download_url, verify_registry_package_bytes,
};
pub use runtime::{
    HttpTransport, InvocationContext, InvocationOutput, InvocationStep, MAX_HTTP_HOPS,
    RawHttpRequest, RawHttpResponse, ReqwestTransport, RuntimeError, TransportError,
    execute_feature_invoke, execute_operation, execute_operation_step,
    execute_operation_with_transport,
};
pub use vault::{PluginVault, VaultError};

pub use lyrics_fetch::{RawNeteaseLyrics, fetch_netease_lyrics_raw};
pub use media::{
    InMemoryMediaResource, MAX_MEDIA_BYTES, MediaCachePolicy, OpenedMediaStream,
    buffer_audio_resource, fetch_audio_resource_in_memory, infer_audio_extension,
    open_audio_resource_stream,
};
