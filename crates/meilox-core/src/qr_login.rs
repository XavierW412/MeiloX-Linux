//! Rust-owned NetEase QR login challenge state machine.
//!
//! Enforces:
//! - Strict URL validation (`https://music.163.com/login?codekey=<key>`, no extra params/fragments/userinfo)
//! - In-memory key custody (never written to disk, logs, clipboard, or exposed to UI)
//! - Monotonic `attempt_id` isolation so expired, cancelled, or closed attempts never commit sessions
//! - `801 -> 802 -> 803` and direct `801 -> 803` transitions with mandatory identity cookie check

use std::collections::BTreeMap;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use meilox_model::{AccountSummary, QrLoginSnapshot, QrLoginStage, SourceSessionState};
use meilox_plugin::{InvocationContext, load_installed_package};

use crate::qr_encode::encode_qr_matrix;
use crate::session::{CandidateSessionInput, StartupRecheckOutcome, strip_legacy_session_keys};
use crate::{AppFacade, CoreError, PreparedPluginInvocation};

pub const QR_ATTEMPT_MAX_LIFETIME: Duration = Duration::from_secs(120);
pub const QR_MAX_CONSECUTIVE_NET_ERRORS: u32 = 5;

#[derive(Debug, Clone)]
pub struct ActiveQrAttempt {
    pub attempt_id: u64,
    pub package_id: String,
    pub provider_id: String,
    pub source_revision: u64,
    pub base_session_epoch: u64,
    pub key: Option<String>,
    pub started_at: Instant,
    pub deadline: Instant,
    pub expires_at_ms: u64,
    pub consecutive_net_errors: u32,
    pub snapshot: QrLoginSnapshot,
}

#[derive(Debug, Default)]
pub struct QrLoginManager {
    next_attempt_id: u64,
    active: Option<ActiveQrAttempt>,
}

/// Validates NetEase QR login URL strictly per `docs/specs/netease-session.md`.
pub fn validate_netease_qr_url(key: &str, raw_url: &str) -> Result<String, String> {
    if key.is_empty()
        || key.len() > 256
        || !key
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
    {
        return Err("二维码挑战密钥格式异常".to_owned());
    }
    let expected = format!("https://music.163.com/login?codekey={key}");
    if raw_url != expected {
        return Err(
            "二维码地址不符合官方 https://music.163.com/login?codekey=<key> 规则".to_owned(),
        );
    }
    Ok(expected)
}

/// Checks whether a candidate storage map contains a non-empty `MUSIC_U` identity cookie.
pub fn has_valid_music_u_cookie(storage: &BTreeMap<String, String>) -> bool {
    let Some(raw) = storage.get("cookie") else {
        return false;
    };
    for part in raw.split(';') {
        let trimmed = part.trim();
        if let Some(val) = trimmed.strip_prefix("MUSIC_U=")
            && !val.trim().is_empty()
        {
            return true;
        }
    }
    false
}

/// Computes poll backoff delay (2s -> 4s -> 8s) for consecutive network errors.
pub fn poll_backoff_duration(consecutive_errors: u32) -> Duration {
    match consecutive_errors {
        0 | 1 => Duration::from_secs(2),
        2 => Duration::from_secs(4),
        _ => Duration::from_secs(8),
    }
}

#[derive(Debug, Clone)]
pub enum PollStepOutcome {
    ContinuePolling {
        snapshot: QrLoginSnapshot,
        delay: Duration,
    },
    ReadyToVerify {
        snapshot: QrLoginSnapshot,
        candidate: CandidateSessionInput,
    },
    Stop {
        snapshot: QrLoginSnapshot,
    },
    Ignored,
}

impl QrLoginManager {
    pub fn snapshot(&self, package_id: &str) -> QrLoginSnapshot {
        self.active
            .as_ref()
            .filter(|a| a.package_id == package_id)
            .map_or_else(|| QrLoginSnapshot::idle(package_id), |a| a.snapshot.clone())
    }

