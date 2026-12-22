//! Verified account session lifecycle, candidate verification, account-scoped caching,
//! and atomic logout/revocation helpers for `AppFacade`.

use std::collections::BTreeMap;
use std::time::{SystemTime, UNIX_EPOCH};

use meilox_model::{AccountSummary, SessionStatus, SourceSessionState};
use meilox_plugin::InvocationStep;
use serde_json::Value;

use crate::{AppFacade, CoreError, PreparedPluginInvocation, execute_prepared_invocation};

/// Legacy config keys that previously carried raw credentials; stripped on migration and logout
/// so old cookies can never resurrect after sign-out.
pub const LEGACY_SESSION_CONFIG_KEYS: &[&str] = &[
    "cookie",
    "sessionType",
    "musicA",
    "csrf",
    "refreshToken",
    "userId",
];

pub const SESSION_STORAGE_NAMESPACE: &str = "session_storage";

#[derive(Debug, Clone)]
pub struct CandidateSessionInput {
    pub package_id: String,
    pub provider_id: String,
    pub source_revision: u64,
    pub expected_epoch: u64,
    pub candidate_storage: BTreeMap<String, String>,
    pub session_type: Option<String>,
    pub clear_legacy_config: bool,
}

#[derive(Debug, Clone)]
pub enum StartupRecheckOutcome {
    Verified(AccountSummary),
    NetworkError(String),
    SessionInvalid(String),
}

pub fn now_unix_secs() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_secs()).unwrap_or(i64::MAX))
}

/// Parses a verified server-side `AccountSummary` from an `account.get` result value.
/// Preserves opaque string IDs (including leading zeros and 64-bit+ IDs) without numeric coercion.
pub fn parse_account_summary(
    value: &Value,
    session_type: Option<String>,
) -> Option<AccountSummary> {
    let obj = value.as_object()?;
    let account_id = obj
        .get("accountId")
        .or_else(|| obj.get("userId"))
        .and_then(|v| match v {
            Value::String(s) => Some(s.trim().to_owned()),
            Value::Number(n) => Some(n.to_string()),
            _ => None,
        })
        .filter(|s| !s.is_empty())?;
    let display_name = obj
        .get("displayName")
        .or_else(|| obj.get("nickname"))
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())?
        .to_owned();
    let avatar_url = obj
        .get("avatarUrl")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned);
    Some(AccountSummary {
        account_id,
        display_name,
        avatar_url,
        session_type,
    })
}

/// Verifies a candidate credential map by invoking `account.get` in an isolated context
/// completely outside any `AppFacade` mutex.
pub fn verify_candidate_account_lockfree(
    prepared: &PreparedPluginInvocation,
) -> Result<StartupRecheckOutcome, CoreError> {
    let step = execute_prepared_invocation(prepared, &serde_json::json!({}))?;
    match step {
        InvocationStep::Completed { result, .. } => {
            if result.is_null() {
                return Ok(StartupRecheckOutcome::SessionInvalid(
                    "服务端未确认有效账号身份".to_owned(),
                ));
            }
            let session_type = prepared.context.storage.get("sessionType").cloned();
            match parse_account_summary(&result, session_type) {
                Some(summary) => Ok(StartupRecheckOutcome::Verified(summary)),
                None => Ok(StartupRecheckOutcome::SessionInvalid(
                    "服务端返回账号资料缺少有效身份字段".to_owned(),
                )),
            }
        }
        InvocationStep::PluginError { error, .. } => match error.code {
            meilox_model::SourceErrorCode::Network | meilox_model::SourceErrorCode::Timeout => {
                Ok(StartupRecheckOutcome::NetworkError(
                    "网络异常，暂时无法向服务端复核会话".to_owned(),
                ))
            }
            meilox_model::SourceErrorCode::AuthRequired
            | meilox_model::SourceErrorCode::AuthExpired
            | meilox_model::SourceErrorCode::VerificationRequired => Ok(
                StartupRecheckOutcome::SessionInvalid("会话已失效或需要重新登录".to_owned()),
            ),
            _ => Ok(StartupRecheckOutcome::NetworkError(format!(
                "账号复核暂时不可用（{:?}）",
                error.code
            ))),
        },
        InvocationStep::HostEffect { .. } => Ok(StartupRecheckOutcome::SessionInvalid(
            "账号验证不允许触发未预期宿主效果".to_owned(),
        )),
    }
}

