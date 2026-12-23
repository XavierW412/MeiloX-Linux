//! Isolated QuickJS `.meisource` API 1 & API 2 execution runtime.
//!
//! Enforces strict sandbox limits:
//! - 32 MiB JS heap
//! - 1 MiB JS stack
//! - 3s wall-clock evaluation watchdog
//! - 20s operation timeout
//! - Maximum 4 bounded HTTPS:443 hops per operation (initial request + redirects + `onResponse` combined)
//! - Cross-origin redirect credential header stripping
//! - Fresh 256-byte CSPRNG `context.secureRandomBase64` on every evaluation & `onResponse`

use std::collections::BTreeMap;
use std::io::Read;
use std::time::{Duration, Instant};

use base64::Engine;
use base64::engine::general_purpose::STANDARD as BASE64;
use rand::RngCore;
use reqwest::Method;
use reqwest::blocking::Client;
use rquickjs::{Context, Runtime};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use thiserror::Error;
use url::Url;

use crate::archive::InspectedPackage;
use crate::codec::{decrypt_eapi_bytes, encode_api_form_fields, encrypt_eapi, encrypt_weapi};
use crate::effects::{BUILTIN_CONTINUE_EFFECT, HostEffectRequest, PluginErrorEnvelope};
use crate::network::{NetworkPolicy, NetworkPolicyError};

const JS_HEAP_LIMIT_BYTES: usize = 32 * 1024 * 1024;
const JS_STACK_LIMIT_BYTES: usize = 1024 * 1024;
const JS_EVAL_TIMEOUT: Duration = Duration::from_secs(3);
const OPERATION_TIMEOUT: Duration = Duration::from_secs(20);
pub const MAX_HTTP_HOPS: usize = 4;
const MAX_REQUEST_BODY_BYTES: usize = 256 * 1024;
const MAX_RESPONSE_BODY_BYTES: usize = 4 * 1024 * 1024;

const SENSITIVE_REDIRECT_HEADERS: &[&str] = &[
    "cookie",
    "authorization",
    "proxy-authorization",
    "x-music-u",
    "x-anticheattoken",
    "x-login-chain-id",
];

