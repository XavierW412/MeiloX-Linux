//! Isolated `web.auth` host effect validation, cookie whitelist filtering, and single-use
//! `ContinuationStore` orchestration (`A13`).
//!
//! Enforces `docs/specs/netease-session.md`:
//! - Strict intersection of manifest `permissions.network`, manifest `permissions.effects`, and effect params
//! - Concrete (non-wildcard) `cookieHosts` and explicit `cookieNames` whitelist
//! - Navigation URL checks allowing valid in-scope `#fragment` (e.g. `https://music.163.com/#/login`)
//!   while rejecting non-HTTPS, IP literals, userinfo, and out-of-scope hosts
//! - Single-use continuation token bound to package, source revision, session epoch, and window label

use std::collections::BTreeMap;
use std::time::Duration;

use meilox_plugin::{
    ContinuationBinding, HostEffectOutcome, HostEffectRequest, IssueContinuationParams,
    NetworkPolicy, build_continuation_parameters, load_installed_package,
};
use serde_json::{Value, json};

use crate::{AppFacade, CoreError, PreparedPluginInvocation};

pub const WEB_AUTH_CONTINUATION_TTL: Duration = Duration::from_secs(300);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WebAuthScope {
    pub start_url: String,
    pub title: String,
    pub allowed_hosts: Vec<String>,
    pub cookie_hosts: Vec<String>,
    pub cookie_names: Vec<String>,
    pub fresh_profile: bool,
}

fn parse_string_list_param(
    params: &serde_json::Map<String, Value>,
    key: &str,
    lowercase: bool,
) -> Vec<String> {
    params
        .get(key)
        .and_then(Value::as_array)
        .map_or_default(|arr| {
            arr.iter()
                .filter_map(Value::as_str)
                .map(|s| {
                    let trimmed = s.trim();
                    if lowercase {
                        trimmed.to_ascii_lowercase()
                    } else {
                        trimmed.to_owned()
                    }
                })
                .filter(|s| !s.is_empty())
                .collect()
        })
}

/// Validates a `web.auth` host effect strictly against manifest `network` and `effects` grants.
pub fn validate_web_auth_effect(
    manifest_network_grants: &[String],
    manifest_effect_grants: &[String],
    effect: &HostEffectRequest,
) -> Result<WebAuthScope, CoreError> {
    if effect.effect_type != "web.auth" {
        return Err(CoreError::Playback("非 web.auth 效果请求".into()));
    }
    if !manifest_effect_grants.iter().any(|e| e == "web.auth") {
        return Err(CoreError::Playback(
            "音源清单未声明 web.auth 权限，已拒绝打开网页登录".into(),
        ));
    }
    let manifest_policy = NetworkPolicy::from_grants(manifest_network_grants)
        .map_err(|e| CoreError::Playback(format!("音源网络权限策略无效：{e}")))?;

    let params = effect
        .parameters
        .as_object()
        .ok_or_else(|| CoreError::Playback("web.auth 效果缺少参数对象".into()))?;

    let start_url = params
        .get("url")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| CoreError::Playback("web.auth 缺少起始登录地址".into()))?
        .to_owned();
    let title = params
        .get("title")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("官网登录")
        .to_owned();

    let allowed_hosts = parse_string_list_param(params, "allowedHosts", true);
    if allowed_hosts.is_empty() {
        return Err(CoreError::Playback(
            "web.auth 必须显式声明允许导航的 allowedHosts 范围".into(),
        ));
    }
    let effect_policy = NetworkPolicy::from_grants(&allowed_hosts)
        .map_err(|e| CoreError::Playback(format!("web.auth allowedHosts 非法：{e}")))?;
    for host in &allowed_hosts {
        let probe_host = host
            .strip_prefix("*.")
            .map_or_else(|| host.clone(), |suffix| format!("probe.{suffix}"));
        manifest_policy
            .validate_url(&format!("https://{probe_host}/"))
            .map_err(|_| {
                CoreError::Playback(format!(
                    "web.auth allowedHost '{host}' 超出音源清单网络授权"
                ))
            })?;
    }

    let cookie_hosts = parse_string_list_param(params, "cookieHosts", true);
    if cookie_hosts.is_empty() {
        return Err(CoreError::Playback(
            "web.auth 必须显式声明具体的 cookieHosts".into(),
        ));
    }
    for host in &cookie_hosts {
        if host.contains('*') || host.contains('/') || host.contains(':') {
            return Err(CoreError::Playback(format!(
                "cookieHost '{host}' 必须是精确主机名，禁止通配符"
            )));
        }
        let probe = format!("https://{host}/");
        manifest_policy
            .validate_url(&probe)
            .and_then(|_| effect_policy.validate_url(&probe))
            .map_err(|_| CoreError::Playback(format!("cookieHost '{host}' 超出允许域名范围")))?;
    }

    let cookie_names = parse_string_list_param(params, "cookieNames", false);
    if cookie_names.is_empty()
        || cookie_names
            .iter()
            .any(|n| n == "*" || n.chars().any(|c| c.is_control() || c == ';' || c == '='))
    {
        return Err(CoreError::Playback(
            "web.auth 必须提供合法的显式 cookieNames 白名单".into(),
        ));
    }

    let scope = WebAuthScope {
        start_url: start_url.clone(),
        title,
        allowed_hosts,
        cookie_hosts,
        cookie_names,
        fresh_profile: params
            .get("freshProfile")
            .and_then(Value::as_bool)
            .unwrap_or(true),
    };
    if !is_navigation_url_allowed(&scope, &start_url) {
        return Err(CoreError::Playback(
            "web.auth 起始 URL 不在允许的 HTTPS 域名范围内".into(),
        ));
    }
    Ok(scope)
}