pub fn strip_legacy_session_keys(config: &BTreeMap<String, String>) -> BTreeMap<String, String> {
    config
        .iter()
        .filter(|(k, _)| !LEGACY_SESSION_CONFIG_KEYS.contains(&k.as_str()))
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect()
}

impl AppFacade {
    pub fn state_seq(&self) -> u64 {
        self.state_seq
    }

    pub fn list_account_sessions(&self) -> Result<Vec<SourceSessionState>, CoreError> {
        let mut sessions = self.storage.list_account_sessions()?;
        for session in &mut sessions {
            if self
                .forced_logged_out_packages
                .contains(&session.package_id)
            {
                session.status = SessionStatus::LoggedOut;
                session.account = None;
            }
        }
        Ok(sessions)
    }

    pub fn account_session(&self, package_id: &str) -> Result<SourceSessionState, CoreError> {
        let provider_id = self
            .storage
            .list_installed_sources()?
            .into_iter()
            .find(|s| s.package_id == package_id)
            .map_or_else(|| package_id.to_owned(), |s| s.provider_id);
        let source_revision = self
            .storage
            .list_installed_sources()?
            .into_iter()
            .find(|s| s.package_id == package_id)
            .map_or(0, |s| s.source_revision);
        if let Some(mut saved) = self.storage.load_account_session(package_id)? {
            if self.forced_logged_out_packages.contains(package_id) {
                saved.status = SessionStatus::LoggedOut;
                saved.account = None;
            }
            return Ok(saved);
        }
        Ok(SourceSessionState::logged_out(
            package_id,
            provider_id,
            0,
            source_revision,
            self.vault_mode,
        ))
    }

    /// Detects legacy `config.cookie` or pre-A10 `storage` credentials when no verified session exists.
    /// Never marks the user logged in; returns an isolated candidate for server-side `account.get` verification.
    pub fn detect_legacy_cookie_candidate(
        &self,
        package_id: &str,
    ) -> Result<Option<CandidateSessionInput>, CoreError> {
        let current = self.account_session(package_id)?;
        if current.status == SessionStatus::Authenticated {
            return Ok(None);
        }
        let summary = self.require_installed_source(package_id)?;
        let legacy_config = self.load_plugin_map_raw(package_id, "config")?;
        let legacy_storage = self.load_plugin_map_raw(package_id, "storage")?;

        let mut candidate_storage = legacy_storage;
        let has_config_cookie = legacy_config
            .get("cookie")
            .is_some_and(|v| !v.trim().is_empty());
        if has_config_cookie && !candidate_storage.contains_key("cookie") {
            if let Some(c) = legacy_config.get("cookie") {
                candidate_storage.insert("cookie".to_owned(), c.clone());
            }
            if let Some(st) = legacy_config.get("sessionType") {
                candidate_storage.insert("sessionType".to_owned(), st.clone());
            }
        }
        let has_cookie = candidate_storage
            .get("cookie")
            .is_some_and(|v| !v.trim().is_empty());
        if !has_cookie {
            return Ok(None);
        }
        Ok(Some(CandidateSessionInput {
            package_id: summary.package_id,
            provider_id: summary.provider_id,
            source_revision: summary.source_revision,
            expected_epoch: current.session_epoch,
            session_type: candidate_storage.get("sessionType").cloned(),
            candidate_storage,
            clear_legacy_config: true,
        }))
    }