    pub fn begin_attempt(
        &mut self,
        package_id: &str,
        provider_id: &str,
        source_revision: u64,
        base_session_epoch: u64,
    ) -> QrLoginSnapshot {
        self.next_attempt_id = self.next_attempt_id.saturating_add(1);
        let attempt_id = self.next_attempt_id;
        let now = Instant::now();
        let deadline = now + QR_ATTEMPT_MAX_LIFETIME;
        let now_ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| u64::try_from(d.as_millis()).unwrap_or(u64::MAX));
        let expires_at_ms = now_ms.saturating_add(120_000);

        let snapshot = QrLoginSnapshot {
            attempt_id,
            package_id: package_id.to_owned(),
            stage: QrLoginStage::FetchingKey,
            qr_matrix: None,
            expires_at_ms: Some(expires_at_ms),
            message: "正在获取登录二维码…".to_owned(),
            retryable: false,
            account: None,
        };
        self.active = Some(ActiveQrAttempt {
            attempt_id,
            package_id: package_id.to_owned(),
            provider_id: provider_id.to_owned(),
            source_revision,
            base_session_epoch,
            key: None,
            started_at: now,
            deadline,
            expires_at_ms,
            consecutive_net_errors: 0,
            snapshot: snapshot.clone(),
        });
        snapshot
    }

    pub fn register_challenge(
        &mut self,
        attempt_id: u64,
        key: &str,
        url: &str,
    ) -> Option<QrLoginSnapshot> {
        let active = self
            .active
            .as_mut()
            .filter(|a| a.attempt_id == attempt_id)?;
        if active.snapshot.stage != QrLoginStage::FetchingKey {
            return None;
        }
        if let Err(reason) = validate_netease_qr_url(key, url) {
            active.key = None;
            active.snapshot.stage = QrLoginStage::Error;
            active.snapshot.qr_matrix = None;
            active.snapshot.message = reason;
            active.snapshot.retryable = true;
            return Some(active.snapshot.clone());
        }
        if let Ok(matrix) = encode_qr_matrix(url) {
            active.key = Some(key.to_owned());
            active.snapshot.stage = QrLoginStage::WaitingScan;
            active.snapshot.qr_matrix = Some(matrix);
            "请使用网易云音乐 App 扫码登录".clone_into(&mut active.snapshot.message);
            active.snapshot.retryable = false;
            Some(active.snapshot.clone())
        } else {
            active.key = None;
            active.snapshot.stage = QrLoginStage::Error;
            active.snapshot.qr_matrix = None;
            "无法生成登录二维码，请刷新重试".clone_into(&mut active.snapshot.message);
            active.snapshot.retryable = true;
            Some(active.snapshot.clone())
        }
    }

    /// Returns the active key for polling only if `attempt_id` is still active and within deadline.
    pub fn poll_key_if_active(
        &mut self,
        attempt_id: u64,
    ) -> Result<Option<(String, String)>, Box<QrLoginSnapshot>> {
        let Some(active) = self.active.as_mut() else {
            return Ok(None);
        };
        if active.attempt_id != attempt_id {
            return Ok(None);
        }
        if !matches!(
            active.snapshot.stage,
            QrLoginStage::WaitingScan | QrLoginStage::WaitingConfirm
        ) {
            return Ok(None);
        }
        if Instant::now() >= active.deadline {
            active.key = None;
            active.snapshot.stage = QrLoginStage::Expired;
            active.snapshot.qr_matrix = None;
            "二维码已过期，请刷新重试".clone_into(&mut active.snapshot.message);
            active.snapshot.retryable = true;
            return Err(Box::new(active.snapshot.clone()));
        }
        Ok(active
            .key
            .as_ref()
            .map(|k| (active.package_id.clone(), k.clone())))
    }

    pub fn apply_poll_code(
        &mut self,
        attempt_id: u64,
        code: i64,
        authenticated: bool,
        candidate_storage: Option<BTreeMap<String, String>>,
    ) -> PollStepOutcome {
        let Some(active) = self.active.as_mut() else {
            return PollStepOutcome::Ignored;
        };
        if active.attempt_id != attempt_id
            || !matches!(
                active.snapshot.stage,
                QrLoginStage::WaitingScan | QrLoginStage::WaitingConfirm
            )
        {
            return PollStepOutcome::Ignored;
        }
        active.consecutive_net_errors = 0;

        match code {
            801 => {
                active.snapshot.stage = QrLoginStage::WaitingScan;
                "请使用网易云音乐 App 扫码登录".clone_into(&mut active.snapshot.message);
                PollStepOutcome::ContinuePolling {
                    snapshot: active.snapshot.clone(),
                    delay: poll_backoff_duration(0),
                }
            }
            802 => {
                active.snapshot.stage = QrLoginStage::WaitingConfirm;
                "已扫码，请在手机上确认".clone_into(&mut active.snapshot.message);
                PollStepOutcome::ContinuePolling {
                    snapshot: active.snapshot.clone(),
                    delay: poll_backoff_duration(0),
                }
            }
            800 => {
                active.key = None;
                active.snapshot.stage = QrLoginStage::Expired;
                active.snapshot.qr_matrix = None;
                "二维码已过期，请刷新".clone_into(&mut active.snapshot.message);
                active.snapshot.retryable = true;
                PollStepOutcome::Stop {
                    snapshot: active.snapshot.clone(),
                }
            }
            803 => {
                let valid_storage =
                    candidate_storage.filter(|s| authenticated && has_valid_music_u_cookie(s));
                active.key = None;
                let Some(storage) = valid_storage else {
                    active.snapshot.stage = QrLoginStage::Error;
                    active.snapshot.qr_matrix = None;
                    "无法确认登录身份，请刷新二维码重试".clone_into(&mut active.snapshot.message);
                    active.snapshot.retryable = true;
                    return PollStepOutcome::Stop {
                        snapshot: active.snapshot.clone(),
                    };
                };
                active.snapshot.stage = QrLoginStage::Verifying;
                active.snapshot.qr_matrix = None;
                "正在验证账号…".clone_into(&mut active.snapshot.message);
                active.snapshot.retryable = false;
                let candidate = CandidateSessionInput {
                    package_id: active.package_id.clone(),
                    provider_id: active.provider_id.clone(),
                    source_revision: active.source_revision,
                    expected_epoch: active.base_session_epoch,
                    session_type: storage.get("sessionType").cloned(),
                    candidate_storage: storage,
                    clear_legacy_config: true,
                };
                PollStepOutcome::ReadyToVerify {
                    snapshot: active.snapshot.clone(),
                    candidate,
                }
            }
            _ => {
                active.key = None;
                active.snapshot.stage = QrLoginStage::Error;
                active.snapshot.qr_matrix = None;
                "无法确认登录状态，请重新获取二维码".clone_into(&mut active.snapshot.message);
                active.snapshot.retryable = true;
                PollStepOutcome::Stop {
                    snapshot: active.snapshot.clone(),
                }
            }
        }
    }

    pub fn record_poll_network_error(&mut self, attempt_id: u64, reason: &str) -> PollStepOutcome {
        let Some(active) = self.active.as_mut() else {
            return PollStepOutcome::Ignored;
        };
        if active.attempt_id != attempt_id
            || !matches!(
                active.snapshot.stage,
                QrLoginStage::WaitingScan | QrLoginStage::WaitingConfirm
            )
        {
            return PollStepOutcome::Ignored;
        }
        active.consecutive_net_errors += 1;
        if active.consecutive_net_errors >= QR_MAX_CONSECUTIVE_NET_ERRORS
            || Instant::now() >= active.deadline
        {
            active.key = None;
            active.snapshot.stage = QrLoginStage::Error;
            active.snapshot.qr_matrix = None;
            active.snapshot.message = format!("网络连接不稳定（{reason}），请点击刷新重试");
            active.snapshot.retryable = true;
            return PollStepOutcome::Stop {
                snapshot: active.snapshot.clone(),
            };
        }
        let delay = poll_backoff_duration(active.consecutive_net_errors);
        PollStepOutcome::ContinuePolling {
            snapshot: active.snapshot.clone(),
            delay,
        }
    }

    pub fn fail_attempt(&mut self, attempt_id: u64, message: String) -> Option<QrLoginSnapshot> {
        let active = self
            .active
            .as_mut()
            .filter(|a| a.attempt_id == attempt_id)?;
        active.key = None;
        active.snapshot.stage = QrLoginStage::Error;
        active.snapshot.qr_matrix = None;
        active.snapshot.message = message;
        active.snapshot.retryable = true;
        Some(active.snapshot.clone())
    }

    pub fn mark_authenticated(
        &mut self,
        attempt_id: u64,
        account: AccountSummary,
    ) -> Option<QrLoginSnapshot> {
        let active = self
            .active
            .as_mut()
            .filter(|a| a.attempt_id == attempt_id)?;
        if active.snapshot.stage != QrLoginStage::Verifying {
            return None;
        }
        active.key = None;
        active.snapshot.stage = QrLoginStage::Authenticated;
        active.snapshot.qr_matrix = None;
        active.snapshot.message = format!("已登录：{}", account.display_name);
        active.snapshot.account = Some(account);
        active.snapshot.retryable = false;
        Some(active.snapshot.clone())
    }

    pub fn is_attempt_verifying(&self, attempt_id: u64) -> bool {
        self.active.as_ref().is_some_and(|a| {
            a.attempt_id == attempt_id && a.snapshot.stage == QrLoginStage::Verifying
        })
    }

    pub fn cancel_active(&mut self, reason: &str) -> Option<QrLoginSnapshot> {
        let active = self.active.as_mut()?;
        if matches!(
            active.snapshot.stage,
            QrLoginStage::Authenticated | QrLoginStage::Cancelled | QrLoginStage::Idle
        ) {
            return None;
        }
        active.key = None;
        active.snapshot.stage = QrLoginStage::Cancelled;
        active.snapshot.qr_matrix = None;
        reason.clone_into(&mut active.snapshot.message);
        active.snapshot.retryable = true;
        Some(active.snapshot.clone())
    }
}

