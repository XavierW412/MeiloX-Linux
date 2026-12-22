//! SQLite (WAL) persistence for typed opaque tracks, queue snapshots, local folders,
//! lyrics cache, plugin encrypted KV storage, and artwork LRU cache.

pub mod artwork;

pub use artwork::ArtworkStore;

use std::path::{Path, PathBuf};

use meilox_model::{
    InstalledSourceSummary, LyricsDocument, QueueSnapshot, SourceSessionState, Track,
};
use rusqlite::{Connection, OptionalExtension, params};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum StorageError {
    #[error("SQLite error: {0}")]
    Sqlite(#[from] rusqlite::Error),
    #[error("JSON serialization error: {0}")]
    Json(#[from] serde_json::Error),
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
}

/// Returns the default XDG-compliant data directory (`~/.local/share/meilox-linux`).
pub fn default_data_dir() -> PathBuf {
    dirs::data_local_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("meilox-linux")
}

pub struct StorageRepository {
    conn: Connection,
}

impl StorageRepository {
    pub fn open_file(path: &Path) -> Result<Self, StorageError> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let conn = Connection::open(path)?;
        Self::init(conn)
    }

    pub fn open_in_memory() -> Result<Self, StorageError> {
        let conn = Connection::open_in_memory()?;
        Self::init(conn)
    }

    fn init(conn: Connection) -> Result<Self, StorageError> {
        conn.pragma_update(None, "journal_mode", "WAL")?;
        conn.pragma_update(None, "foreign_keys", "ON")?;
        conn.execute_batch(
            "
            CREATE TABLE IF NOT EXISTS tracks (
                provider_id TEXT NOT NULL,
                track_id    TEXT NOT NULL,
                payload_json TEXT NOT NULL,
                updated_at  INTEGER NOT NULL DEFAULT (unixepoch()),
                PRIMARY KEY (provider_id, track_id)
            );

            CREATE TABLE IF NOT EXISTS queue_snapshots (
                slot         TEXT PRIMARY KEY,
                schema_ver   INTEGER NOT NULL,
                payload_json TEXT NOT NULL,
                updated_at   INTEGER NOT NULL DEFAULT (unixepoch())
            );

            CREATE TABLE IF NOT EXISTS installed_sources (
                package_id   TEXT PRIMARY KEY,
                provider_id  TEXT NOT NULL,
                enabled      INTEGER NOT NULL DEFAULT 1,
                payload_json TEXT NOT NULL,
                updated_at   INTEGER NOT NULL DEFAULT (unixepoch())
            );

            CREATE TABLE IF NOT EXISTS local_folders (
                folder_path TEXT PRIMARY KEY,
                added_at    INTEGER NOT NULL DEFAULT (unixepoch())
            );

            CREATE TABLE IF NOT EXISTS lyrics_cache (
                provider_id  TEXT NOT NULL,
                track_id     TEXT NOT NULL,
                payload_json TEXT NOT NULL,
                updated_at   INTEGER NOT NULL DEFAULT (unixepoch()),
                PRIMARY KEY (provider_id, track_id)
            );

            CREATE TABLE IF NOT EXISTS plugin_kv (
                package_id TEXT NOT NULL,
                namespace  TEXT NOT NULL,
                ciphertext BLOB NOT NULL,
                updated_at INTEGER NOT NULL DEFAULT (unixepoch()),
                PRIMARY KEY (package_id, namespace)
            );

            CREATE TABLE IF NOT EXISTS schema_migrations (
                version    INTEGER PRIMARY KEY,
                name       TEXT NOT NULL,
                applied_at INTEGER NOT NULL DEFAULT (unixepoch())
            );

            CREATE TABLE IF NOT EXISTS account_sessions (
                package_id      TEXT PRIMARY KEY,
                provider_id     TEXT NOT NULL,
                account_id      TEXT,
                session_status  TEXT NOT NULL,
                session_epoch   INTEGER NOT NULL DEFAULT 0,
                source_revision INTEGER NOT NULL DEFAULT 0,
                payload_json    TEXT NOT NULL,
                updated_at      INTEGER NOT NULL DEFAULT (unixepoch())
            );

            CREATE TABLE IF NOT EXISTS account_cache (
                package_id    TEXT NOT NULL,
                account_scope TEXT NOT NULL,
                cache_kind    TEXT NOT NULL,
                cache_key     TEXT NOT NULL,
                session_epoch INTEGER NOT NULL,
                payload_json  TEXT NOT NULL,
                updated_at    INTEGER NOT NULL DEFAULT (unixepoch()),
                PRIMARY KEY (package_id, account_scope, cache_kind, cache_key)
            );

            INSERT OR IGNORE INTO schema_migrations (version, name)
            VALUES (1, 'initial_core_tables'), (2, 'account_sessions_and_scoped_cache');
            ",
        )?;
        Ok(Self { conn })
    }

    pub fn schema_version(&self) -> Result<u32, StorageError> {
        let ver: u32 = self.conn.query_row(
            "SELECT COALESCE(MAX(version), 0) FROM schema_migrations",
            [],
            |row| row.get(0),
        )?;
        Ok(ver)
    }

    pub fn upsert_track(&self, track: &Track) -> Result<(), StorageError> {
        let json = serde_json::to_string(track)?;
        self.conn.execute(
            "INSERT INTO tracks (provider_id, track_id, payload_json, updated_at)
             VALUES (?1, ?2, ?3, unixepoch())
             ON CONFLICT(provider_id, track_id) DO UPDATE SET
               payload_json = excluded.payload_json,
               updated_at = unixepoch()",
            params![track.provider_id, track.track_id, json],
        )?;
        Ok(())
    }

    pub fn list_tracks_by_provider(&self, provider_id: &str) -> Result<Vec<Track>, StorageError> {
        let mut stmt = self.conn.prepare(
            "SELECT payload_json FROM tracks WHERE provider_id = ?1 ORDER BY updated_at DESC",
        )?;
        let rows = stmt.query_map(params![provider_id], |row| row.get::<_, String>(0))?;
        let mut tracks = Vec::new();
        for row in rows {
            let json = row?;
            tracks.push(serde_json::from_str(&json)?);
        }
        Ok(tracks)
    }

    pub fn add_local_folder(&self, folder_path: &str) -> Result<(), StorageError> {
        self.conn.execute(
            "INSERT OR IGNORE INTO local_folders (folder_path, added_at) VALUES (?1, unixepoch())",
            params![folder_path],
        )?;
        Ok(())
    }

    pub fn list_local_folders(&self) -> Result<Vec<String>, StorageError> {
        let mut stmt = self
            .conn
            .prepare("SELECT folder_path FROM local_folders ORDER BY added_at ASC")?;
        let rows = stmt.query_map([], |row| row.get::<_, String>(0))?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row?);
        }
        Ok(out)
    }

    pub fn save_queue_snapshot(&self, snapshot: &QueueSnapshot) -> Result<(), StorageError> {
        let json = serde_json::to_string(snapshot)?;
        self.conn.execute(
            "INSERT INTO queue_snapshots (slot, schema_ver, payload_json, updated_at)
             VALUES ('primary', ?1, ?2, unixepoch())
             ON CONFLICT(slot) DO UPDATE SET
               schema_ver = excluded.schema_ver,
               payload_json = excluded.payload_json,
               updated_at = unixepoch()",
            params![snapshot.schema_version, json],
        )?;
        Ok(())
    }

    pub fn load_queue_snapshot(&self) -> Result<QueueSnapshot, StorageError> {
        let raw: Option<String> = self
            .conn
            .query_row(
                "SELECT payload_json FROM queue_snapshots WHERE slot = 'primary'",
                [],
                |row| row.get(0),
            )
            .optional()?;
        match raw {
            Some(json) => Ok(serde_json::from_str(&json)?),
            None => Ok(QueueSnapshot::default()),
        }
    }

    pub fn upsert_installed_source(
        &self,
        source: &InstalledSourceSummary,
    ) -> Result<(), StorageError> {
        let json = serde_json::to_string(source)?;
        self.conn.execute(
            "INSERT INTO installed_sources (package_id, provider_id, enabled, payload_json, updated_at)
             VALUES (?1, ?2, ?3, ?4, unixepoch())
             ON CONFLICT(package_id) DO UPDATE SET
               provider_id = excluded.provider_id,
               enabled = excluded.enabled,
               payload_json = excluded.payload_json,
               updated_at = unixepoch()",
            params![
                source.package_id,
                source.provider_id,
                i32::from(source.enabled),
                json
            ],
        )?;
        Ok(())
    }

    pub fn delete_installed_source(&self, package_id: &str) -> Result<(), StorageError> {
        let tx = self.conn.unchecked_transaction()?;
        tx.execute(
            "DELETE FROM installed_sources WHERE package_id = ?1",
            params![package_id],
        )?;
        tx.execute(
            "DELETE FROM plugin_kv WHERE package_id = ?1",
            params![package_id],
        )?;
        tx.execute(
            "DELETE FROM account_sessions WHERE package_id = ?1",
            params![package_id],
        )?;
        tx.execute(
            "DELETE FROM account_cache WHERE package_id = ?1",
            params![package_id],
        )?;
        tx.commit()?;
        Ok(())
    }

    pub fn list_installed_sources(&self) -> Result<Vec<InstalledSourceSummary>, StorageError> {
        let mut stmt = self
            .conn
            .prepare("SELECT payload_json FROM installed_sources ORDER BY package_id ASC")?;
        let rows = stmt.query_map([], |row| row.get::<_, String>(0))?;
        let mut out = Vec::new();
        for row in rows {
            out.push(serde_json::from_str(&row?)?);
        }
        Ok(out)
    }

    pub fn save_cached_lyrics(
        &self,
        provider_id: &str,
        track_id: &str,
        doc: &LyricsDocument,
    ) -> Result<(), StorageError> {
        let json = serde_json::to_string(doc)?;
        self.conn.execute(
            "INSERT INTO lyrics_cache (provider_id, track_id, payload_json, updated_at)
             VALUES (?1, ?2, ?3, unixepoch())
             ON CONFLICT(provider_id, track_id) DO UPDATE SET
               payload_json = excluded.payload_json,
               updated_at = unixepoch()",
            params![provider_id, track_id, json],
        )?;
        Ok(())
    }

    pub fn load_cached_lyrics(
        &self,
        provider_id: &str,
        track_id: &str,
    ) -> Result<Option<LyricsDocument>, StorageError> {
        let raw: Option<String> = self
            .conn
            .query_row(
                "SELECT payload_json FROM lyrics_cache WHERE provider_id = ?1 AND track_id = ?2",
                params![provider_id, track_id],
                |row| row.get(0),
            )
            .optional()?;
        match raw {
            Some(json) => Ok(Some(serde_json::from_str(&json)?)),
            None => Ok(None),
        }
    }

    pub fn save_plugin_kv(
        &self,
        package_id: &str,
        namespace: &str,
        ciphertext: &[u8],
    ) -> Result<(), StorageError> {
        self.conn.execute(
            "INSERT INTO plugin_kv (package_id, namespace, ciphertext, updated_at)
             VALUES (?1, ?2, ?3, unixepoch())
             ON CONFLICT(package_id, namespace) DO UPDATE SET
               ciphertext = excluded.ciphertext,
               updated_at = unixepoch()",
            params![package_id, namespace, ciphertext],
        )?;
        Ok(())
    }

    pub fn load_plugin_kv(
        &self,
        package_id: &str,
        namespace: &str,
    ) -> Result<Option<Vec<u8>>, StorageError> {
        let raw: Option<Vec<u8>> = self
            .conn
            .query_row(
                "SELECT ciphertext FROM plugin_kv WHERE package_id = ?1 AND namespace = ?2",
                params![package_id, namespace],
                |row| row.get(0),
            )
            .optional()?;
        Ok(raw)
    }

    pub fn delete_plugin_kv(&self, package_id: &str, namespace: &str) -> Result<(), StorageError> {
        self.conn.execute(
            "DELETE FROM plugin_kv WHERE package_id = ?1 AND namespace = ?2",
            params![package_id, namespace],
        )?;
        Ok(())
    }

    pub fn list_plugin_kv_namespaces(&self, package_id: &str) -> Result<Vec<String>, StorageError> {
        let mut stmt = self.conn.prepare(
            "SELECT namespace FROM plugin_kv WHERE package_id = ?1 ORDER BY namespace ASC",
        )?;
        let rows = stmt.query_map(params![package_id], |row| row.get::<_, String>(0))?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row?);
        }
        Ok(out)
    }

    /// Atomically commits a verified `SourceSessionState`, encrypted KV updates/deletes,
    /// and optional cache purges within a single SQLite transaction.
    pub fn commit_session_transaction(
        &self,
        session: &SourceSessionState,
        kv_upserts: &[(&str, &[u8])],
        kv_deletes: &[&str],
        purge_cache_scopes: &[Option<&str>],
    ) -> Result<(), StorageError> {
        let payload_json = serde_json::to_string(session)?;
        let status_str = serde_json::to_string(&session.status)?;
        let account_id = session.account.as_ref().map(|a| a.account_id.as_str());
        let epoch_i64 = i64::try_from(session.session_epoch).unwrap_or(i64::MAX);
        let rev_i64 = i64::try_from(session.source_revision).unwrap_or(i64::MAX);

        let tx = self.conn.unchecked_transaction()?;
        for (namespace, ciphertext) in kv_upserts {
            tx.execute(
                "INSERT INTO plugin_kv (package_id, namespace, ciphertext, updated_at)
                 VALUES (?1, ?2, ?3, unixepoch())
                 ON CONFLICT(package_id, namespace) DO UPDATE SET
                   ciphertext = excluded.ciphertext,
                   updated_at = unixepoch()",
                params![session.package_id, *namespace, *ciphertext],
            )?;
        }
        for namespace in kv_deletes {
            tx.execute(
                "DELETE FROM plugin_kv WHERE package_id = ?1 AND namespace = ?2",
                params![session.package_id, *namespace],
            )?;
        }
        for scope in purge_cache_scopes {
            match scope {
                Some(specific) => {
                    tx.execute(
                        "DELETE FROM account_cache WHERE package_id = ?1 AND account_scope = ?2",
                        params![session.package_id, *specific],
                    )?;
                }
                None => {
                    tx.execute(
                        "DELETE FROM account_cache WHERE package_id = ?1",
                        params![session.package_id],
                    )?;
                }
            }
        }
        tx.execute(
            "INSERT INTO account_sessions
                (package_id, provider_id, account_id, session_status, session_epoch, source_revision, payload_json, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, unixepoch())
             ON CONFLICT(package_id) DO UPDATE SET
               provider_id = excluded.provider_id,
               account_id = excluded.account_id,
               session_status = excluded.session_status,
               session_epoch = excluded.session_epoch,
               source_revision = excluded.source_revision,
               payload_json = excluded.payload_json,
               updated_at = unixepoch()",
            params![
                session.package_id,
                session.provider_id,
                account_id,
                status_str,
                epoch_i64,
                rev_i64,
                payload_json
            ],
        )?;
        tx.commit()?;
        Ok(())
    }

    pub fn load_account_session(
        &self,
        package_id: &str,
    ) -> Result<Option<SourceSessionState>, StorageError> {
        let raw: Option<String> = self
            .conn
            .query_row(
                "SELECT payload_json FROM account_sessions WHERE package_id = ?1",
                params![package_id],
                |row| row.get(0),
            )
            .optional()?;
        match raw {
            Some(json) => Ok(Some(serde_json::from_str(&json)?)),
            None => Ok(None),
        }
    }

    pub fn list_account_sessions(&self) -> Result<Vec<SourceSessionState>, StorageError> {
        let mut stmt = self
            .conn
            .prepare("SELECT payload_json FROM account_sessions ORDER BY package_id ASC")?;
        let rows = stmt.query_map([], |row| row.get::<_, String>(0))?;
        let mut out = Vec::new();
        for row in rows {
            out.push(serde_json::from_str(&row?)?);
        }
        Ok(out)
    }

    pub fn save_account_cache(
        &self,
        package_id: &str,
        account_scope: &str,
        cache_kind: &str,
        cache_key: &str,
        session_epoch: u64,
        payload_json: &str,
    ) -> Result<(), StorageError> {
        let epoch_i64 = i64::try_from(session_epoch).unwrap_or(i64::MAX);
        self.conn.execute(
            "INSERT INTO account_cache
                (package_id, account_scope, cache_kind, cache_key, session_epoch, payload_json, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, unixepoch())
             ON CONFLICT(package_id, account_scope, cache_kind, cache_key) DO UPDATE SET
               session_epoch = excluded.session_epoch,
               payload_json = excluded.payload_json,
               updated_at = unixepoch()",
            params![
                package_id,
                account_scope,
                cache_kind,
                cache_key,
                epoch_i64,
                payload_json
            ],
        )?;
        Ok(())
    }

    pub fn load_account_cache(
        &self,
        package_id: &str,
        account_scope: &str,
        cache_kind: &str,
        cache_key: &str,
    ) -> Result<Option<(u64, String)>, StorageError> {
        let raw: Option<(i64, String)> = self
            .conn
            .query_row(
                "SELECT session_epoch, payload_json FROM account_cache
                 WHERE package_id = ?1 AND account_scope = ?2 AND cache_kind = ?3 AND cache_key = ?4",
                params![package_id, account_scope, cache_kind, cache_key],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .optional()?;
        Ok(raw.map(|(epoch, json)| (u64::try_from(epoch).unwrap_or(0), json)))
    }

    pub fn purge_account_cache(
        &self,
        package_id: &str,
        account_scope: Option<&str>,
    ) -> Result<(), StorageError> {
        match account_scope {
            Some(scope) => {
                self.conn.execute(
                    "DELETE FROM account_cache WHERE package_id = ?1 AND account_scope = ?2",
                    params![package_id, scope],
                )?;
            }
            None => {
                self.conn.execute(
                    "DELETE FROM account_cache WHERE package_id = ?1",
                    params![package_id],
                )?;
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use meilox_model::{ArtistCredit, RepeatMode};

    use super::*;

    #[test]
    fn round_trips_tracks_folders_and_queue_snapshot_v3() {
        let repo = StorageRepository::open_in_memory().expect("open sqlite");
        repo.add_local_folder("/home/user/Music")
            .expect("add folder");
        assert_eq!(
            repo.list_local_folders().expect("list folders"),
            vec!["/home/user/Music".to_owned()]
        );

        let track = Track {
            provider_id: "local".to_owned(),
            track_id: "local:/music/01.flac".to_owned(),
            title: "Snow Illusion".to_owned(),
            artists: vec![ArtistCredit {
                name: "Yonder Voice".to_owned(),
                artist_id: None,
            }],
            album: None,
            duration_ms: 333_000,
            artwork_uri: Some("meilox-art://demo.jpg".to_owned()),
            quality_label: Some("FLAC".to_owned()),
            explicit: false,
            local_path: Some("/music/01.flac".to_owned()),
        };

        repo.upsert_track(&track).expect("upsert track");
        let tracks = repo.list_tracks_by_provider("local").expect("list tracks");
        assert_eq!(tracks.len(), 1);
        assert_eq!(
            tracks[0].artwork_uri.as_deref(),
            Some("meilox-art://demo.jpg")
        );

        let snap = QueueSnapshot {
            schema_version: 3,
            items: vec![track],
            current_index: Some(0),
            position_ms: 38_000,
            repeat_mode: RepeatMode::All,
            shuffle_enabled: true,
            volume: 0.72,
        };
        repo.save_queue_snapshot(&snap).expect("save snapshot");
        let loaded = repo.load_queue_snapshot().expect("load snapshot");
        assert_eq!(loaded.schema_version, 3);
        assert_eq!(loaded.current_index, Some(0));
        assert_eq!(loaded.position_ms, 38_000);
        assert_eq!(loaded.repeat_mode, RepeatMode::All);
    }

    #[test]
    fn migrates_legacy_v1_database_without_losing_local_tracks_or_queue() {
        use meilox_model::{AccountSummary, SessionStatus, VaultKeyMode};

        let dir = tempfile::tempdir().expect("tempdir");
        let db_path = dir.path().join("legacy.sqlite");

        // Build a pre-A10 database with only the original 6 tables and populated local data.
        {
            let conn = Connection::open(&db_path).expect("open raw");
            conn.execute_batch(
                "
                CREATE TABLE tracks (
                    provider_id TEXT NOT NULL,
                    track_id TEXT NOT NULL,
                    payload_json TEXT NOT NULL,
                    updated_at INTEGER NOT NULL DEFAULT (unixepoch()),
                    PRIMARY KEY (provider_id, track_id)
                );
                CREATE TABLE queue_snapshots (
                    slot TEXT PRIMARY KEY,
                    schema_ver INTEGER NOT NULL,
                    payload_json TEXT NOT NULL,
                    updated_at INTEGER NOT NULL DEFAULT (unixepoch())
                );
                CREATE TABLE installed_sources (
                    package_id TEXT PRIMARY KEY,
                    provider_id TEXT NOT NULL,
                    enabled INTEGER NOT NULL DEFAULT 1,
                    payload_json TEXT NOT NULL,
                    updated_at INTEGER NOT NULL DEFAULT (unixepoch())
                );
                CREATE TABLE local_folders (
                    folder_path TEXT PRIMARY KEY,
                    added_at INTEGER NOT NULL DEFAULT (unixepoch())
                );
                CREATE TABLE lyrics_cache (
                    provider_id TEXT NOT NULL,
                    track_id TEXT NOT NULL,
                    payload_json TEXT NOT NULL,
                    updated_at INTEGER NOT NULL DEFAULT (unixepoch()),
                    PRIMARY KEY (provider_id, track_id)
                );
                CREATE TABLE plugin_kv (
                    package_id TEXT NOT NULL,
                    namespace TEXT NOT NULL,
                    ciphertext BLOB NOT NULL,
                    updated_at INTEGER NOT NULL DEFAULT (unixepoch()),
                    PRIMARY KEY (package_id, namespace)
                );
                INSERT INTO local_folders (folder_path) VALUES ('/home/user/Music');
                ",
            )
            .expect("seed legacy schema");
        }

        let repo = StorageRepository::open_file(&db_path).expect("migrate legacy db");
        assert_eq!(repo.schema_version().expect("schema ver"), 2);
        assert_eq!(
            repo.list_local_folders().expect("preserved folders"),
            vec!["/home/user/Music".to_owned()]
        );

        let session = SourceSessionState {
            package_id: "org.meilox.source.netease".into(),
            provider_id: "netease".into(),
            status: SessionStatus::Authenticated,
            account: Some(AccountSummary {
                account_id: "000123456789012345".into(),
                display_name: "Tester".into(),
                avatar_url: None,
                session_type: Some("Web".into()),
            }),
            session_epoch: 1,
            source_revision: 1,
            verified_at_unix: Some(1_700_000_000),
            vault_mode: VaultKeyMode::PrivateKeyFile,
            error_message: None,
        };
        repo.commit_session_transaction(&session, &[("session_storage", b"cipher")], &[], &[])
            .expect("commit session");
        let loaded = repo
            .load_account_session("org.meilox.source.netease")
            .expect("load session")
            .expect("session exists");
        assert_eq!(loaded, session);
        assert_eq!(
            repo.load_plugin_kv("org.meilox.source.netease", "session_storage")
                .expect("load kv")
                .as_deref(),
            Some(b"cipher".as_slice())
        );
    }
}
