//! SQLite (WAL) persistence for typed opaque tracks, queue snapshots, local folders,
//! lyrics cache, plugin encrypted KV storage, and artwork LRU cache.

pub mod artwork;

pub use artwork::ArtworkStore;

use std::path::{Path, PathBuf};

use meilox_model::{InstalledSourceSummary, LyricsDocument, QueueSnapshot, Track};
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
            ",
        )?;
        Ok(Self { conn })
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
        self.conn.execute(
            "DELETE FROM installed_sources WHERE package_id = ?1",
            params![package_id],
        )?;
        self.conn.execute(
            "DELETE FROM plugin_kv WHERE package_id = ?1",
            params![package_id],
        )?;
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
}
