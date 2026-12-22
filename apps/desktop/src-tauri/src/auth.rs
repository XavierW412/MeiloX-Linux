//! Tauri IPC commands and background polling thread for NetEase QR login (`A11`).
//!
//! All network and QuickJS plugin calls run strictly outside the `AppFacade` mutex.
//! Raw QR challenge keys and URLs remain in Rust memory and are never emitted to logs or disk.

use std::sync::{Arc, Condvar, Mutex};
use std::thread;
use std::time::Duration;

use meilox_core::{
    AppFacade, CandidateSessionInput, PollStepOutcome, PreparedPluginInvocation,
    execute_prepared_invocation, plugin_error_to_core_error, verify_candidate_account_lockfree,
};
use meilox_model::{QrLoginSnapshot, QrLoginStage};
use meilox_plugin::InvocationStep;
use serde_json::{Value, json};
use tauri::{AppHandle, Emitter, State};

use crate::{DesktopState, with_facade};

/// Wakes sleeping QR poll workers immediately on cancel or new attempt.
#[derive(Default)]
pub(crate) struct QrWakeSignal {
    generation: Mutex<u64>,
    cv: Condvar,
}

impl QrWakeSignal {
    pub(crate) fn notify_all(&self) {
        let mut guard = self
            .generation
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        *guard = guard.saturating_add(1);
        self.cv.notify_all();
    }