impl AppFacade {
    pub fn qr_login_snapshot(&self, package_id: &str) -> QrLoginSnapshot {
        self.qr_login.snapshot(package_id)
    }

    pub fn prepare_anonymous_feature_invocation(
        &self,
        package_id: &str,
        feature: &str,
        action: &str,
        read_only_storage: bool,
    ) -> Result<PreparedPluginInvocation, CoreError> {
        let summary = self.require_installed_source(package_id)?;
        if !summary.enabled {
            return Err(CoreError::MissingProvider(summary.provider_id));
        }
        let package = load_installed_package(&self.plugins_dir(), &summary.package_id)?;
        if !package.manifest.declares_feature_action(feature, action) {
            return Err(CoreError::Playback(format!(
                "当前音源未声明 {feature}.{action} 能力"
            )));
        }
        let raw_config = self.load_plugin_map_raw(&summary.package_id, "config")?;
        let safe_config = strip_legacy_session_keys(&raw_config);
        let session = self.account_session(&summary.package_id)?;
        Ok(PreparedPluginInvocation {
            package_id: summary.package_id,
            provider_id: summary.provider_id,
            source_revision: summary.source_revision,
            session_epoch: session.session_epoch,
            account_scope: "guest".to_owned(),
            operation: "feature.invoke".to_owned(),
            is_read_only: read_only_storage,
            package,
            context: InvocationContext {
                config: safe_config,
                storage: BTreeMap::new(),
                read_only_storage,
                account_user_id: None,
            },
        })
    }