    /// Builds an isolated `PreparedPluginInvocation` for verifying candidate credentials via `account.get`
    /// without mutating active session state.
    pub fn prepare_candidate_verification(
        &self,
        candidate: &CandidateSessionInput,
    ) -> Result<PreparedPluginInvocation, CoreError> {
        let summary = self.require_installed_source(&candidate.package_id)?;
        if !summary.enabled || summary.source_revision != candidate.source_revision {
            return Err(CoreError::Playback("音源状态已变化，候选登录已失效".into()));
        }
        let package =
            meilox_plugin::load_installed_package(&self.plugins_dir(), &summary.package_id)?;
        let raw_config = self.load_plugin_map_raw(&summary.package_id, "config")?;
        let safe_config = strip_legacy_session_keys(&raw_config);
        Ok(PreparedPluginInvocation {
            package_id: summary.package_id,
            provider_id: summary.provider_id,
            source_revision: summary.source_revision,
            session_epoch: candidate.expected_epoch,
            account_scope: "candidate".to_owned(),
            operation: "account.get".to_owned(),
            is_read_only: true,
            package,
            context: meilox_plugin::InvocationContext {
                config: safe_config,
                storage: candidate.candidate_storage.clone(),
                read_only_storage: true,
                account_user_id: None,
            },
        })
    }

    /// Atomically commits a server-verified account session after enforcing revision and epoch guards.
    pub fn commit_verified_session(
        &mut self,
        candidate: &CandidateSessionInput,
        account: AccountSummary,
    ) -> Result<SourceSessionState, CoreError> {
        let summary = self.require_installed_source(&candidate.package_id)?;
        if !summary.enabled || summary.source_revision != candidate.source_revision {
            return Err(CoreError::Playback(
                "音源在登录期间发生变更，已拒绝过期登录结果".into(),
            ));
        }
        let current = self.account_session(&candidate.package_id)?;
        if current.session_epoch != candidate.expected_epoch {
            return Err(CoreError::Playback(
                "登录尝试已过期或已被较新操作取代，已忽略迟到结果".into(),
            ));
        }

        let next_epoch = current.session_epoch.saturating_add(1);
        let next_scope = format!("acct:{}", account.account_id);
        let switching_account = current
            .account
            .as_ref()
            .is_some_and(|prev| prev.account_id != account.account_id);

        let encrypted_session = self.vault.encrypt_scoped_map(
            &candidate.package_id,
            SESSION_STORAGE_NAMESPACE,
            &next_scope,
            &candidate.candidate_storage,
        )?;

        let mut kv_upserts: Vec<(&str, Vec<u8>)> =
            vec![(SESSION_STORAGE_NAMESPACE, encrypted_session)];
        let mut kv_deletes: Vec<&str> = vec!["storage"];

        // 清理旧 config 中的会话字段，避免退出后从旧 config 自动复活。
        let raw_config = self.load_plugin_map_raw(&candidate.package_id, "config")?;
        let cleaned_config = strip_legacy_session_keys(&raw_config);
        if candidate.clear_legacy_config || cleaned_config.len() != raw_config.len() {
            if cleaned_config.is_empty() {
                kv_deletes.push("config");
            } else {
                let enc_cfg =
                    self.vault
                        .encrypt_map(&candidate.package_id, "config", &cleaned_config)?;
                kv_upserts.push(("config", enc_cfg));
            }
        }

        let next_session = SourceSessionState {
            package_id: candidate.package_id.clone(),
            provider_id: summary.provider_id.clone(),
            status: SessionStatus::Authenticated,
            account: Some(account),
            session_epoch: next_epoch,
            source_revision: summary.source_revision,
            verified_at_unix: Some(now_unix_secs()),
            vault_mode: self.vault_mode,
            error_message: None,
        };

        let upsert_refs: Vec<(&str, &[u8])> =
            kv_upserts.iter().map(|(k, v)| (*k, v.as_slice())).collect();
        let purge_scopes: Vec<Option<&str>> = if switching_account || current.account.is_none() {
            vec![None]
        } else {
            Vec::new()
        };

        self.storage.commit_session_transaction(
            &next_session,
            &upsert_refs,
            &kv_deletes,
            &purge_scopes,
        )?;
        if switching_account {
            self.purge_provider_tracks_from_queue(&summary.provider_id)?;
        }
        self.forced_logged_out_packages
            .remove(&candidate.package_id);
        self.continuation_store
            .invalidate_for_session_before(next_epoch);
        self.state_seq = self.state_seq.saturating_add(1);
        Ok(next_session)
    }

