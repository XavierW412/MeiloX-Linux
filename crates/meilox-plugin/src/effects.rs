//! Host effect declarations, structured plugin error envelopes, and single-use
//! continuation tickets bound to package, revision, session, action, window, and deadline.

use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use meilox_model::SourceErrorCode;
use rand::RngCore;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use thiserror::Error;

/// Maximum number of host effect continuation steps permitted per operation (mirrors Android `SourceFeatureExecutor`).
pub const MAX_EFFECT_STEPS: usize = 8;

/// Built-in continuation effect type that does not require a privileged manifest declaration.
pub const BUILTIN_CONTINUE_EFFECT: &str = "source.continue";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PluginErrorEnvelope {
    pub code: SourceErrorCode,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub api_code: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub http_status: Option<u16>,
}

impl PluginErrorEnvelope {
    /// Parses a plugin error object `{ error: "CODE", diagnostic?: { reason, apiCode } }` if present.
    pub fn from_plugin_value(value: &Value, last_http_status: Option<u16>) -> Option<Self> {
        let obj = value.as_object()?;
        let code_str = obj.get("error").and_then(Value::as_str)?;
        let code = parse_source_error_code(code_str);
        let diagnostic = obj.get("diagnostic").and_then(Value::as_object);
        let reason = diagnostic
            .and_then(|d| d.get("reason"))
            .and_then(Value::as_str)
            .map(str::to_owned);
        let api_code = diagnostic
            .and_then(|d| d.get("apiCode"))
            .and_then(Value::as_i64);
        Some(Self {
            code,
            reason,
            api_code,
            http_status: last_http_status,
        })
    }
}

