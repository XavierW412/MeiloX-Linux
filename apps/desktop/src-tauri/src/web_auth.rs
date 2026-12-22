//! Isolated incognito WebView `web.auth` login host (`A13`).
//!
//! Security boundaries enforced on Linux WebKitGTK:
//! - Window label `"web-auth-*"` is excluded from `capabilities/*.json` (zero main-window IPC)
//! - `.incognito(true)` ephemeral WebKitGTK context (never shares cookies with main window or browser)
//! - `.on_navigation(...)` enforces validated `WebAuthScope` HTTPS allowlist
//! - `.on_new_window(...)` denies all popups
//! - Trusted Rust host extracts only whitelisted `cookieNames` from `cookieHosts` via `cookies_for_url`
//! - Resumes plugin via single-use `ContinuationStore` ticket and commits only after server `account.get`

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use meilox_core::{
    AppFacade, CandidateSessionInput, StartupRecheckOutcome, WebAuthScope,
    execute_prepared_continuation, execute_prepared_invocation, filter_whitelisted_cookies,
    has_valid_music_u_cookie, is_navigation_url_allowed, plugin_error_to_core_error,
    verify_candidate_account_lockfree,
};
use meilox_model::{QrLoginSnapshot, QrLoginStage, SourceErrorCode};
use meilox_plugin::{HostEffectOutcome, InvocationStep};
use serde_json::json;
use tauri::webview::NewWindowResponse;
use tauri::{AppHandle, Emitter, Manager, State, WebviewUrl, WebviewWindowBuilder};
use url::Url;

use crate::{DesktopState, with_facade};

static WEB_AUTH_SEQ: AtomicU64 = AtomicU64::new(1);
const WEB_AUTH_WINDOW_PREFIX: &str = "web-auth-";
const WEB_AUTH_TIMEOUT: Duration = Duration::from_secs(240);

fn close_existing_web_auth_windows(app: &AppHandle) {
    for (label, win) in app.webview_windows() {
        if label.starts_with(WEB_AUTH_WINDOW_PREFIX) {
            let _ = win.close();
        }
    }
}

#[tauri::command]
pub async fn cancel_web_login(app: AppHandle) -> Result<(), String> {
    close_existing_web_auth_windows(&app);
    Ok(())
}