    /// Applies the outcome of a startup/reconnect server recheck without ever falsely logging out on network failure.
    pub fn apply_startup_recheck(
        &mut self,
        package_id: &str,
        expected_epoch: u64,
        outcome: StartupRecheckOutcome,
    ) -> Result<SourceSessionState, CoreError> {
        let mut session = self.account_session(package_id)?;
        if session.session_epoch != expected_epoch {
            return Ok(session);
        }
        match outcome {
            StartupRecheckOutcome::Verified(verified) => {
                if let Some(prev) = &session.account
                    && prev.account_id != verified.account_id
                {
                    return self.mark_session_expired(
                        package_id,
                        expected_epoch,
                        "服务端返回账号与本地记录不一致，已要求重新登录",
                    );
                }
                session.status = SessionStatus::Authenticated;
                session.account = Some(verified);
                session.verified_at_unix = Some(now_unix_secs());
                session.error_message = None;
                self.storage
                    .commit_session_transaction(&session, &[], &[], &[])?;
                self.state_seq = self.state_seq.saturating_add(1);
                Ok(session)
            }
            StartupRecheckOutcome::NetworkError(reason) => {
                // 断网不误注销，保留密文与本地音乐能力，进入离线待复核态。
                if session.account.is_some() {
                    session.status = SessionStatus::OfflinePending;
                    session.error_message = Some(reason);
                    self.storage
                        .commit_session_transaction(&session, &[], &[], &[])?;
                    self.state_seq = self.state_seq.saturating_add(1);
                }
                Ok(session)
            }
            StartupRecheckOutcome::SessionInvalid(reason) => {
                self.mark_session_expired(package_id, expected_epoch, &reason)
            }
        }
    }

    pub fn mark_session_expired(
        &mut self,
        package_id: &str,
        expected_epoch: u64,
        reason: &str,
    ) -> Result<SourceSessionState, CoreError> {
        let mut session = self.account_session(package_id)?;
        if session.session_epoch != expected_epoch {
            return Ok(session);
        }
        let next_epoch = session.session_epoch.saturating_add(1);
        session.status = SessionStatus::Expired;
        session.account = None;
        session.session_epoch = next_epoch;
        session.error_message = Some(reason.to_owned());
        self.continuation_store.invalidate_for_package(package_id);
        self.storage
            .commit_session_transaction(&session, &[], &[], &[None])?;
        self.purge_provider_tracks_from_queue(&session.provider_id)?;
        self.state_seq = self.state_seq.saturating_add(1);
        Ok(session)
    }