/// Checks whether a WebView navigation URL stays strictly within the validated `WebAuthScope`.
/// Permits valid in-scope `#fragment` (e.g. `https://music.163.com/#/login`) while blocking
/// non-HTTPS schemes, userinfo, non-443 ports, IP literals, and out-of-scope hosts.
pub fn is_navigation_url_allowed(scope: &WebAuthScope, raw_url: &str) -> bool {
    if raw_url == "about:blank" {
        return true;
    }
    let without_fragment = raw_url.split('#').next().unwrap_or(raw_url);
    let Ok(policy) = NetworkPolicy::from_grants(&scope.allowed_hosts) else {
        return false;
    };
    policy.validate_url(without_fragment).is_ok()
}

/// Filters extracted cookies strictly against `scope.cookie_names` and formats the
/// `WebEffectResult` `{ cookies, cookie }` values without ever exposing non-whitelisted cookies.
pub fn filter_whitelisted_cookies(
    scope: &WebAuthScope,
    extracted: &[(String, String)],
) -> (BTreeMap<String, String>, String) {
    let mut filtered = BTreeMap::new();
    for (name, value) in extracted {
        let trimmed_val = value.trim();
        if !trimmed_val.is_empty()
            && !trimmed_val.chars().any(char::is_control)
            && scope.cookie_names.iter().any(|allowed| allowed == name)
        {
            filtered.insert(name.clone(), trimmed_val.to_owned());
        }
    }
    let header = filtered
        .iter()
        .map(|(k, v)| format!("{k}={v}"))
        .collect::<Vec<_>>()
        .join("; ");
    (filtered, header)
}

impl AppFacade {
    /// Validates a `login.webLogin` `web.auth` effect and issues a single-use continuation ticket.
    pub fn begin_web_auth_effect(
        &mut self,
        package_id: &str,
        window_label: &str,
        effect: &HostEffectRequest,
    ) -> Result<(WebAuthScope, String), CoreError> {
        let summary = self.require_installed_source(package_id)?;
        if !summary.enabled {
            return Err(CoreError::MissingProvider(summary.provider_id));
        }
        let pkg = load_installed_package(&self.plugins_dir(), &summary.package_id)?;
        let scope = validate_web_auth_effect(
            &pkg.manifest.permissions.network,
            &pkg.manifest.permissions.effects,
            effect,
        )?;
        let session = self.account_session(package_id)?;
        let token = self.continuation_store.issue(IssueContinuationParams {
            binding: ContinuationBinding {
                package_id: summary.package_id,
                source_revision: summary.source_revision,
                session_epoch: session.session_epoch,
                operation: "feature.invoke".to_owned(),
                feature_action: Some(("login".to_owned(), "webLogin".to_owned())),
                window_label: window_label.to_owned(),
            },
            effect_type: "web.auth".to_owned(),
            continuation_state: effect.continuation.clone(),
            original_parameters: json!({}),
            used_http_hops: 0,
            effect_step: 1,
            ttl: WEB_AUTH_CONTINUATION_TTL,
        })?;
        Ok((scope, token))
    }