pub fn parse_source_error_code(code: &str) -> SourceErrorCode {
    match code {
        "AUTH_REQUIRED" => SourceErrorCode::AuthRequired,
        "AUTH_EXPIRED" => SourceErrorCode::AuthExpired,
        "UNAVAILABLE" => SourceErrorCode::Unavailable,
        "NOT_FOUND" => SourceErrorCode::NotFound,
        "NETWORK" => SourceErrorCode::Network,
        "TIMEOUT" => SourceErrorCode::Timeout,
        "INVALID_RESPONSE" => SourceErrorCode::InvalidResponse,
        "UNSUPPORTED" => SourceErrorCode::Unsupported,
        "MISSING_PROVIDER" => SourceErrorCode::MissingProvider,
        "AMBIGUOUS_MATCH" => SourceErrorCode::AmbiguousMatch,
        "CANCELLED" => SourceErrorCode::Cancelled,
        "PERMISSION_DENIED" => SourceErrorCode::PermissionDenied,
        "VERIFICATION_REQUIRED" => SourceErrorCode::VerificationRequired,
        _ => SourceErrorCode::Plugin,
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HostEffectRequest {
    pub effect_type: String,
    pub parameters: Value,
    pub continuation: Value,
}

impl HostEffectRequest {
    /// Parses `{ hostEffect: { type, parameters }, continuation }` from a plugin envelope.
    pub fn from_plugin_value(value: &Value) -> Option<Self> {
        let obj = value.as_object()?;
        let effect = obj.get("hostEffect")?.as_object()?;
        let effect_type = effect.get("type")?.as_str()?.to_owned();
        let parameters = effect
            .get("parameters")
            .cloned()
            .unwrap_or_else(|| json!({}));
        let continuation = obj.get("continuation").cloned().unwrap_or(Value::Null);
        Some(Self {
            effect_type,
            parameters,
            continuation,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum HostEffectOutcome {
    Ok(Value),
    Err(SourceErrorCode),
}

impl HostEffectOutcome {
    pub fn to_plugin_json(&self) -> Value {
        match self {
            Self::Ok(result) => json!({ "ok": true, "result": result }),
            Self::Err(code) => json!({ "ok": false, "code": code }),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ContinuationBinding {
    pub package_id: String,
    pub source_revision: u64,
    pub session_epoch: u64,
    pub operation: String,
    pub feature_action: Option<(String, String)>,
    pub window_label: String,
}

#[derive(Debug, Clone)]
pub struct PendingContinuation {
    pub token: String,
    pub binding: ContinuationBinding,
    pub effect_type: String,
    pub continuation_state: Value,
    pub original_parameters: Value,
    pub used_http_hops: usize,
    pub effect_step: usize,
    pub expires_at: Instant,
}

#[derive(Debug, Error, PartialEq, Eq)]
pub enum ContinuationError {
    #[error("unknown or replayed continuation token")]
    InvalidOrReplayed,
    #[error("continuation token expired")]
    Expired,
    #[error("continuation binding mismatch ({0})")]
    BindingMismatch(&'static str),
    #[error("effect continuation exceeded maximum {MAX_EFFECT_STEPS} steps")]
    TooManySteps,
}

/// Manages short-lived, single-use continuation tickets for host effects.
#[derive(Debug, Default)]
pub struct ContinuationStore {
    tickets: BTreeMap<String, PendingContinuation>,
}

#[derive(Debug, Clone)]
pub struct IssueContinuationParams {
    pub binding: ContinuationBinding,
    pub effect_type: String,
    pub continuation_state: Value,
    pub original_parameters: Value,
    pub used_http_hops: usize,
    pub effect_step: usize,
    pub ttl: Duration,
}

impl ContinuationStore {
    pub fn issue(&mut self, params: IssueContinuationParams) -> Result<String, ContinuationError> {
        self.prune_expired();
        if params.effect_step >= MAX_EFFECT_STEPS {
            return Err(ContinuationError::TooManySteps);
        }
        let mut raw = [0u8; 24];
        rand::thread_rng().fill_bytes(&mut raw);
        let token = URL_SAFE_NO_PAD.encode(raw);
        let pending = PendingContinuation {
            token: token.clone(),
            binding: params.binding,
            effect_type: params.effect_type,
            continuation_state: params.continuation_state,
            original_parameters: params.original_parameters,
            used_http_hops: params.used_http_hops,
            effect_step: params.effect_step + 1,
            expires_at: Instant::now() + params.ttl,
        };
        self.tickets.insert(token.clone(), pending);
        Ok(token)
    }

    /// Atomically consumes a continuation ticket after verifying binding and expiration.
    pub fn consume(
        &mut self,
        token: &str,
        expected: &ContinuationBinding,
    ) -> Result<PendingContinuation, ContinuationError> {
        let Some(ticket) = self.tickets.remove(token) else {
            return Err(ContinuationError::InvalidOrReplayed);
        };
        if Instant::now() >= ticket.expires_at {
            return Err(ContinuationError::Expired);
        }
        if ticket.binding.package_id != expected.package_id {
            return Err(ContinuationError::BindingMismatch("package_id"));
        }
        if ticket.binding.source_revision != expected.source_revision {
            return Err(ContinuationError::BindingMismatch("source_revision"));
        }
        if ticket.binding.session_epoch != expected.session_epoch {
            return Err(ContinuationError::BindingMismatch("session_epoch"));
        }
        if ticket.binding.operation != expected.operation {
            return Err(ContinuationError::BindingMismatch("operation"));
        }
        if ticket.binding.feature_action != expected.feature_action {
            return Err(ContinuationError::BindingMismatch("feature_action"));
        }
        if ticket.binding.window_label != expected.window_label {
            return Err(ContinuationError::BindingMismatch("window_label"));
        }
        Ok(ticket)
    }

    /// Invalidates all pending continuations belonging to a retired session epoch or package.
    pub fn invalidate_for_package(&mut self, package_id: &str) {
        self.tickets
            .retain(|_, ticket| ticket.binding.package_id != package_id);
    }

    pub fn invalidate_for_session_before(&mut self, min_session_epoch: u64) {
        self.tickets
            .retain(|_, ticket| ticket.binding.session_epoch >= min_session_epoch);
    }

    fn prune_expired(&mut self) {
        let now = Instant::now();
        self.tickets.retain(|_, ticket| ticket.expires_at > now);
    }
}

/// Builds the host-owned `parameters` object with `$continuation` attached for resuming an effect.
pub fn build_continuation_parameters(
    original_parameters: &Value,
    continuation_state: &Value,
    outcome: &HostEffectOutcome,
    token: &str,
) -> Value {
    let mut map = original_parameters.as_object().cloned().unwrap_or_default();
    map.insert(
        "$continuation".to_owned(),
        json!({
            "state": continuation_state,
            "effect": outcome.to_plugin_json(),
            "token": token,
        }),
    );
    Value::Object(map)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_binding(window: &str) -> ContinuationBinding {
        ContinuationBinding {
            package_id: "org.meilox.source.netease".into(),
            source_revision: 1,
            session_epoch: 2,
            operation: "feature.invoke".into(),
            feature_action: Some(("login".into(), "webLogin".into())),
            window_label: window.into(),
        }
    }

    #[test]
    fn continuation_store_enforces_single_use_window_binding_and_step_limit() {
        let mut store = ContinuationStore::default();
        let binding = sample_binding("auth-1");
        let token = store
            .issue(IssueContinuationParams {
                binding: binding.clone(),
                effect_type: "web.auth".into(),
                continuation_state: json!({"nonce":"abc"}),
                original_parameters: json!({}),
                used_http_hops: 1,
                effect_step: 0,
                ttl: Duration::from_secs(30),
            })
            .expect("issue ticket");

        // Wrong window is rejected and burns the ticket.
        assert_eq!(
            store.consume(&token, &sample_binding("main")).unwrap_err(),
            ContinuationError::BindingMismatch("window_label")
        );
        // Replay fails immediately.
        assert_eq!(
            store.consume(&token, &binding).unwrap_err(),
            ContinuationError::InvalidOrReplayed
        );

        // Step ceiling enforced at MAX_EFFECT_STEPS.
        assert_eq!(
            store
                .issue(IssueContinuationParams {
                    binding,
                    effect_type: "source.continue".into(),
                    continuation_state: json!({}),
                    original_parameters: json!({}),
                    used_http_hops: 4,
                    effect_step: MAX_EFFECT_STEPS,
                    ttl: Duration::from_secs(30),
                })
                .unwrap_err(),
            ContinuationError::TooManySteps
        );
    }
}