    /// Revokes the active session, increments `session_epoch`, stops protected playback,
    /// strips legacy credential config keys, purges private cache, and preserves local music.
    pub fn logout_source(&mut self, package_id: &str) -> Result<SourceSessionState, CoreError> {
        let current = self.account_session(package_id)?;
        let next_epoch = current.session_epoch.saturating_add(1);
        let provider_id = current.provider_id.clone();

        // 即使后续持久化清理失败，也先立即吊销内存态与续调票据，确保旧会话无法再激活。
        self.forced_logged_out_packages
            .insert(package_id.to_owned());
        self.bump_playback_request();
        let _ = self.qr_login.cancel_active("已退出登录，扫码流程已取消");
        self.continuation_store.invalidate_for_package(package_id);
        self.purge_provider_tracks_from_queue(&provider_id)?;

        let logged_out = SourceSessionState::logged_out(
            package_id,
            &provider_id,
            next_epoch,
            current.source_revision,
            self.vault_mode,
        );

        let namespaces = self.storage.list_plugin_kv_namespaces(package_id)?;
        let mut kv_deletes: Vec<String> =
            namespaces.into_iter().filter(|ns| ns != "config").collect();
        let mut kv_upserts: Vec<(&str, Vec<u8>)> = Vec::new();

        if let Ok(raw_config) = self.load_plugin_map_raw(package_id, "config") {
            let cleaned = strip_legacy_session_keys(&raw_config);
            if cleaned.is_empty() {
                kv_deletes.push("config".to_owned());
            } else if cleaned.len() != raw_config.len() {
                let enc = self.vault.encrypt_map(package_id, "config", &cleaned)?;
                kv_upserts.push(("config", enc));
            }
        } else {
            // 密文损坏时直接删除损坏的 config 行，防止残留脏凭据。
            kv_deletes.push("config".to_owned());
        }

        let upsert_refs: Vec<(&str, &[u8])> =
            kv_upserts.iter().map(|(k, v)| (*k, v.as_slice())).collect();
        let delete_refs: Vec<&str> = kv_deletes.iter().map(String::as_str).collect();

        self.storage.commit_session_transaction(
            &logged_out,
            &upsert_refs,
            &delete_refs,
            &[None],
        )?;
        self.forced_logged_out_packages.remove(package_id);
        self.state_seq = self.state_seq.saturating_add(1);
        Ok(logged_out)
    }

    /// Prepares a read-only `account.get` invocation for startup/manual recheck of an existing session.
    pub fn prepare_session_recheck(
        &self,
        package_id: &str,
    ) -> Result<Option<(u64, PreparedPluginInvocation)>, CoreError> {
        let session = self.account_session(package_id)?;
        if !matches!(
            session.status,
            SessionStatus::Authenticated | SessionStatus::OfflinePending
        ) {
            return Ok(None);
        }
        let summary = self.require_installed_source(package_id)?;
        if !summary.enabled {
            return Ok(None);
        }
        let package =
            meilox_plugin::load_installed_package(&self.plugins_dir(), &summary.package_id)?;
        let raw_config = self.load_plugin_map_raw(&summary.package_id, "config")?;
        let safe_config = strip_legacy_session_keys(&raw_config);
        let scope = session.account_scope();
        let storage = match self
            .storage
            .load_plugin_kv(&summary.package_id, SESSION_STORAGE_NAMESPACE)?
        {
            Some(blob) => self.vault.decrypt_scoped_map(
                &summary.package_id,
                SESSION_STORAGE_NAMESPACE,
                &scope,
                &blob,
            )?,
            None => BTreeMap::new(),
        };
        Ok(Some((
            session.session_epoch,
            PreparedPluginInvocation {
                package_id: summary.package_id,
                provider_id: summary.provider_id,
                source_revision: summary.source_revision,
                session_epoch: session.session_epoch,
                account_scope: scope,
                operation: "account.get".to_owned(),
                is_read_only: true,
                package,
                context: meilox_plugin::InvocationContext {
                    config: safe_config,
                    storage,
                    read_only_storage: true,
                    account_user_id: session.account.as_ref().map(|a| a.account_id.clone()),
                },
            },
        )))
    }

    /// Captures a best-effort `login.logout` invocation before local credentials are revoked.
    pub fn prepare_best_effort_remote_logout(
        &self,
        package_id: &str,
    ) -> Option<PreparedPluginInvocation> {
        let session = self.account_session(package_id).ok()?;
        if !matches!(
            session.status,
            SessionStatus::Authenticated | SessionStatus::OfflinePending
        ) {
            return None;
        }
        let summary = self.require_installed_source(package_id).ok()?;
        if !summary.enabled {
            return None;
        }
        let package =
            meilox_plugin::load_installed_package(&self.plugins_dir(), &summary.package_id).ok()?;
        if !package.manifest.declares_feature_action("login", "logout") {
            return None;
        }
        let context = self
            .load_invocation_context(&summary.package_id, true)
            .ok()?;
        Some(PreparedPluginInvocation {
            package_id: summary.package_id,
            provider_id: summary.provider_id,
            source_revision: summary.source_revision,
            session_epoch: session.session_epoch,
            account_scope: session.account_scope(),
            operation: "feature.invoke".to_owned(),
            is_read_only: true,
            package,
            context,
        })
    }