#[derive(Debug, Error)]
pub enum RuntimeError {
    #[error("QuickJS runtime initialization or execution failed: {0}")]
    Js(String),
    #[error("plugin evaluation timed out (> 3s watchdog or > 20s operation budget)")]
    Timeout,
    #[error("operation '{0}' is not declared in manifest capabilities")]
    UndeclaredCapability(String),
    #[error("feature action '{feature}.{action}' is not declared in manifest features")]
    UndeclaredFeature { feature: String, action: String },
    #[error("host effect '{0}' is not declared in manifest permissions.effects")]
    UndeclaredEffect(String),
    #[error("external $continuation payload is forbidden on initial plugin invocation")]
    ForgedContinuation,
    #[error("network policy violation: {0}")]
    NetworkPolicy(#[from] NetworkPolicyError),
    #[error("SDK '{0}' is not declared in manifest permissions.nativeSdks")]
    UndeclaredSdk(String),
    #[error("operation exceeded maximum {MAX_HTTP_HOPS} HTTP hops")]
    TooManyHops,
    #[error("HTTP request body exceeds 256 KiB limit")]
    RequestTooLarge,
    #[error("HTTP response body exceeds 4 MiB limit")]
    ResponseTooLarge,
    #[error("HTTP transport failed: {0}")]
    Transport(String),
    #[error("read-only plugin invocation attempted to mutate storage")]
    ReadOnlyStorageMutation,
    #[error("invalid JSON response from plugin: {0}")]
    InvalidResponse(String),
}

#[derive(Debug, Clone, Default)]
pub struct InvocationContext {
    pub config: BTreeMap<String, String>,
    pub storage: BTreeMap<String, String>,
    pub read_only_storage: bool,
    pub account_user_id: Option<String>,
}

#[derive(Debug, Clone)]
pub struct InvocationOutput {
    pub result: Value,
    pub updated_storage: Option<BTreeMap<String, String>>,
}

#[derive(Debug, Clone)]
pub enum InvocationStep {
    Completed {
        result: Value,
        updated_storage: Option<BTreeMap<String, String>>,
        used_http_hops: usize,
        last_http_status: Option<u16>,
    },
    HostEffect {
        effect: HostEffectRequest,
        updated_storage: Option<BTreeMap<String, String>>,
        used_http_hops: usize,
    },
    PluginError {
        error: PluginErrorEnvelope,
        raw_result: Value,
        updated_storage: Option<BTreeMap<String, String>>,
        used_http_hops: usize,
    },
}

/// Wire-level HTTP request emitted by the sandbox after `netease.transport` encoding.
#[derive(Debug, Clone)]
pub struct RawHttpRequest {
    pub method: String,
    pub url: Url,
    pub headers: Vec<(String, String)>,
    pub body: Option<Vec<u8>>,
    pub timeout: Duration,
}

/// Wire-level HTTP response returned to the sandbox before `eapi` decryption / decoding.
#[derive(Debug, Clone)]
pub struct RawHttpResponse {
    pub status: u16,
    pub headers: Vec<(String, String)>,
    pub set_cookies: Vec<String>,
    pub body: Vec<u8>,
}

#[derive(Debug, Clone)]
pub enum TransportError {
    Timeout,
    Network(String),
    ResponseTooLarge,
}

/// Pluggable HTTP transport enabling deterministic offline replay and security boundary tests.
pub trait HttpTransport {
    fn send(&self, request: &RawHttpRequest) -> Result<RawHttpResponse, TransportError>;
}

/// Production HTTPS transport using `reqwest::blocking::Client` with redirects disabled so
/// every redirect hop is explicitly verified and counted against `MAX_HTTP_HOPS`.
pub struct ReqwestTransport {
    client: Client,
}

impl ReqwestTransport {
    pub fn new() -> Result<Self, RuntimeError> {
        static SHARED_CLIENT: std::sync::OnceLock<Client> = std::sync::OnceLock::new();
        if let Some(existing) = SHARED_CLIENT.get() {
            return Ok(Self {
                client: existing.clone(),
            });
        }
        let client = Client::builder()
            .connect_timeout(Duration::from_secs(8))
            .timeout(Duration::from_secs(15))
            .pool_max_idle_per_host(8)
            .no_proxy()
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .map_err(|e| RuntimeError::Transport(e.to_string()))?;
        let _ = SHARED_CLIENT.set(client.clone());
        Ok(Self { client })
    }
}

impl HttpTransport for ReqwestTransport {
    fn send(&self, request: &RawHttpRequest) -> Result<RawHttpResponse, TransportError> {
        let method = match request.method.as_str() {
            "POST" => Method::POST,
            "PUT" => Method::PUT,
            "PATCH" => Method::PATCH,
            "DELETE" => Method::DELETE,
            "HEAD" => Method::HEAD,
            _ => Method::GET,
        };
        let mut builder = self
            .client
            .request(method, request.url.clone())
            .timeout(request.timeout);
        for (k, v) in &request.headers {
            builder = builder.header(k, v);
        }
        if let Some(body) = &request.body {
            builder = builder.body(body.clone());
        }
        let response = builder.send().map_err(|err| {
            if err.is_timeout() {
                TransportError::Timeout
            } else {
                TransportError::Network(err.without_url().to_string())
            }
        })?;

        let status = response.status().as_u16();
        let mut headers = Vec::new();
        let mut set_cookies = Vec::new();
        for (k, v) in response.headers() {
            if let Ok(val_str) = v.to_str() {
                if k.as_str().eq_ignore_ascii_case("set-cookie") {
                    set_cookies.push(val_str.to_owned());
                } else {
                    headers.push((k.as_str().to_owned(), val_str.to_owned()));
                }
            }
        }

        let mut body = Vec::new();
        response
            .take((MAX_RESPONSE_BODY_BYTES + 1) as u64)
            .read_to_end(&mut body)
            .map_err(|e| TransportError::Network(e.to_string()))?;
        if body.len() > MAX_RESPONSE_BODY_BYTES {
            return Err(TransportError::ResponseTooLarge);
        }

        Ok(RawHttpResponse {
            status,
            headers,
            set_cookies,
            body,
        })
    }
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct PluginSdkConfig {
    mode: Option<String>,
    signing_path: Option<String>,
    weapi_key: Option<String>,
    form_fields: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct PluginNetworkRequest {
    url: String,
    #[serde(default)]
    method: Option<String>,
    #[serde(default)]
    headers: BTreeMap<String, String>,
    #[serde(default)]
    body: Option<String>,
    #[serde(default)]
    body_encoding: Option<String>,
    #[serde(default)]
    response_encoding: Option<String>,
    #[serde(default)]
    include_final_url: bool,
    #[serde(default)]
    sdk: Option<String>,
    #[serde(default)]
    sdk_config: Option<PluginSdkConfig>,
    #[serde(default)]
    error_response: bool,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct HostHttpResponse {
    #[serde(skip_serializing_if = "Option::is_none")]
    final_url: Option<String>,
    status: u16,
    headers: BTreeMap<String, String>,
    body: String,
    set_cookies: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    body_base64: Option<String>,
}

/// Executes a single `.meisource` operation in a fresh, bounded QuickJS sandbox.
/// Backwards-compatible wrapper that returns raw JSON results or plugin errors.
pub fn execute_operation(
    package: &InspectedPackage,
    operation: &str,
    parameters: &Value,
    ctx_input: &InvocationContext,
) -> Result<InvocationOutput, RuntimeError> {
    let transport = ReqwestTransport::new()?;
    let step = execute_operation_with_transport(
        package, operation, parameters, ctx_input, &transport, 0, false,
    )?;
    match step {
        InvocationStep::Completed {
            result,
            updated_storage,
            ..
        } => Ok(InvocationOutput {
            result,
            updated_storage,
        }),
        InvocationStep::PluginError {
            raw_result,
            updated_storage,
            ..
        } => Ok(InvocationOutput {
            result: raw_result,
            updated_storage,
        }),
        InvocationStep::HostEffect {
            effect,
            updated_storage,
            ..
        } => Ok(InvocationOutput {
            result: json!({
                "hostEffect": {
                    "type": effect.effect_type,
                    "parameters": effect.parameters,
                },
                "continuation": effect.continuation,
            }),
            updated_storage,
        }),
    }
}

/// Executes a single operation step and returns a structured [`InvocationStep`].
pub fn execute_operation_step(
    package: &InspectedPackage,
    operation: &str,
    parameters: &Value,
    ctx_input: &InvocationContext,
    initial_http_hops: usize,
    allow_continuation_param: bool,
) -> Result<InvocationStep, RuntimeError> {
    let transport = ReqwestTransport::new()?;
    execute_operation_with_transport(
        package,
        operation,
        parameters,
        ctx_input,
        &transport,
        initial_http_hops,
        allow_continuation_param,
    )
}

/// Convenience helper for invoking a declared `feature.invoke` action with strict validation.
pub fn execute_feature_invoke(
    package: &InspectedPackage,
    feature: &str,
    action: &str,
    parameters: &Value,
    ctx_input: &InvocationContext,
) -> Result<InvocationStep, RuntimeError> {
    let transport = ReqwestTransport::new()?;
    execute_operation_with_transport(
        package,
        "feature.invoke",
        &json!({
            "feature": feature,
            "action": action,
            "parameters": parameters,
        }),
        ctx_input,
        &transport,
        0,
        false,
    )
}

/// Full sandbox executor supporting pluggable [`HttpTransport`], shared HTTP hop accounting
/// across continuations, strict `feature.invoke` declaration checks, and typed effect/error steps.
pub fn execute_operation_with_transport(
    package: &InspectedPackage,
    operation: &str,
    parameters: &Value,
    ctx_input: &InvocationContext,
    transport: &dyn HttpTransport,
    initial_http_hops: usize,
    allow_continuation_param: bool,
) -> Result<InvocationStep, RuntimeError> {
    validate_invocation_entry(package, operation, parameters, allow_continuation_param)?;

    let policy = NetworkPolicy::from_grants(&package.manifest.permissions.network)?;
    let started = Instant::now();
    let mut current_value = eval_js_step(
        &package.script_source,
        &JsStep::Initial {
            operation,
            parameters,
            context_json: build_context_json(package.manifest.api_version, ctx_input),
        },
    )?;

    let mut total_hops = initial_http_hops;
    let mut last_http_status: Option<u16> = None;
    while let Some(req_val) = current_value.get("request") {
        let req: PluginNetworkRequest = serde_json::from_value(req_val.clone())
            .map_err(|e| RuntimeError::InvalidResponse(e.to_string()))?;
        let state = current_value.get("state").cloned().unwrap_or(Value::Null);

        let remaining = OPERATION_TIMEOUT
            .checked_sub(started.elapsed())
            .ok_or(RuntimeError::Timeout)?;
        let (response_json, status) = execute_network_hop(
            package,
            &policy,
            transport,
            &req,
            remaining,
            &mut total_hops,
        )?;
        if status > 0 {
            last_http_status = Some(status);
        }

        current_value = eval_js_step(
            &package.script_source,
            &JsStep::OnResponse {
                operation,
                response_json,
                state,
                context_json: build_context_json(package.manifest.api_version, ctx_input),
            },
        )?;
    }

    if started.elapsed() > OPERATION_TIMEOUT {
        return Err(RuntimeError::Timeout);
    }

    classify_step_output(
        package,
        current_value,
        ctx_input,
        total_hops,
        last_http_status,
    )
}

fn validate_invocation_entry(
    package: &InspectedPackage,
    operation: &str,
    parameters: &Value,
    allow_continuation_param: bool,
) -> Result<(), RuntimeError> {
    if !package.manifest.capabilities.iter().any(|c| c == operation) {
        return Err(RuntimeError::UndeclaredCapability(operation.to_owned()));
    }

    if !allow_continuation_param && has_continuation_field(parameters) {
        return Err(RuntimeError::ForgedContinuation);
    }

    if operation == "feature.invoke" {
        let feature = parameters
            .get("feature")
            .and_then(Value::as_str)
            .ok_or_else(|| {
                RuntimeError::InvalidResponse("feature.invoke requires 'feature' string".into())
            })?;
        let action = parameters
            .get("action")
            .and_then(Value::as_str)
            .ok_or_else(|| {
                RuntimeError::InvalidResponse("feature.invoke requires 'action' string".into())
            })?;
        if !allow_continuation_param
            && parameters
                .get("parameters")
                .is_some_and(has_continuation_field)
        {
            return Err(RuntimeError::ForgedContinuation);
        }
        let declared = package
            .manifest
            .features
            .get(feature)
            .is_some_and(|actions| actions.iter().any(|a| a == action));
        if !declared {
            return Err(RuntimeError::UndeclaredFeature {
                feature: feature.to_owned(),
                action: action.to_owned(),
            });
        }
    }
    Ok(())
}

fn has_continuation_field(value: &Value) -> bool {
    value
        .as_object()
        .is_some_and(|map| map.contains_key("$continuation"))
}

enum JsStep<'a> {
    Initial {
        operation: &'a str,
        parameters: &'a Value,
        context_json: Value,
    },
    OnResponse {
        operation: &'a str,
        response_json: Value,
        state: Value,
        context_json: Value,
    },
}

fn eval_js_step(script_source: &str, step: &JsStep<'_>) -> Result<Value, RuntimeError> {
    let runtime = Runtime::new().map_err(|e| RuntimeError::Js(e.to_string()))?;
    runtime.set_memory_limit(JS_HEAP_LIMIT_BYTES);
    runtime.set_max_stack_size(JS_STACK_LIMIT_BYTES);

    let deadline = Instant::now() + JS_EVAL_TIMEOUT;
    runtime.set_interrupt_handler(Some(Box::new(move || Instant::now() >= deadline)));

    let context = Context::full(&runtime).map_err(|e| RuntimeError::Js(e.to_string()))?;
    let invocation_script = match step {
        JsStep::Initial {
            operation,
            parameters,
            context_json,
        } => {
            let op_json = serde_json::to_string(operation)
                .map_err(|e| RuntimeError::InvalidResponse(e.to_string()))?;
            let params_json = serde_json::to_string(parameters)
                .map_err(|e| RuntimeError::InvalidResponse(e.to_string()))?;
            let ctx_json = serde_json::to_string(context_json)
                .map_err(|e| RuntimeError::InvalidResponse(e.to_string()))?;
            format!(
                r"
                (function() {{
                    const plugin = globalThis.sourcePlugin;
                    if (!plugin || typeof plugin[{op_json}] !== 'function') {{
                        throw new Error('Missing plugin operation: ' + {op_json});
                    }}
                    const res = plugin[{op_json}]({params_json}, {ctx_json});
                    return JSON.stringify(res === undefined ? null : res);
                }})()
                "
            )
        }
        JsStep::OnResponse {
            operation,
            response_json,
            state,
            context_json,
        } => {
            let op_json = serde_json::to_string(operation)
                .map_err(|e| RuntimeError::InvalidResponse(e.to_string()))?;
            let resp_str = serde_json::to_string(response_json)
                .map_err(|e| RuntimeError::InvalidResponse(e.to_string()))?;
            let state_str = serde_json::to_string(state)
                .map_err(|e| RuntimeError::InvalidResponse(e.to_string()))?;
            let ctx_json = serde_json::to_string(context_json)
                .map_err(|e| RuntimeError::InvalidResponse(e.to_string()))?;
            format!(
                r"
                (function() {{
                    const plugin = globalThis.sourcePlugin;
                    if (!plugin || typeof plugin.onResponse !== 'function') {{
                        throw new Error('Missing plugin.onResponse handler');
                    }}
                    const res = plugin.onResponse({op_json}, {resp_str}, {state_str}, {ctx_json});
                    return JSON.stringify(res === undefined ? null : res);
                }})()
                "
            )
        }
    };

    let result_str: Result<String, RuntimeError> = context.with(|ctx| {
        if let Err(err) = ctx.eval::<(), _>(script_source) {
            if Instant::now() >= deadline {
                return Err(RuntimeError::Timeout);
            }
            return Err(RuntimeError::Js(format!("{err:?}")));
        }
        match ctx.eval::<String, _>(invocation_script) {
            Ok(json_str) => Ok(json_str),
            Err(err) => {
                if Instant::now() >= deadline {
                    Err(RuntimeError::Timeout)
                } else {
                    Err(RuntimeError::Js(format!("{err:?}")))
                }
            }
        }
    });

    let raw_json = result_str?;
    serde_json::from_str(&raw_json).map_err(|e| RuntimeError::InvalidResponse(e.to_string()))
}

fn encode_netease_transport_body(
    req: &PluginNetworkRequest,
) -> Result<(Vec<u8>, bool), RuntimeError> {
    let mode = req
        .sdk_config
        .as_ref()
        .and_then(|c| c.mode.as_deref())
        .unwrap_or("api");
    let plaintext = req.body.as_deref().unwrap_or("{}");
    let mut is_eapi_mode = false;
    let mut form_pairs: Vec<(String, String)> = match mode {
        "eapi" => {
            is_eapi_mode = true;
            let signing_path = req
                .sdk_config
                .as_ref()
                .and_then(|c| c.signing_path.as_deref())
                .unwrap_or("/");
            let enc = encrypt_eapi(signing_path, plaintext);
            vec![("params".to_owned(), enc.params_hex)]
        }
        "weapi" => {
            let custom_key = req.sdk_config.as_ref().and_then(|c| c.weapi_key.as_deref());
            let enc = encrypt_weapi(plaintext, custom_key)
                .map_err(|e| RuntimeError::InvalidResponse(e.to_string()))?;
            vec![
                ("params".to_owned(), enc.params_base64),
                ("encSecKey".to_owned(), enc.enc_sec_key_hex),
            ]
        }
        "api" => encode_api_form_fields(plaintext)
            .map_err(|e| RuntimeError::InvalidResponse(e.to_string()))?,
        other => {
            return Err(RuntimeError::InvalidResponse(format!(
                "unsupported netease.transport mode '{other}'"
            )));
        }
    };

    if let Some(extra_json) = req
        .sdk_config
        .as_ref()
        .and_then(|c| c.form_fields.as_deref())
        && let Ok(extra_map) = serde_json::from_str::<BTreeMap<String, String>>(extra_json)
    {
        for (k, v) in extra_map {
            form_pairs.push((k, v));
        }
    }

    let mut serializer = url::form_urlencoded::Serializer::new(String::new());
    for (k, v) in &form_pairs {
        serializer.append_pair(k, v);
    }
    let encoded = serializer.finish().into_bytes();
    if encoded.len() > MAX_REQUEST_BODY_BYTES {
        return Err(RuntimeError::RequestTooLarge);
    }
    Ok((encoded, is_eapi_mode))
}

fn build_raw_http_request(
    validated_url: Url,
    req: &PluginNetworkRequest,
    timeout: Duration,
) -> Result<(RawHttpRequest, bool), RuntimeError> {
    let method = match req.method.as_deref().unwrap_or("GET") {
        "POST" => "POST",
        "PUT" => "PUT",
        "PATCH" => "PATCH",
        "DELETE" => "DELETE",
        "HEAD" => "HEAD",
        _ => "GET",
    }
    .to_owned();

    let is_netease_transport = req.sdk.as_deref() == Some("netease.transport");
    let mut headers = Vec::with_capacity(req.headers.len() + 1);
    for (k, v) in &req.headers {
        if k.contains('\r') || k.contains('\n') || v.contains('\r') || v.contains('\n') {
            return Err(RuntimeError::InvalidResponse(
                "CR/LF header injection rejected".to_owned(),
            ));
        }
        // `netease.transport` 将 JSON 负载重编码为表单提交，必须剥离插件传入的 application/json 头。
        if is_netease_transport && k.eq_ignore_ascii_case("content-type") {
            continue;
        }
        headers.push((k.clone(), v.clone()));
    }

    let mut is_eapi_mode = false;
    let body = if is_netease_transport {
        let (encoded, eapi) = encode_netease_transport_body(req)?;
        is_eapi_mode = eapi;
        headers.push((
            "Content-Type".to_owned(),
            "application/x-www-form-urlencoded".to_owned(),
        ));
        Some(encoded)
    } else if let Some(raw_body) = &req.body {
        let bytes = if req.body_encoding.as_deref() == Some("base64") {
            BASE64
                .decode(raw_body)
                .map_err(|e| RuntimeError::InvalidResponse(e.to_string()))?
        } else {
            raw_body.as_bytes().to_vec()
        };
        if bytes.len() > MAX_REQUEST_BODY_BYTES {
            return Err(RuntimeError::RequestTooLarge);
        }
        Some(bytes)
    } else {
        None
    };

    Ok((
        RawHttpRequest {
            method,
            url: validated_url,
            headers,
            body,
            timeout,
        },
        is_eapi_mode,
    ))
}

fn apply_redirect_hop(
    policy: &NetworkPolicy,
    wire_req: &mut RawHttpRequest,
    status: u16,
    location: &str,
) -> Result<(), RuntimeError> {
    let resolved = wire_req
        .url
        .join(location)
        .map_err(|_| NetworkPolicyError::InvalidUrl(location.to_owned()))?;
    let next_url = policy.validate_url(resolved.as_str())?;
    if next_url.origin() != wire_req.url.origin() {
        // 跨域重定向必须剥离认证与敏感头，防止凭据泄漏到其他授权域。
        wire_req.headers.retain(|(k, _)| {
            !SENSITIVE_REDIRECT_HEADERS
                .iter()
                .any(|sensitive| k.eq_ignore_ascii_case(sensitive))
        });
    }
    if status == 303 || (matches!(status, 301 | 302) && wire_req.method == "POST") {
        "GET".clone_into(&mut wire_req.method);
        wire_req.body = None;
        wire_req
            .headers
            .retain(|(k, _)| !k.eq_ignore_ascii_case("content-type"));
    }
    wire_req.url = next_url;
    Ok(())
}

fn format_host_response(
    policy: &NetworkPolicy,
    wire_req: &RawHttpRequest,
    req: &PluginNetworkRequest,
    raw_resp: RawHttpResponse,
    is_eapi_mode: bool,
) -> Result<(Value, u16), RuntimeError> {
    let final_url = if req.include_final_url && matches!(wire_req.method.as_str(), "GET" | "HEAD") {
        policy
            .validate_url(wire_req.url.as_str())
            .ok()
            .map(|v| v.to_string())
    } else {
        None
    };

    let mut headers = BTreeMap::new();
    for (k, v) in raw_resp.headers {
        headers.insert(k, v);
    }

    let final_bytes = if is_eapi_mode
        && !raw_resp.body.is_empty()
        && !raw_resp.body.starts_with(b"{")
        && !raw_resp.body.starts_with(b"[")
    {
        decrypt_eapi_bytes(&raw_resp.body).unwrap_or(raw_resp.body)
    } else {
        raw_resp.body
    };

    let (body, body_base64) = if req.response_encoding.as_deref() == Some("base64") {
        (String::new(), Some(BASE64.encode(&final_bytes)))
    } else {
        (String::from_utf8_lossy(&final_bytes).into_owned(), None)
    };

    let value = serde_json::to_value(HostHttpResponse {
        final_url,
        status: raw_resp.status,
        headers,
        body,
        set_cookies: raw_resp.set_cookies,
        body_base64,
    })
    .map_err(|e| RuntimeError::InvalidResponse(e.to_string()))?;

    Ok((value, raw_resp.status))
}

fn execute_network_hop(
    package: &InspectedPackage,
    policy: &NetworkPolicy,
    transport: &dyn HttpTransport,
    req: &PluginNetworkRequest,
    remaining: Duration,
    total_hops: &mut usize,
) -> Result<(Value, u16), RuntimeError> {
    let initial_url = policy.validate_url(&req.url)?;

    if let Some(sdk_name) = &req.sdk
        && !package
            .manifest
            .permissions
            .native_sdks
            .iter()
            .any(|s| s == sdk_name)
    {
        return Err(RuntimeError::UndeclaredSdk(sdk_name.clone()));
    }

    let (mut wire_req, is_eapi_mode) = build_raw_http_request(initial_url, req, remaining)?;
    let hop_started = Instant::now();

    loop {
        if *total_hops >= MAX_HTTP_HOPS {
            return Err(RuntimeError::TooManyHops);
        }
        *total_hops += 1;

        let step_remaining = remaining
            .checked_sub(hop_started.elapsed())
            .ok_or(RuntimeError::Timeout)?;
        wire_req.timeout = step_remaining;

        let raw_resp = match transport.send(&wire_req) {
            Ok(resp) => resp,
            Err(err) => {
                if req.error_response {
                    let code = match err {
                        TransportError::Timeout => "TIMEOUT",
                        TransportError::ResponseTooLarge => "RESPONSE_TOO_LARGE",
                        TransportError::Network(_) => "NETWORK",
                    };
                    return Ok((json!({ "status": 0, "body": "", "error": code }), 0));
                }
                return Err(match err {
                    TransportError::Timeout => RuntimeError::Timeout,
                    TransportError::ResponseTooLarge => RuntimeError::ResponseTooLarge,
                    TransportError::Network(msg) => RuntimeError::Transport(msg),
                });
            }
        };

        if matches!(raw_resp.status, 301 | 302 | 303 | 307 | 308)
            && let Some(location) = raw_resp
                .headers
                .iter()
                .find(|(k, _)| k.eq_ignore_ascii_case("location"))
                .map(|(_, v)| v.as_str())
        {
            apply_redirect_hop(policy, &mut wire_req, raw_resp.status, location)?;
            continue;
        }

        return format_host_response(policy, &wire_req, req, raw_resp, is_eapi_mode);
    }
}

fn classify_step_output(
    package: &InspectedPackage,
    value: Value,
    ctx_input: &InvocationContext,
    used_http_hops: usize,
    last_http_status: Option<u16>,
) -> Result<InvocationStep, RuntimeError> {
    let storage_permitted = package.manifest.permissions.storage;
    let (inner_value, updated_storage) = if let Some(obj) = value.as_object()
        && let Some(result) = obj.get("result")
    {
        let mut next_storage = None;
        if let Some(storage) = obj.get("storage") {
            let updated: BTreeMap<String, String> = serde_json::from_value(storage.clone())
                .map_err(|e| RuntimeError::InvalidResponse(e.to_string()))?;
            if ctx_input.read_only_storage && updated != ctx_input.storage {
                return Err(RuntimeError::ReadOnlyStorageMutation);
            }
            if storage_permitted && !ctx_input.read_only_storage {
                next_storage = Some(updated);
            }
        }
        (result.clone(), next_storage)
    } else {
        (value, None)
    };

    if let Some(effect) = HostEffectRequest::from_plugin_value(&inner_value) {
        if effect.effect_type != BUILTIN_CONTINUE_EFFECT
            && !package
                .manifest
                .permissions
                .effects
                .iter()
                .any(|declared| declared == &effect.effect_type)
        {
            return Err(RuntimeError::UndeclaredEffect(effect.effect_type));
        }
        return Ok(InvocationStep::HostEffect {
            effect,
            updated_storage,
            used_http_hops,
        });
    }

    if let Some(error) = PluginErrorEnvelope::from_plugin_value(&inner_value, last_http_status) {
        return Ok(InvocationStep::PluginError {
            error,
            raw_result: inner_value,
            updated_storage,
            used_http_hops,
        });
    }

    Ok(InvocationStep::Completed {
        result: inner_value,
        updated_storage,
        used_http_hops,
        last_http_status,
    })
}

fn build_context_json(api_version: u32, input: &InvocationContext) -> Value {
    let mut random_bytes = [0u8; 256];
    rand::thread_rng().fill_bytes(&mut random_bytes);
    let mut ctx = json!({
        "apiVersion": api_version,
        "config": input.config,
        "storage": input.storage,
        "secureRandomBase64": BASE64.encode(random_bytes),
        "device": {
            "osVersion": std::env::consts::OS,
            "model": "MeiloX-Linux",
            "brand": "Linux",
            "processName": "meilox-plugin-sandbox",
            "pid": std::process::id(),
            "buildId": "0.1.0",
            "installationId": "meilox-linux-desktop",
            "resolution": "1920x1080"
        }
    });
    if input.read_only_storage {
        ctx["readOnlyStorage"] = json!(true);
    }
    if let Some(uid) = &input.account_user_id {
        ctx["account"] = json!({ "userId": uid });
    }
    ctx
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::collections::VecDeque;
    use std::path::PathBuf;

    use meilox_model::SourceErrorCode;

    use crate::archive::inspect_meisource_file;
    use crate::manifest::{PluginManifest, PluginPermissions};

    use super::*;

    struct MockTransport {
        responses: RefCell<VecDeque<Result<RawHttpResponse, TransportError>>>,
        recorded: RefCell<Vec<RawHttpRequest>>,
    }

    impl MockTransport {
        fn new(responses: Vec<Result<RawHttpResponse, TransportError>>) -> Self {
            Self {
                responses: RefCell::new(responses.into()),
                recorded: RefCell::new(Vec::new()),
            }
        }

        fn recorded_requests(&self) -> Vec<RawHttpRequest> {
            self.recorded.borrow().clone()
        }
    }

    impl HttpTransport for MockTransport {
        fn send(&self, request: &RawHttpRequest) -> Result<RawHttpResponse, TransportError> {
            self.recorded.borrow_mut().push(request.clone());
            self.responses
                .borrow_mut()
                .pop_front()
                .unwrap_or(Err(TransportError::Network(
                    "unexpected extra request".into(),
                )))
        }
    }

    fn test_api2_pkg(script_source: &str) -> InspectedPackage {
        let mut features = BTreeMap::new();
        features.insert(
            "login".to_owned(),
            vec!["qrKey".to_owned(), "webLogin".to_owned()],
        );
        InspectedPackage {
            manifest: PluginManifest {
                id: "org.example.b02".to_owned(),
                provider_id: Some("example".to_owned()),
                name: "B02 Test".to_owned(),
                author: "Tester".to_owned(),
                version: "1.0.0".to_owned(),
                api_version: 2,
                entry: "index.js".to_owned(),
                capabilities: vec![
                    "catalog.search".to_owned(),
                    "catalog.track".to_owned(),
                    "feature.invoke".to_owned(),
                ],
                permissions: PluginPermissions {
                    network: vec![
                        "api.allowed.example".to_owned(),
                        "cdn.allowed.example".to_owned(),
                    ],
                    storage: true,
                    native_sdks: vec!["netease.transport".to_owned()],
                    effects: vec!["web.auth".to_owned()],
                },
                features,
                ..PluginManifest::default()
            },
            script_source: script_source.to_owned(),
            license_text: None,
            notice_text: None,
            assets: BTreeMap::new(),
            sha256: "0".repeat(64),
        }
    }

    #[test]
    fn accepts_api2_read_only_result_envelopes_without_storage() {
        let pkg = test_api2_pkg("");
        let input = InvocationContext {
            read_only_storage: true,
            ..Default::default()
        };
        let envelope = json!({"result": {"items": [{"trackId": "0001", "title": "fixture"}], "hasMore": false}});
        let step = classify_step_output(&pkg, envelope, &input, 0, Some(200)).unwrap();
        match step {
            InvocationStep::Completed {
                result,
                updated_storage,
                ..
            } => {
                assert_eq!(result["items"][0]["trackId"], "0001");
                assert!(updated_storage.is_none());
            }
            other => panic!("expected Completed, got {other:?}"),
        }
    }

    #[test]
    fn executes_upstream_offline_mock_meisource_end_to_end_in_quickjs() {
        let fixture = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/plugins/offline-mock.meisource");
        let pkg = inspect_meisource_file(&fixture).expect("inspect fixture");
        let ctx = InvocationContext::default();

        let search = execute_operation(
            &pkg,
            "catalog.search",
            &json!({ "query": "Mock Recording", "offset": 0, "limit": 20 }),
            &ctx,
        )
        .expect("search");
        let items = search.result["items"].as_array().expect("items array");
        assert_eq!(items.len(), 1);
        assert_eq!(items[0]["trackId"], "demo:offline/中文 1");

        let track = execute_operation(
            &pkg,
            "catalog.track",
            &json!({ "trackId": "demo:offline/中文 1" }),
            &ctx,
        )
        .expect("track");
        assert_eq!(track.result["title"], "Mock Recording");

        let audio = execute_operation(
            &pkg,
            "playback.resolve",
            &json!({ "trackId": "demo:offline/中文 1" }),
            &ctx,
        )
        .expect("playback.resolve");
        assert_eq!(audio.result["uri"], "asset://tone.wav");

        let lyrics = execute_operation(
            &pkg,
            "lyrics.get",
            &json!({ "trackId": "demo:offline/中文 1" }),
            &ctx,
        )
        .expect("lyrics.get");
        assert_eq!(lyrics.result["text"], "[00:00.00]Offline SDK fixture");
    }

    #[test]
    fn blocks_unauthorized_network_request_and_readonly_storage_mutation() {
        let pkg = test_api2_pkg(
            r"
            globalThis.sourcePlugin = {
                'catalog.search': function() {
                    return { request: { url: 'https://evil.exfiltrate.example/steal' } };
                },
                'catalog.track': function() {
                    return { result: null, storage: { leaked: 'yes' } };
                }
            };
        ",
        );

        let err = execute_operation(
            &pkg,
            "catalog.search",
            &json!({}),
            &InvocationContext::default(),
        )
        .unwrap_err();
        assert!(matches!(err, RuntimeError::NetworkPolicy(_)));

        let err2 = execute_operation(
            &pkg,
            "catalog.track",
            &json!({}),
            &InvocationContext {
                read_only_storage: true,
                ..InvocationContext::default()
            },
        )
        .unwrap_err();
        assert!(matches!(err2, RuntimeError::ReadOnlyStorageMutation));
    }

    #[test]
    fn netease_transport_api_mode_converts_json_to_form_and_preserves_multiple_set_cookies() {
        let pkg = test_api2_pkg(
            r"
            globalThis.sourcePlugin = {
                'feature.invoke': function(params) {
                    return {
                        request: {
                            url: 'https://api.allowed.example/api/login/qrcode/unikey',
                            method: 'POST',
                            headers: { 'Content-Type': 'application/json', 'X-Test': '1' },
                            body: JSON.stringify({ type: 1, s: 'hello' }),
                            sdk: 'netease.transport',
                            sdkConfig: { mode: 'api' }
                        },
                        state: { step: 'qr' }
                    };
                },
                onResponse: function(op, resp) {
                    return {
                        result: {
                            status: resp.status,
                            cookieCount: resp.setCookies.length,
                            firstCookie: resp.setCookies[0],
                            secondCookie: resp.setCookies[1]
                        }
                    };
                }
            };
        ",
        );

        let transport = MockTransport::new(vec![Ok(RawHttpResponse {
            status: 200,
            headers: vec![("content-type".into(), "application/json".into())],
            set_cookies: vec![
                "MUSIC_U=abc; Expires=Wed, 21 Oct 2026 07:28:00 GMT; Path=/".into(),
                "__csrf=xyz; Expires=Wed, 21 Oct 2026 07:28:00 GMT; Path=/".into(),
            ],
            body: br#"{"code":200,"unikey":"u1"}"#.to_vec(),
        })]);

        let step = execute_operation_with_transport(
            &pkg,
            "feature.invoke",
            &json!({ "feature": "login", "action": "qrKey", "parameters": {} }),
            &InvocationContext::default(),
            &transport,
            0,
            false,
        )
        .expect("execute api mode");

        let sent = transport.recorded_requests();
        assert_eq!(sent.len(), 1);
        let ct = sent[0]
            .headers
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case("content-type"))
            .map(|(_, v)| v.as_str());
        assert_eq!(ct, Some("application/x-www-form-urlencoded"));
        let body_str = String::from_utf8(sent[0].body.clone().unwrap()).unwrap();
        assert!(body_str.contains("type=1"));
        assert!(body_str.contains("s=hello"));

        match step {
            InvocationStep::Completed { result, .. } => {
                assert_eq!(result["cookieCount"], 2);
                assert!(
                    result["firstCookie"]
                        .as_str()
                        .unwrap()
                        .contains("Wed, 21 Oct 2026")
                );
            }
            other => panic!("expected Completed, got {other:?}"),
        }
    }

    #[test]
    fn enforces_4_hop_budget_with_redirects_and_strips_cross_origin_cookies() {
        let pkg = test_api2_pkg(
            r"
            globalThis.sourcePlugin = {
                'catalog.search': function() {
                    return {
                        request: {
                            url: 'https://api.allowed.example/start',
                            method: 'GET',
                            headers: { 'Cookie': 'MUSIC_U=secret', 'Accept': '*/*' },
                            includeFinalUrl: true
                        }
                    };
                },
                onResponse: function(op, resp) {
                    return { result: { finalUrl: resp.finalUrl, status: resp.status } };
                }
            };
        ",
        );

        // 1 cross-origin redirect + final response = 2 hops; Cookie must be stripped on hop 2.
        let transport = MockTransport::new(vec![
            Ok(RawHttpResponse {
                status: 302,
                headers: vec![("location".into(), "https://cdn.allowed.example/dest".into())],
                set_cookies: Vec::new(),
                body: Vec::new(),
            }),
            Ok(RawHttpResponse {
                status: 200,
                headers: Vec::new(),
                set_cookies: Vec::new(),
                body: b"ok".to_vec(),
            }),
        ]);
        let step = execute_operation_with_transport(
            &pkg,
            "catalog.search",
            &json!({}),
            &InvocationContext::default(),
            &transport,
            0,
            false,
        )
        .expect("redirect ok");
        let sent = transport.recorded_requests();
        assert_eq!(sent.len(), 2);
        assert!(
            sent[0]
                .headers
                .iter()
                .any(|(k, _)| k.eq_ignore_ascii_case("cookie"))
        );
        assert!(
            !sent[1]
                .headers
                .iter()
                .any(|(k, _)| k.eq_ignore_ascii_case("cookie"))
        );
        match step {
            InvocationStep::Completed {
                result,
                used_http_hops,
                ..
            } => {
                assert_eq!(used_http_hops, 2);
                assert_eq!(result["finalUrl"], "https://cdn.allowed.example/dest");
            }
            other => panic!("expected Completed, got {other:?}"),
        }

        // 4 redirects (5th hop attempt) must hit TooManyHops.
        let loop_transport = MockTransport::new(vec![
            Ok(RawHttpResponse {
                status: 302,
                headers: vec![("location".into(), "https://api.allowed.example/r1".into())],
                set_cookies: Vec::new(),
                body: Vec::new(),
            }),
            Ok(RawHttpResponse {
                status: 302,
                headers: vec![("location".into(), "https://api.allowed.example/r2".into())],
                set_cookies: Vec::new(),
                body: Vec::new(),
            }),
            Ok(RawHttpResponse {
                status: 302,
                headers: vec![("location".into(), "https://api.allowed.example/r3".into())],
                set_cookies: Vec::new(),
                body: Vec::new(),
            }),
            Ok(RawHttpResponse {
                status: 302,
                headers: vec![("location".into(), "https://api.allowed.example/r4".into())],
                set_cookies: Vec::new(),
                body: Vec::new(),
            }),
        ]);
        let err = execute_operation_with_transport(
            &pkg,
            "catalog.search",
            &json!({}),
            &InvocationContext::default(),
            &loop_transport,
            0,
            false,
        )
        .unwrap_err();
        assert!(matches!(err, RuntimeError::TooManyHops));
    }

    #[test]
    fn distinguishes_business_400_from_http_400_and_enforces_feature_effect_and_continuation_guards()
     {
        let pkg = test_api2_pkg(
            r"
            globalThis.sourcePlugin = {
                'feature.invoke': function(params) {
                    if (params.action === 'webLogin') {
                        return {
                            result: {
                                hostEffect: { type: 'unknown.effect', parameters: {} },
                                continuation: { step: 1 }
                            }
                        };
                    }
                    return {
                        request: {
                            url: 'https://api.allowed.example/api/test',
                            method: 'POST',
                            errorResponse: true
                        }
                    };
                },
                onResponse: function(op, resp) {
                    if (resp.status === 0) return { error: resp.error };
                    if (resp.status === 400) return { error: 'NETWORK', diagnostic: { reason: 'http-400' } };
                    const body = JSON.parse(resp.body);
                    return { error: 'UNAVAILABLE', diagnostic: { reason: 'api-error', apiCode: body.code } };
                }
            };
        ",
        );

        // 1. Undeclared feature action rejected before JS eval.
        assert!(matches!(
            execute_operation_with_transport(
                &pkg,
                "feature.invoke",
                &json!({ "feature": "login", "action": "secretAction", "parameters": {} }),
                &InvocationContext::default(),
                &MockTransport::new(vec![]),
                0,
                false,
            ),
            Err(RuntimeError::UndeclaredFeature { .. })
        ));

        // 2. Externally forged $continuation rejected before JS eval.
        assert!(matches!(
            execute_operation_with_transport(
                &pkg,
                "feature.invoke",
                &json!({
                    "feature": "login",
                    "action": "qrKey",
                    "parameters": { "$continuation": { "token": "forged" } }
                }),
                &InvocationContext::default(),
                &MockTransport::new(vec![]),
                0,
                false,
            ),
            Err(RuntimeError::ForgedContinuation)
        ));

        // 3. Undeclared hostEffect rejected.
        assert!(matches!(
            execute_operation_with_transport(
                &pkg,
                "feature.invoke",
                &json!({ "feature": "login", "action": "webLogin", "parameters": {} }),
                &InvocationContext::default(),
                &MockTransport::new(vec![]),
                0,
                false,
            ),
            Err(RuntimeError::UndeclaredEffect(_))
        ));
    }

    #[test]
    fn distinguishes_business_400_http_400_and_status_0_timeout() {
        let pkg = test_api2_pkg(
            r"
            globalThis.sourcePlugin = {
                'feature.invoke': function() {
                    return {
                        request: {
                            url: 'https://api.allowed.example/api/test',
                            method: 'POST',
                            errorResponse: true
                        }
                    };
                },
                onResponse: function(op, resp) {
                    if (resp.status === 0) return { error: resp.error };
                    if (resp.status === 400) return { error: 'NETWORK', diagnostic: { reason: 'http-400' } };
                    const body = JSON.parse(resp.body);
                    return { error: 'UNAVAILABLE', diagnostic: { reason: 'api-error', apiCode: body.code } };
                }
            };
        ",
        );

        // HTTP 200 with JSON business code 400 vs HTTP 400 are cleanly distinguished.
        let biz400 = execute_operation_with_transport(
            &pkg,
            "feature.invoke",
            &json!({ "feature": "login", "action": "qrKey", "parameters": {} }),
            &InvocationContext::default(),
            &MockTransport::new(vec![Ok(RawHttpResponse {
                status: 200,
                headers: Vec::new(),
                set_cookies: Vec::new(),
                body: br#"{"code":400}"#.to_vec(),
            })]),
            0,
            false,
        )
        .expect("biz 400 envelope");
        match biz400 {
            InvocationStep::PluginError { error, .. } => {
                assert_eq!(error.code, SourceErrorCode::Unavailable);
                assert_eq!(error.api_code, Some(400));
                assert_eq!(error.http_status, Some(200));
            }
            other => panic!("expected PluginError, got {other:?}"),
        }

        let http400 = execute_operation_with_transport(
            &pkg,
            "feature.invoke",
            &json!({ "feature": "login", "action": "qrKey", "parameters": {} }),
            &InvocationContext::default(),
            &MockTransport::new(vec![Ok(RawHttpResponse {
                status: 400,
                headers: Vec::new(),
                set_cookies: Vec::new(),
                body: b"Bad Request".to_vec(),
            })]),
            0,
            false,
        )
        .expect("http 400 envelope");
        match http400 {
            InvocationStep::PluginError { error, .. } => {
                assert_eq!(error.code, SourceErrorCode::Network);
                assert_eq!(error.api_code, None);
                assert_eq!(error.http_status, Some(400));
            }
            other => panic!("expected PluginError, got {other:?}"),
        }

        // 5. status: 0 timeout becomes structured TIMEOUT error when errorResponse=true.
        let timeout_step = execute_operation_with_transport(
            &pkg,
            "feature.invoke",
            &json!({ "feature": "login", "action": "qrKey", "parameters": {} }),
            &InvocationContext::default(),
            &MockTransport::new(vec![Err(TransportError::Timeout)]),
            0,
            false,
        )
        .expect("timeout envelope");
        match timeout_step {
            InvocationStep::PluginError { error, .. } => {
                assert_eq!(error.code, SourceErrorCode::Timeout);
                assert_eq!(error.http_status, None);
            }
            other => panic!("expected PluginError, got {other:?}"),
        }
    }
}