    /// Starts a new QR login attempt, cancelling any prior attempt and preparing a lock-free `login.qrKey` call.
    pub fn begin_qr_login(
        &mut self,
        package_id: &str,
    ) -> Result<(QrLoginSnapshot, PreparedPluginInvocation), CoreError> {
        let prepared =
            self.prepare_anonymous_feature_invocation(package_id, "login", "qrKey", true)?;
        let snapshot = self.qr_login.begin_attempt(
            &prepared.package_id,
            &prepared.provider_id,
            prepared.source_revision,
            prepared.session_epoch,
        );
        Ok((snapshot, prepared))
    }

    pub fn register_qr_challenge(
        &mut self,
        attempt_id: u64,
        key: &str,
        url: &str,
    ) -> Option<QrLoginSnapshot> {
        self.qr_login.register_challenge(attempt_id, key, url)
    }

    pub fn fail_qr_attempt(&mut self, attempt_id: u64, message: String) -> Option<QrLoginSnapshot> {
        self.qr_login.fail_attempt(attempt_id, message)
    }

    /// Prepares a lock-free `login.qrStatus` poll only if `attempt_id` is active and not expired.
    pub fn prepare_qr_poll(
        &mut self,
        attempt_id: u64,
    ) -> Result<Option<(String, PreparedPluginInvocation)>, Box<QrLoginSnapshot>> {
        let Some((package_id, key)) = self.qr_login.poll_key_if_active(attempt_id)? else {
            return Ok(None);
        };
        match self.prepare_anonymous_feature_invocation(&package_id, "login", "qrStatus", false) {
            Ok(prepared) => Ok(Some((key, prepared))),
            Err(err) => {
                if let Some(failed) = self
                    .qr_login
                    .fail_attempt(attempt_id, format!("音源不可用：{err}"))
                {
                    Err(Box::new(failed))
                } else {
                    Ok(None)
                }
            }
        }
    }