    /// Saves account-scoped cache only if `expected_epoch` still matches the current active session epoch.
    pub fn save_scoped_cache(
        &self,
        package_id: &str,
        expected_epoch: u64,
        cache_kind: &str,
        cache_key: &str,
        payload_json: &str,
    ) -> Result<bool, CoreError> {
        let session = self.account_session(package_id)?;
        if session.session_epoch != expected_epoch {
            return Ok(false);
        }
        let scope = session.account_scope();
        self.storage.save_account_cache(
            package_id,
            &scope,
            cache_kind,
            cache_key,
            session.session_epoch,
            payload_json,
        )?;
        Ok(true)
    }

    /// Loads account-scoped cache strictly matching the current active session scope and epoch.
    pub fn load_scoped_cache(
        &self,
        package_id: &str,
        cache_kind: &str,
        cache_key: &str,
    ) -> Result<Option<String>, CoreError> {
        let session = self.account_session(package_id)?;
        let scope = session.account_scope();
        let Some((cached_epoch, payload)) = self
            .storage
            .load_account_cache(package_id, &scope, cache_kind, cache_key)?
        else {
            return Ok(None);
        };
        if cached_epoch != session.session_epoch {
            return Ok(None);
        }
        Ok(Some(payload))
    }

    fn purge_provider_tracks_from_queue(&mut self, provider_id: &str) -> Result<(), CoreError> {
        if provider_id == "local" {
            return Ok(());
        }
        let state = self.playback.state().clone();
        let active_is_provider = self
            .playback
            .current_track()
            .is_some_and(|t| t.provider_id == provider_id);
        let has_provider_items = state.queue.iter().any(|t| t.provider_id == provider_id);
        if !has_provider_items {
            return Ok(());
        }
        if active_is_provider {
            self.audio.stop();
            self.audio_loaded = false;
        }
        let remaining: Vec<_> = state
            .queue
            .into_iter()
            .filter(|t| t.provider_id != provider_id)
            .collect();
        if remaining.is_empty() {
            self.playback.set_queue(Vec::new(), 0);
            self.playback
                .set_status(meilox_model::PlaybackStatus::Stopped);
            self.playback.seek(0);
        } else if active_is_provider {
            self.playback.set_queue(remaining, 0);
            self.playback
                .set_status(meilox_model::PlaybackStatus::Paused);
            self.playback.seek(0);
        } else {
            let current_id = self
                .playback
                .current_track()
                .map(|t| (t.provider_id.clone(), t.track_id.clone()));
            let next_idx = current_id
                .and_then(|(p, id)| {
                    remaining
                        .iter()
                        .position(|t| t.provider_id == p && t.track_id == id)
                })
                .unwrap_or(0);
            self.playback.set_queue(remaining, next_idx);
            self.playback.set_status(state.status);
            self.playback.seek(state.position_ms);
        }
        self.storage
            .save_queue_snapshot(&self.playback.to_snapshot())?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use meilox_model::{ArtistCredit, PlaybackStatus, SourceInstallOrigin, Track};
    use meilox_plugin::pack_meisource_bytes;
    use serde_json::json;
    use tempfile::tempdir;

    fn seed_recheck_facade(data_dir: &std::path::Path) {
        let manifest = json!({
            "id": "org.example.recheck",
            "providerId": "recheck",
            "name": "Recheck Mock",
            "author": "Test",
            "version": "1.0.0",
            "apiVersion": 2,
            "entry": "index.js",
            "capabilities": ["account.get", "feature.invoke"],
            "features": { "login": ["logout"] },
            "permissions": { "network": [], "storage": true }
        })
        .to_string();
        let pkg = pack_meisource_bytes(&manifest, "globalThis.sourcePlugin = {};").expect("pack");
        let local_track = Track {
            provider_id: "local".into(),
            track_id: "local-1".into(),
            title: "Local Song".into(),
            artists: vec![ArtistCredit {
                name: "Local".into(),
                artist_id: None,
            }],
            album: None,
            duration_ms: 120_000,
            artwork_uri: None,
            quality_label: None,
            explicit: false,
            local_path: Some("/tmp/dummy.wav".into()),
        };
        let remote_track = Track {
            provider_id: "recheck".into(),
            track_id: "net-1".into(),
            title: "Private Song".into(),
            local_path: None,
            ..local_track.clone()
        };

        let mut facade = AppFacade::open_persistent(Some(data_dir.to_path_buf())).expect("open1");
        facade
            .install_verified_bytes(&pkg, SourceInstallOrigin::LocalFile, None)
            .expect("install");
        let mut storage = BTreeMap::new();
        storage.insert("cookie".into(), "MUSIC_U=secret_token_alpha".into());
        let cand = CandidateSessionInput {
            package_id: "org.example.recheck".into(),
            provider_id: "recheck".into(),
            source_revision: 1,
            expected_epoch: 0,
            candidate_storage: storage,
            session_type: Some("Web".into()),
            clear_legacy_config: true,
        };
        let s = facade
            .commit_verified_session(
                &cand,
                AccountSummary {
                    account_id: "acct-A".into(),
                    display_name: "Alpha".into(),
                    avatar_url: None,
                    session_type: Some("Web".into()),
                },
            )
            .expect("commit");
        facade
            .save_scoped_cache("org.example.recheck", s.session_epoch, "liked", "p0", "[]")
            .expect("cache");
        let _ = facade.begin_play_tracks_async(vec![local_track, remote_track], 0);
    }

    #[test]
    fn a12_restart_offline_pending_expired_and_privacy_regression() {
        let dir = tempdir().expect("tempdir");
        let data_dir = dir.path().join("data");
        seed_recheck_facade(&data_dir);

        // Simulate restart: playback must default to Paused, session preserved, zero plaintext cookie in SQLite!
        let db_bytes = std::fs::read(data_dir.join("meilox.sqlite")).expect("read db");
        assert!(!String::from_utf8_lossy(&db_bytes).contains("secret_token_alpha"));

        let mut reopened = AppFacade::open_persistent(Some(data_dir)).expect("reopen");
        assert_eq!(reopened.playback_state().status, PlaybackStatus::Paused);
        let (epoch, _prep) = reopened
            .prepare_session_recheck("org.example.recheck")
            .expect("prep")
            .expect("has session");
        assert!(
            reopened
                .prepare_best_effort_remote_logout("org.example.recheck")
                .is_some()
        );

        // Network failure -> OfflinePending (NOT logged out!)
        let offline = reopened
            .apply_startup_recheck(
                "org.example.recheck",
                epoch,
                StartupRecheckOutcome::NetworkError("offline".into()),
            )
            .expect("offline");
        assert_eq!(offline.status, SessionStatus::OfflinePending);
        assert!(offline.account.is_some());

        // Server revocation -> Expired, purges private cache & remote queue tracks, preserves local!
        let expired = reopened
            .apply_startup_recheck(
                "org.example.recheck",
                offline.session_epoch,
                StartupRecheckOutcome::SessionInvalid("revoked".into()),
            )
            .expect("expired");
        assert_eq!(expired.status, SessionStatus::Expired);
        assert!(expired.account.is_none());
        assert_eq!(reopened.playback_state().queue.len(), 1);
        assert_eq!(reopened.playback_state().queue[0].provider_id, "local");
        assert!(
            reopened
                .load_scoped_cache("org.example.recheck", "liked", "p0")
                .expect("cache")
                .is_none()
        );
    }
}