    pub(crate) fn snapshot_gen(&self) -> u64 {
        *self
            .generation
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// Sleeps up to `duration`, returning early if `notify_all()` was called since `observed_gen`.
    pub(crate) fn wait_or_timeout(&self, observed_gen: u64, duration: Duration) {
        let guard = self
            .generation
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if *guard != observed_gen {
            return;
        }
        let _ = self.cv.wait_timeout(guard, duration);
    }
}

#[tauri::command]
pub async fn get_qr_login_state(
    package_id: String,
    state: State<'_, DesktopState>,
) -> Result<QrLoginSnapshot, String> {
    with_facade(
        &state,
        move |guard| Ok(guard.qr_login_snapshot(&package_id)),
    )
    .await
}

#[tauri::command]
pub async fn cancel_qr_login(
    app: AppHandle,
    state: State<'_, DesktopState>,
) -> Result<Option<QrLoginSnapshot>, String> {
    let snapshot = with_facade(&state, move |guard| {
        Ok(guard.cancel_qr_login("已取消扫码登录"))
    })
    .await?;
    state.qr_wake.notify_all();
    if let Some(snap) = &snapshot {
        let _ = app.emit("login-changed", snap);
    }
    Ok(snapshot)
}

#[tauri::command]
pub async fn start_qr_login(
    package_id: String,
    app: AppHandle,
    state: State<'_, DesktopState>,
) -> Result<QrLoginSnapshot, String> {
    let (initial_snapshot, prepared_key) = with_facade(&state, move |guard| {
        guard.begin_qr_login(&package_id).map_err(|e| e.to_string())
    })
    .await?;

    // 立即唤醒并结束之前的旧轮询线程，保证同一时刻只有当前 attempt_id 在轮询。
    state.qr_wake.notify_all();
    let _ = app.emit("login-changed", &initial_snapshot);

    let facade = Arc::clone(&state.facade);
    let wake = Arc::clone(&state.qr_wake);
    let attempt_id = initial_snapshot.attempt_id;
    let app_clone = app.clone();

    let _ = thread::Builder::new()
        .name(format!("meilox-qr-{attempt_id}"))
        .spawn(move || {
            run_qr_login_lifecycle(&app_clone, &facade, &wake, attempt_id, &prepared_key);
        });

    Ok(initial_snapshot)
}

fn run_qr_login_lifecycle(
    app: &AppHandle,
    facade: &Arc<Mutex<AppFacade>>,
    wake: &Arc<QrWakeSignal>,
    attempt_id: u64,
    prepared_key: &PreparedPluginInvocation,
) {
    let key_step = execute_prepared_invocation(
        prepared_key,
        &json!({ "feature": "login", "action": "qrKey", "parameters": {} }),
    );
    if !register_key_result(app, facade, attempt_id, key_step) {
        return;
    }

    let mut next_delay = Duration::from_secs(2);
    loop {
        let wake_gen = wake.snapshot_gen();
        wake.wait_or_timeout(wake_gen, next_delay);

        let (key, prepared_status) = match prepare_poll_step(facade, attempt_id) {
            PollPrep::Ready(pair) => *pair,
            PollPrep::EmitAndStop(snap) => {
                let _ = app.emit("login-changed", &snap);
                return;
            }
            PollPrep::StopSilent => return,
        };

        let poll_res = execute_prepared_invocation(
            &prepared_status,
            &json!({ "feature": "login", "action": "qrStatus", "parameters": { "key": key } }),
        );

        match apply_poll_step(facade, attempt_id, poll_res) {
            PollStepOutcome::ContinuePolling { snapshot, delay } => {
                let _ = app.emit("login-changed", &snapshot);
                next_delay = delay;
            }
            PollStepOutcome::Stop { snapshot } => {
                let _ = app.emit("login-changed", &snapshot);
                return;
            }
            PollStepOutcome::ReadyToVerify {
                snapshot,
                candidate,
            } => {
                let _ = app.emit("login-changed", &snapshot);
                verify_and_commit_qr(app, facade, attempt_id, &candidate);
                return;
            }
            PollStepOutcome::Ignored => return,
        }
    }
}

fn register_key_result(
    app: &AppHandle,
    facade: &Arc<Mutex<AppFacade>>,
    attempt_id: u64,
    step_res: Result<InvocationStep, meilox_core::CoreError>,
) -> bool {
    let Ok(mut guard) = facade.lock() else {
        return false;
    };
    let next_snap = match step_res {
        Ok(InvocationStep::Completed { result, .. }) => match extract_qr_key_and_url(&result) {
            Some((key, url)) => guard.register_qr_challenge(attempt_id, &key, &url),
            None => guard.fail_qr_attempt(
                attempt_id,
                "音源返回的二维码数据结构不完整，请刷新重试".to_owned(),
            ),
        },
        Ok(InvocationStep::PluginError { error, .. }) => {
            guard.fail_qr_attempt(attempt_id, plugin_error_to_core_error(&error).to_string())
        }
        Ok(InvocationStep::HostEffect { .. }) => {
            guard.fail_qr_attempt(attempt_id, "二维码获取触发了未支持的宿主效果".to_owned())
        }
        Err(err) => guard.fail_qr_attempt(attempt_id, format!("获取二维码失败：{err}")),
    };
    if let Some(snap) = next_snap {
        let is_waiting = snap.stage == QrLoginStage::WaitingScan;
        let _ = app.emit("login-changed", &snap);
        is_waiting
    } else {
        false
    }
}

fn extract_qr_key_and_url(result: &Value) -> Option<(String, String)> {
    let obj = result.as_object()?;
    let key = obj.get("key")?.as_str()?.trim().to_owned();
    let url = obj.get("url")?.as_str()?.trim().to_owned();
    if key.is_empty() || url.is_empty() {
        return None;
    }
    Some((key, url))
}

enum PollPrep {
    Ready(Box<(String, PreparedPluginInvocation)>),
    EmitAndStop(QrLoginSnapshot),
    StopSilent,
}

fn prepare_poll_step(facade: &Arc<Mutex<AppFacade>>, attempt_id: u64) -> PollPrep {
    let Ok(mut guard) = facade.lock() else {
        return PollPrep::StopSilent;
    };
    match guard.prepare_qr_poll(attempt_id) {
        Ok(Some(pair)) => PollPrep::Ready(Box::new(pair)),
        Ok(None) => PollPrep::StopSilent,
        Err(snap) => PollPrep::EmitAndStop(*snap),
    }
}

fn apply_poll_step(
    facade: &Arc<Mutex<AppFacade>>,
    attempt_id: u64,
    step_res: Result<InvocationStep, meilox_core::CoreError>,
) -> PollStepOutcome {
    let Ok(mut guard) = facade.lock() else {
        return PollStepOutcome::Ignored;
    };
    match step_res {
        Ok(InvocationStep::Completed {
            result,
            updated_storage,
            ..
        }) => {
            let code = result.get("code").and_then(Value::as_i64).unwrap_or(-1);
            let authenticated = result
                .get("authenticated")
                .and_then(Value::as_bool)
                .unwrap_or(false);
            guard.apply_qr_poll_result(attempt_id, code, authenticated, updated_storage)
        }
        Ok(InvocationStep::PluginError { error, .. }) => {
            if matches!(
                error.code,
                meilox_model::SourceErrorCode::Network | meilox_model::SourceErrorCode::Timeout
            ) {
                guard.record_qr_poll_error(attempt_id, "网络请求超时")
            } else {
                let msg = plugin_error_to_core_error(&error).to_string();
                guard
                    .fail_qr_attempt(attempt_id, msg)
                    .map_or(PollStepOutcome::Ignored, |snapshot| PollStepOutcome::Stop {
                        snapshot,
                    })
            }
        }
        Ok(InvocationStep::HostEffect { .. }) => guard
            .fail_qr_attempt(attempt_id, "扫码轮询触发了未支持的宿主效果".to_owned())
            .map_or(PollStepOutcome::Ignored, |snapshot| PollStepOutcome::Stop {
                snapshot,
            }),
        Err(err) => guard.record_qr_poll_error(attempt_id, &err.to_string()),
    }
}

fn verify_and_commit_qr(
    app: &AppHandle,
    facade: &Arc<Mutex<AppFacade>>,
    attempt_id: u64,
    candidate: &CandidateSessionInput,
) {
    let prepared_verify = {
        let Ok(mut guard) = facade.lock() else {
            return;
        };
        match guard.prepare_candidate_verification(candidate) {
            Ok(p) => p,
            Err(err) => {
                if let Some(snap) = guard.fail_qr_attempt(attempt_id, err.to_string()) {
                    let _ = app.emit("login-changed", &snap);
                }
                return;
            }
        }
    };

    let outcome_res = verify_candidate_account_lockfree(&prepared_verify);

    let Ok(mut guard) = facade.lock() else {
        return;
    };
    let outcome = match outcome_res {
        Ok(o) => o,
        Err(err) => {
            if let Some(snap) = guard.fail_qr_attempt(attempt_id, format!("账号验证失败：{err}"))
            {
                let _ = app.emit("login-changed", &snap);
            }
            return;
        }
    };

    if let Ok(Some((qr_snap, maybe_session))) =
        guard.complete_qr_verification(attempt_id, candidate, outcome)
    {
        if let Some(session) = maybe_session {
            let _ = app.emit("session-changed", &session);
        }
        let _ = app.emit("login-changed", &qr_snap);
    }
}

/// Runs startup session recheck (and legacy cookie candidate verification) lock-free on launch.
pub(crate) fn spawn_startup_session_recheck(app: AppHandle, facade: Arc<Mutex<AppFacade>>) {
    let _ = thread::Builder::new()
        .name("meilox-startup-recheck".to_owned())
        .spawn(move || {
            let packages: Vec<String> = {
                let Ok(guard) = facade.lock() else {
                    return;
                };
                guard
                    .list_installed_sources()
                    .unwrap_or_default()
                    .into_iter()
                    .filter(|s| s.enabled)
                    .map(|s| s.package_id)
                    .collect()
            };
            for package_id in packages {
                recheck_single_package_sync(&app, &facade, &package_id);
            }
        });
}

#[tauri::command]
pub async fn recheck_source_session(
    package_id: String,
    app: AppHandle,
    state: State<'_, DesktopState>,
) -> Result<meilox_model::SourceSessionState, String> {
    let facade = Arc::clone(&state.facade);
    let pkg = package_id.clone();
    let app_clone = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        recheck_single_package_sync(&app_clone, &facade, &pkg);
    })
    .await
    .map_err(|e| e.to_string())?;

    with_facade(&state, move |guard| {
        guard
            .account_session(&package_id)
            .map_err(|e| e.to_string())
    })
    .await
}