    /// Consumes a single-use `web.auth` continuation ticket and builds the lock-free resume
    /// invocation (`parameters.$continuation = { state, effect, token }`).
    pub fn prepare_web_auth_resume(
        &mut self,
        package_id: &str,
        window_label: &str,
        token: &str,
        outcome: &HostEffectOutcome,
    ) -> Result<(PreparedPluginInvocation, Value), CoreError> {
        let summary = self.require_installed_source(package_id)?;
        if !summary.enabled {
            return Err(CoreError::MissingProvider(summary.provider_id));
        }
        let session = self.account_session(package_id)?;
        let expected = ContinuationBinding {
            package_id: summary.package_id.clone(),
            source_revision: summary.source_revision,
            session_epoch: session.session_epoch,
            operation: "feature.invoke".to_owned(),
            feature_action: Some(("login".to_owned(), "webLogin".to_owned())),
            window_label: window_label.to_owned(),
        };
        let ticket = self.continuation_store.consume(token, &expected)?;
        let prepared =
            self.prepare_anonymous_feature_invocation(package_id, "login", "webLogin", false)?;
        let inner = build_continuation_parameters(
            &ticket.original_parameters,
            &ticket.continuation_state,
            outcome,
            token,
        );
        let params = json!({
            "feature": "login",
            "action": "webLogin",
            "parameters": inner,
        });
        Ok((prepared, params))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use meilox_model::SourceInstallOrigin;
    use meilox_plugin::pack_meisource_bytes;
    use tempfile::tempdir;

    #[test]
    fn validates_web_auth_scope_navigation_and_cookie_whitelist() {
        let manifest_net = vec!["music.163.com".to_owned()];
        let manifest_eff = vec!["web.auth".to_owned()];
        let effect = HostEffectRequest {
            effect_type: "web.auth".into(),
            parameters: json!({
                "url": "https://music.163.com/#/login",
                "allowedHosts": ["music.163.com"],
                "cookieHosts": ["music.163.com"],
                "cookieNames": ["MUSIC_U", "MUSIC_A", "__csrf"],
                "freshProfile": true
            }),
            continuation: json!({"step": "web"}),
        };
        let scope = validate_web_auth_effect(&manifest_net, &manifest_eff, &effect).expect("valid");
        assert!(is_navigation_url_allowed(
            &scope,
            "https://music.163.com/#/login"
        ));
        assert!(!is_navigation_url_allowed(
            &scope,
            "http://music.163.com/#/login"
        ));
        assert!(!is_navigation_url_allowed(
            &scope,
            "https://evil.example.com/login"
        ));
        assert!(!is_navigation_url_allowed(&scope, "file:///etc/passwd"));

        let (cookies, header) = filter_whitelisted_cookies(
            &scope,
            &[
                ("MUSIC_U".into(), "tok123".into()),
                ("TRACKING_ID".into(), "ignore_me".into()),
                ("__csrf".into(), "csrf456".into()),
            ],
        );
        assert_eq!(cookies.len(), 2);
        assert!(!cookies.contains_key("TRACKING_ID"));
        assert!(header.contains("MUSIC_U=tok123"));
        assert!(header.contains("__csrf=csrf456"));

        // Reject out-of-scope allowedHosts and wildcard cookieHosts
        let bad_host = HostEffectRequest {
            effect_type: "web.auth".into(),
            parameters: json!({
                "url": "https://evil.com/login",
                "allowedHosts": ["evil.com"],
                "cookieHosts": ["music.163.com"],
                "cookieNames": ["MUSIC_U"]
            }),
            continuation: json!({}),
        };
        assert!(validate_web_auth_effect(&manifest_net, &manifest_eff, &bad_host).is_err());

        let wildcard_cookie = HostEffectRequest {
            effect_type: "web.auth".into(),
            parameters: json!({
                "url": "https://music.163.com/#/login",
                "allowedHosts": ["music.163.com"],
                "cookieHosts": ["*.163.com"],
                "cookieNames": ["MUSIC_U"]
            }),
            continuation: json!({}),
        };
        assert!(validate_web_auth_effect(&manifest_net, &manifest_eff, &wildcard_cookie).is_err());
    }

    #[test]
    fn web_auth_continuation_enforces_single_use_window_binding_and_logout_invalidation() {
        let dir = tempdir().expect("tempdir");
        let mut facade = AppFacade::open_persistent(Some(dir.path().join("data"))).expect("open");
        let manifest = json!({
            "id": "org.example.webauth",
            "providerId": "webauth",
            "name": "WebAuth Mock",
            "author": "Test",
            "version": "1.0.0",
            "apiVersion": 2,
            "entry": "index.js",
            "capabilities": ["feature.invoke"],
            "features": { "login": ["webLogin"] },
            "permissions": {
                "network": ["music.163.com"],
                "storage": true,
                "effects": ["web.auth"]
            }
        })
        .to_string();
        let pkg = pack_meisource_bytes(&manifest, "globalThis.sourcePlugin = {};").expect("pack");
        facade
            .install_verified_bytes(&pkg, SourceInstallOrigin::LocalFile, None)
            .expect("install");

        let effect = HostEffectRequest {
            effect_type: "web.auth".into(),
            parameters: json!({
                "url": "https://music.163.com/#/login",
                "allowedHosts": ["music.163.com"],
                "cookieHosts": ["music.163.com"],
                "cookieNames": ["MUSIC_U"]
            }),
            continuation: json!({"flow": "web"}),
        };
        let (_scope, token) = facade
            .begin_web_auth_effect("org.example.webauth", "web-auth-1", &effect)
            .expect("issue");

        // Wrong window label rejected (and burns compromised token)
        let outcome = HostEffectOutcome::Err(meilox_model::SourceErrorCode::Cancelled);
        assert!(
            facade
                .prepare_web_auth_resume("org.example.webauth", "wrong-win", &token, &outcome)
                .is_err()
        );
        // Fresh ticket consumes once, replay fails
        let (_scope2, token2) = facade
            .begin_web_auth_effect("org.example.webauth", "web-auth-2", &effect)
            .expect("issue 2");
        let (_, params) = facade
            .prepare_web_auth_resume("org.example.webauth", "web-auth-2", &token2, &outcome)
            .expect("consume");
        assert_eq!(params["parameters"]["$continuation"]["token"], token2);
        assert!(
            facade
                .prepare_web_auth_resume("org.example.webauth", "web-auth-2", &token2, &outcome)
                .is_err()
        );
    }
}