#[tauri::command]
pub async fn start_web_login(
    package_id: String,
    app: AppHandle,
    state: State<'_, DesktopState>,
) -> Result<String, String> {
    close_existing_web_auth_windows(&app);
    // 启动官网登录前先取消活动扫码轮询，避免双路径竞争提交。
    let _ = with_facade(&state, move |guard| {
        let _ = guard.cancel_qr_login("已切换至官网登录");
        Ok(())
    })
    .await;
    state.qr_wake.notify_all();

    let prep_pkg = package_id.clone();
    let prepared = with_facade(&state, move |guard| {
        guard
            .prepare_anonymous_feature_invocation(&prep_pkg, "login", "webLogin", false)
            .map_err(|e| e.to_string())
    })
    .await?;

    let step = tauri::async_runtime::spawn_blocking(move || {
        execute_prepared_invocation(
            &prepared,
            &json!({ "feature": "login", "action": "webLogin", "parameters": {} }),
        )
        .map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())??;

    let effect = match step {
        InvocationStep::HostEffect { effect, .. } if effect.effect_type == "web.auth" => effect,
        InvocationStep::PluginError { error, .. } => {
            return Err(plugin_error_to_core_error(&error).to_string());
        }
        _ => return Err("当前音源未返回标准 web.auth 官网登录效果".to_owned()),
    };

    let seq = WEB_AUTH_SEQ.fetch_add(1, Ordering::Relaxed);
    let window_label = format!("{WEB_AUTH_WINDOW_PREFIX}{seq}");
    let label_for_core = window_label.clone();
    let pkg_for_core = package_id.clone();
    let (scope, token) = with_facade(&state, move |guard| {
        guard
            .begin_web_auth_effect(&pkg_for_core, &label_for_core, &effect)
            .map_err(|e| e.to_string())
    })
    .await?;

    let parsed_start = Url::parse(&scope.start_url).map_err(|_| "无效的官网登录 URL".to_owned())?;
    let nav_scope = scope.clone();

    WebviewWindowBuilder::new(&app, &window_label, WebviewUrl::External(parsed_start))
        .title(&scope.title)
        .inner_size(980.0, 680.0)
        .resizable(true)
        .incognito(true)
        .on_navigation(move |url| is_navigation_url_allowed(&nav_scope, url.as_str()))
        .on_new_window(|_url, _features| NewWindowResponse::Deny)
        .build()
        .map_err(|e| format!("无法打开隔离官网登录窗口：{e}"))?;

    let facade = Arc::clone(&state.facade);
    let app_clone = app.clone();
    let watch_label = window_label.clone();
    let _ = thread::Builder::new()
        .name(format!("meilox-webauth-{seq}"))
        .spawn(move || {
            watch_web_auth_window(
                &app_clone,
                &facade,
                &package_id,
                &watch_label,
                &scope,
                &token,
            );
        });

    Ok(window_label)
}

fn read_scoped_cookies(
    app: &AppHandle,
    label: &str,
    scope: &WebAuthScope,
) -> Option<(BTreeMap<String, String>, String)> {
    let win = app.get_webview_window(label)?;
    let mut raw = Vec::new();
    for host in &scope.cookie_hosts {
        let Ok(url) = Url::parse(&format!("https://{host}/")) else {
            continue;
        };
        if let Ok(cookies) = win.cookies_for_url(url) {
            for c in cookies {
                raw.push((c.name().to_owned(), c.value().to_owned()));
            }
        }
    }
    Some(filter_whitelisted_cookies(scope, &raw))
}

fn watch_web_auth_window(
    app: &AppHandle,
    facade: &Arc<Mutex<AppFacade>>,
    package_id: &str,
    window_label: &str,
    scope: &WebAuthScope,
    token: &str,
) {
    let deadline = Instant::now() + WEB_AUTH_TIMEOUT;
    let mut last_cookies: (BTreeMap<String, String>, String) = (BTreeMap::new(), String::new());

    let outcome = loop {
        if Instant::now() >= deadline {
            if let Some(win) = app.get_webview_window(window_label) {
                let _ = win.close();
            }
            break HostEffectOutcome::Err(SourceErrorCode::Timeout);
        }

        let Some((cookies, header)) = read_scoped_cookies(app, window_label, scope) else {
            // 窗口已被用户关闭：若有已采集的有效身份 Cookie 则回传，否则视为取消。
            if last_cookies.0.contains_key("MUSIC_U") && !last_cookies.1.is_empty() {
                break HostEffectOutcome::Ok(json!({
                    "closed": true,
                    "cookies": last_cookies.0,
                    "cookie": last_cookies.1,
                }));
            }
            break HostEffectOutcome::Err(SourceErrorCode::Cancelled);
        };

        if !cookies.is_empty() {
            last_cookies = (cookies.clone(), header.clone());
        }
        if cookies.contains_key("MUSIC_U") && !header.is_empty() {
            if let Some(win) = app.get_webview_window(window_label) {
                let _ = win.close();
            }
            break HostEffectOutcome::Ok(json!({
                "closed": true,
                "cookies": cookies,
                "cookie": header,
            }));
        }

        thread::sleep(Duration::from_millis(900));
    };

    finalize_web_auth_continuation(app, facade, package_id, window_label, token, &outcome);
}

fn finalize_web_auth_continuation(
    app: &AppHandle,
    facade: &Arc<Mutex<AppFacade>>,
    package_id: &str,
    window_label: &str,
    token: &str,
    outcome: &HostEffectOutcome,
) {
    let resume_prep = {
        let Ok(mut guard) = facade.lock() else {
            return;
        };
        guard.prepare_web_auth_resume(package_id, window_label, token, outcome)
    };
    let Ok((prepared, params)) = resume_prep else {
        return;
    };

    if matches!(outcome, HostEffectOutcome::Err(SourceErrorCode::Cancelled)) {
        let _ = execute_prepared_continuation(&prepared, &params);
        emit_web_auth_notice(app, package_id, QrLoginStage::Cancelled, "已取消官网登录");
        return;
    }

    let step = match execute_prepared_continuation(&prepared, &params) {
        Ok(s) => s,
        Err(err) => {
            emit_web_auth_notice(
                app,
                package_id,
                QrLoginStage::Error,
                &format!("官网登录续调失败：{err}"),
            );
            return;
        }
    };

    let candidate_storage = match step {
        InvocationStep::Completed {
            updated_storage: Some(storage),
            ..
        } if has_valid_music_u_cookie(&storage) => storage,
        InvocationStep::PluginError { error, .. } => {
            emit_web_auth_notice(
                app,
                package_id,
                QrLoginStage::Error,
                &plugin_error_to_core_error(&error).to_string(),
            );
            return;
        }
        _ => {
            emit_web_auth_notice(
                app,
                package_id,
                QrLoginStage::Error,
                "官网登录未返回有效身份凭据，请重试或改用扫码登录",
            );
            return;
        }
    };

    let candidate = CandidateSessionInput {
        package_id: prepared.package_id.clone(),
        provider_id: prepared.provider_id.clone(),
        source_revision: prepared.source_revision,
        expected_epoch: prepared.session_epoch,
        session_type: candidate_storage.get("sessionType").cloned(),
        candidate_storage,
        clear_legacy_config: true,
    };
    verify_and_commit_web_auth(app, facade, package_id, &candidate);
}

fn verify_and_commit_web_auth(
    app: &AppHandle,
    facade: &Arc<Mutex<AppFacade>>,
    package_id: &str,
    candidate: &CandidateSessionInput,
) {
    let verify_prep = {
        let Ok(guard) = facade.lock() else {
            return;
        };
        guard.prepare_candidate_verification(candidate)
    };
    let Ok(verify_inv) = verify_prep else {
        return;
    };

    match verify_candidate_account_lockfree(&verify_inv) {
        Ok(StartupRecheckOutcome::Verified(account)) => {
            let committed = {
                let Ok(mut guard) = facade.lock() else {
                    return;
                };
                guard.commit_verified_session(candidate, account.clone())
            };
            if let Ok(session) = committed {
                let _ = app.emit("session-changed", &session);
                let snap = QrLoginSnapshot {
                    attempt_id: u64::MAX,
                    package_id: package_id.to_owned(),
                    stage: QrLoginStage::Authenticated,
                    qr_matrix: None,
                    expires_at_ms: None,
                    message: format!("官网登录成功：{}", account.display_name),
                    retryable: false,
                    account: Some(account),
                };
                let _ = app.emit("login-changed", &snap);
            }
        }
        Ok(
            StartupRecheckOutcome::SessionInvalid(msg) | StartupRecheckOutcome::NetworkError(msg),
        ) => {
            emit_web_auth_notice(app, package_id, QrLoginStage::Error, &msg);
        }
        Err(err) => {
            emit_web_auth_notice(
                app,
                package_id,
                QrLoginStage::Error,
                &format!("账号验证失败：{err}"),
            );
        }
    }
}

fn emit_web_auth_notice(app: &AppHandle, package_id: &str, stage: QrLoginStage, message: &str) {
    let snap = QrLoginSnapshot {
        attempt_id: 0,
        package_id: package_id.to_owned(),
        stage,
        qr_matrix: None,
        expires_at_ms: None,
        message: message.to_owned(),
        retryable: true,
        account: None,
    };
    let _ = app.emit("login-changed", &snap);
}