    pub fn apply_qr_poll_result(
        &mut self,
        attempt_id: u64,
        code: i64,
        authenticated: bool,
        candidate_storage: Option<BTreeMap<String, String>>,
    ) -> PollStepOutcome {
        self.qr_login
            .apply_poll_code(attempt_id, code, authenticated, candidate_storage)
    }

    pub fn record_qr_poll_error(&mut self, attempt_id: u64, reason: &str) -> PollStepOutcome {
        self.qr_login.record_poll_network_error(attempt_id, reason)
    }

    /// Commits a server-verified QR login only if the attempt is still in `Verifying` state.
    pub fn complete_qr_verification(
        &mut self,
        attempt_id: u64,
        candidate: &CandidateSessionInput,
        outcome: StartupRecheckOutcome,
    ) -> Result<Option<(QrLoginSnapshot, Option<SourceSessionState>)>, CoreError> {
        if !self.qr_login.is_attempt_verifying(attempt_id) {
            return Ok(None);
        }
        match outcome {
            StartupRecheckOutcome::Verified(account) => {
                match self.commit_verified_session(candidate, account.clone()) {
                    Ok(session) => {
                        let snap = self.qr_login.mark_authenticated(attempt_id, account);
                        Ok(snap.map(|s| (s, Some(session))))
                    }
                    Err(err) => {
                        let snap = self.qr_login.fail_attempt(attempt_id, err.to_string());
                        Ok(snap.map(|s| (s, None)))
                    }
                }
            }
            StartupRecheckOutcome::SessionInvalid(msg)
            | StartupRecheckOutcome::NetworkError(msg) => {
                let snap = self.qr_login.fail_attempt(attempt_id, msg);
                Ok(snap.map(|s| (s, None)))
            }
        }
    }

