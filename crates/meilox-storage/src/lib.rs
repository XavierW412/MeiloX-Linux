//! SQLite (WAL) persistence for typed opaque tracks, queue snapshots, and installed sources.

use std::path::Path;

use meilox_model::{InstalledSourceSummary, QueueSnapshot, Track};
use rusqlite::{Connection, OptionalExtension, params};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum StorageError {
    #[error("SQLite error: {0}")]
    Sqlite(#[from] rusqlite::Error),
    #[error("JSON serialization error: {0}")]
    Json(#[from] serde_json::Error),
}

pub struct StorageRepository {
    conn: Connection,
}

impl StorageRepository {
    pub fn open_file(path: &Path) -> Result<Self, StorageError> {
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
}

#[cfg(test)]
mod tests {
    use meilox_model::{ArtistCredit, RepeatMode};

    use super::*;

    #[test]
    fn round_trips_tracks_and_queue_snapshot_v3() {
        let repo = StorageRepository::open_in_memory().expect("open sqlite");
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
            artwork_uri: None,
            quality_label: Some("FLAC".to_owned()),
            explicit: false,
            local_path: Some("/music/01.flac".to_owned()),
        };

        repo.upsert_track(&track).expect("upsert track");
        let tracks = repo.list_tracks_by_provider("local").expect("list tracks");
        assert_eq!(tracks.len(), 1);
        assert_eq!(tracks[0].track_id, track.track_id);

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