fn recheck_single_package_sync(app: &AppHandle, facade: &Arc<Mutex<AppFacade>>, package_id: &str) {
    // 1. 若已有已验证或离线待复核会话，则锁外复核 account.get。
    let existing_prep = {
        let Ok(guard) = facade.lock() else {
            return;
        };
        guard.prepare_session_recheck(package_id).ok().flatten()
    };

    if let Some((expected_epoch, prepared)) = existing_prep {
        if let Ok(outcome) = verify_candidate_account_lockfree(&prepared) {
            let update = {
                let Ok(mut guard) = facade.lock() else {
                    return;
                };
                guard
                    .apply_startup_recheck(package_id, expected_epoch, outcome)
                    .ok()
                    .map(|session| (session, guard.playback_state().clone()))
            };
            if let Some((session, playback)) = update {
                let _ = app.emit("session-changed", &session);
                let _ = app.emit("playback-state-changed", &playback);
            }
        }
        return;
    }

    // 2. 若当前未登录但检测到历史遗留 Cookie 候选，按 A10 规则先做服务端实证再迁移。
    let legacy = {
        let Ok(guard) = facade.lock() else {
            return;
        };
        guard
            .detect_legacy_cookie_candidate(package_id)
            .ok()
            .flatten()
            .and_then(|cand| {
                guard
                    .prepare_candidate_verification(&cand)
                    .ok()
                    .map(|prep| (cand, prep))
            })
    };

    if let Some((candidate, prepared)) = legacy
        && let Ok(outcome) = verify_candidate_account_lockfree(&prepared)
    {
        let Ok(mut guard) = facade.lock() else {
            return;
        };
        match outcome {
            meilox_core::StartupRecheckOutcome::Verified(account) => {
                if let Ok(session) = guard.commit_verified_session(&candidate, account) {
                    let _ = app.emit("session-changed", &session);
                }
            }
            meilox_core::StartupRecheckOutcome::SessionInvalid(_) => {
                if let Ok(session) = guard.logout_source(package_id) {
                    let _ = app.emit("session-changed", &session);
                }
            }
            meilox_core::StartupRecheckOutcome::NetworkError(_) => {}
        }
    }
}