    pub fn cancel_qr_login(&mut self, reason: &str) -> Option<QrLoginSnapshot> {
        self.qr_login.cancel_active(reason)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_strict_netease_qr_url_and_rejects_tampering() {
        let key = "01234567-89ab-cdef-0123-456789abcdef";
        assert!(
            validate_netease_qr_url(key, &format!("https://music.163.com/login?codekey={key}"))
                .is_ok()
        );
        assert!(
            validate_netease_qr_url(key, &format!("http://music.163.com/login?codekey={key}"))
                .is_err()
        );
        assert!(
            validate_netease_qr_url(key, &format!("https://evil.163.com/login?codekey={key}"))
                .is_err()
        );
        assert!(
            validate_netease_qr_url(
                key,
                &format!("https://music.163.com/login?codekey={key}&extra=1")
            )
            .is_err()
        );
        assert!(
            validate_netease_qr_url(key, "https://music.163.com/login?codekey=different").is_err()
        );
        assert!(
            validate_netease_qr_url(
                key,
                &format!("https://music.163.com/login?codekey={key}#frag")
            )
            .is_err()
        );
    }

    #[test]
    fn qr_state_machine_covers_801_802_803_direct_803_800_missing_identity_and_cancel() {
        let mut mgr = QrLoginManager::default();
        let s1 = mgr.begin_attempt("org.meilox.source.netease", "netease", 1, 0);
        let key = "01234567-89ab-cdef-0123-456789abcdef";
        let url = format!("https://music.163.com/login?codekey={key}");
        let ready = mgr.register_challenge(s1.attempt_id, key, &url).unwrap();
        assert_eq!(ready.stage, QrLoginStage::WaitingScan);
        assert!(ready.qr_matrix.is_some());

        // 801 -> 802 -> cancel -> stale 803 must be ignored!
        assert!(matches!(
            mgr.apply_poll_code(s1.attempt_id, 801, false, None),
            PollStepOutcome::ContinuePolling { .. }
        ));
        assert!(matches!(
            mgr.apply_poll_code(s1.attempt_id, 802, false, None),
            PollStepOutcome::ContinuePolling { .. }
        ));
        let cancelled = mgr.cancel_active("已取消").unwrap();
        assert_eq!(cancelled.stage, QrLoginStage::Cancelled);
        assert!(cancelled.qr_matrix.is_none());

        let mut ok_storage = BTreeMap::new();
        ok_storage.insert("cookie".into(), "MUSIC_U=valid_token".into());
        assert!(matches!(
            mgr.apply_poll_code(s1.attempt_id, 803, true, Some(ok_storage.clone())),
            PollStepOutcome::Ignored
        ));

        // 803 without MUSIC_U must fail cleanly!
        let s2 = mgr.begin_attempt("org.meilox.source.netease", "netease", 1, 0);
        mgr.register_challenge(s2.attempt_id, key, &url).unwrap();
        let bad_803 = mgr.apply_poll_code(s2.attempt_id, 803, true, Some(BTreeMap::new()));
        assert!(matches!(
            bad_803,
            PollStepOutcome::Stop { snapshot } if snapshot.stage == QrLoginStage::Error
        ));

        // Direct 801 -> 803 with valid MUSIC_U enters Verifying!
        let s3 = mgr.begin_attempt("org.meilox.source.netease", "netease", 1, 0);
        mgr.register_challenge(s3.attempt_id, key, &url).unwrap();
        let good_803 = mgr.apply_poll_code(s3.attempt_id, 803, true, Some(ok_storage));
        assert!(matches!(
            good_803,
            PollStepOutcome::ReadyToVerify { snapshot, .. } if snapshot.stage == QrLoginStage::Verifying
        ));

        // 800 expired stops cleanly on fresh attempt
        let s4 = mgr.begin_attempt("org.meilox.source.netease", "netease", 1, 0);
        mgr.register_challenge(s4.attempt_id, key, &url).unwrap();
        let expired = mgr.apply_poll_code(s4.attempt_id, 800, false, None);
        assert!(matches!(
            expired,
            PollStepOutcome::Stop { snapshot } if snapshot.stage == QrLoginStage::Expired
        ));
    }
}
