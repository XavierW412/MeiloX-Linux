//! Pure Rust playback engine: Symphonia decoder, 10-band biquad EQ, cpal/PipeWire output,
//! and queue transport controller.

pub mod decoder;
pub mod dsp;
pub mod engine;
pub mod stream;

pub use decoder::{AudioDecoder, AudioSpec, DecodeError};
pub use dsp::EqualizerBank;
pub use engine::AudioEngine;
pub use stream::{StreamWriter, StreamingMediaSource, create_streaming_media_source};

use std::hash::{BuildHasher, RandomState};

use meilox_model::{PlaybackStatus, QueueSnapshot, RepeatMode, Track};
use serde::{Deserialize, Serialize};

pub const EQ_BAND_FREQUENCIES_HZ: [u32; 10] =
    [31, 62, 125, 250, 500, 1000, 2000, 4000, 8000, 16000];

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EqualizerState {
    pub enabled: bool,
    /// Gains in dB clamped to [-12.0, +12.0].
    pub gains_db: [f32; 10],
}

impl Default for EqualizerState {
    fn default() -> Self {
        Self {
            enabled: false,
            gains_db: [0.0; 10],
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlaybackEngineState {
    pub status: PlaybackStatus,
    pub queue: Vec<Track>,
    pub current_index: Option<usize>,
    pub position_ms: u64,
    pub energy: f32,
    pub repeat_mode: RepeatMode,
    pub shuffle_enabled: bool,
    pub volume: f32,
    pub equalizer: EqualizerState,
    pub error: Option<String>,
}

impl Default for PlaybackEngineState {
    fn default() -> Self {
        Self {
            status: PlaybackStatus::Stopped,
            queue: Vec::new(),
            current_index: None,
            position_ms: 0,
            energy: 0.0,
            repeat_mode: RepeatMode::Off,
            shuffle_enabled: false,
            volume: 0.85,
            equalizer: EqualizerState::default(),
            error: None,
        }
    }
}

pub struct PlaybackController {
    state: PlaybackEngineState,
    shuffle_order: Vec<usize>,
}

impl PlaybackController {
    pub fn from_snapshot(snapshot: QueueSnapshot) -> Self {
        let valid_index = snapshot
            .current_index
            .filter(|&idx| idx < snapshot.items.len());
        let mut controller = Self {
            state: PlaybackEngineState {
                status: if valid_index.is_some() {
                    PlaybackStatus::Paused
                } else {
                    PlaybackStatus::Stopped
                },
                queue: snapshot.items,
                current_index: valid_index,
                position_ms: snapshot.position_ms,
                energy: 0.0,
                repeat_mode: snapshot.repeat_mode,
                shuffle_enabled: snapshot.shuffle_enabled,
                volume: snapshot.volume.clamp(0.0, 1.0),
                equalizer: EqualizerState::default(),
                error: None,
            },
            shuffle_order: Vec::new(),
        };
        controller.reset_shuffle_order();
        controller
    }

    pub fn state(&self) -> &PlaybackEngineState {
        &self.state
    }

    pub fn sync_live_metrics(&mut self, position_ms: u64, energy: f32) {
        self.state.position_ms = position_ms;
        self.state.energy = energy.clamp(0.0, 1.0);
    }

    pub fn current_track(&self) -> Option<&Track> {
        self.state
            .current_index
            .and_then(|idx| self.state.queue.get(idx))
    }

    pub fn set_queue(&mut self, items: Vec<Track>, start_index: usize) {
        self.state.error = None;
        self.state.queue = items;
        if self.state.queue.is_empty() {
            self.state.current_index = None;
            self.state.status = PlaybackStatus::Stopped;
            self.state.position_ms = 0;
        } else {
            self.state.current_index = Some(start_index.min(self.state.queue.len() - 1));
            self.state.status = PlaybackStatus::Playing;
            self.state.position_ms = 0;
        }
        self.reset_shuffle_order();
    }

    pub fn set_error(&mut self, error: Option<String>) {
        self.state.error = error;
    }

    pub fn set_current_quality_label(&mut self, quality: Option<String>) {
        if let Some(idx) = self.state.current_index
            && let Some(track) = self.state.queue.get_mut(idx)
        {
            track.quality_label = quality;
        }
    }

    fn reset_shuffle_order(&mut self) {
        self.shuffle_order = (0..self.state.queue.len()).collect();
        if self.state.shuffle_enabled {
            let random = RandomState::new();
            self.shuffle_order.sort_by_key(|index| {
                (
                    Some(*index) != self.state.current_index,
                    random.hash_one(index),
                )
            });
        }
    }

    pub fn set_status(&mut self, status: PlaybackStatus) {
        self.state.status = status;
    }

    pub fn toggle_play_pause(&mut self) {
        match self.state.status {
            PlaybackStatus::Playing => self.state.status = PlaybackStatus::Paused,
            PlaybackStatus::Paused | PlaybackStatus::Loading => {
                if self.state.current_index.is_some() {
                    self.state.status = PlaybackStatus::Playing;
                }
            }
            PlaybackStatus::Stopped => {
                if !self.state.queue.is_empty() {
                    self.state.current_index = Some(self.state.current_index.unwrap_or(0));
                    self.state.status = PlaybackStatus::Playing;
                }
            }
        }
    }

    pub fn seek(&mut self, position_ms: u64) {
        if let Some(track) = self.current_track() {
            let ceiling = if track.duration_ms > 0 {
                track.duration_ms
            } else {
                position_ms
            };
            self.state.position_ms = position_ms.min(ceiling);
        }
    }

    pub fn set_volume(&mut self, volume: f32) {
        self.state.volume = volume.clamp(0.0, 1.0);
    }

    pub fn set_equalizer(&mut self, mut eq: EqualizerState) {
        for g in &mut eq.gains_db {
            *g = g.clamp(-12.0, 12.0);
        }
        self.state.equalizer = eq;
    }

    pub fn cycle_repeat_mode(&mut self) {
        self.state.repeat_mode = match self.state.repeat_mode {
            RepeatMode::Off => RepeatMode::All,
            RepeatMode::All => RepeatMode::One,
            RepeatMode::One => RepeatMode::Off,
        };
    }

    pub fn toggle_shuffle(&mut self) {
        self.state.shuffle_enabled = !self.state.shuffle_enabled;
        self.reset_shuffle_order();
    }

    /// Inserts a track immediately after the currently playing item (`P11`).
    pub fn insert_next(&mut self, track: Track) {
        let insert_at = self
            .state
            .current_index
            .map_or(self.state.queue.len(), |idx| {
                (idx + 1).min(self.state.queue.len())
            });
        self.state.queue.insert(insert_at, track);
        self.reset_shuffle_order();
    }

    /// Appends a track to the end of the queue (`P11`).
    pub fn append_to_queue(&mut self, track: Track) {
        self.state.queue.push(track);
        self.reset_shuffle_order();
    }

    /// Removes the item at `index`, keeping `current_index` accurate.
    /// Returns `true` when the active playing track itself was removed.
    pub fn remove_at(&mut self, index: usize) -> bool {
        if index >= self.state.queue.len() {
            return false;
        }
        self.state.queue.remove(index);
        let removed_active = match self.state.current_index {
            Some(cur) if cur == index => {
                if self.state.queue.is_empty() {
                    self.state.current_index = None;
                    self.state.status = PlaybackStatus::Stopped;
                    self.state.position_ms = 0;
                } else {
                    self.state.current_index = Some(cur.min(self.state.queue.len() - 1));
                    self.state.position_ms = 0;
                }
                true
            }
            Some(cur) if index < cur => {
                self.state.current_index = Some(cur - 1);
                false
            }
            _ => false,
        };
        self.reset_shuffle_order();
        removed_active
    }

    /// Reorders a queue entry while keeping `current_index` pointed at the same playing entry (`P11`).
    pub fn move_item(&mut self, from: usize, to: usize) {
        let len = self.state.queue.len();
        if from >= len || to >= len || from == to {
            return;
        }
        let item = self.state.queue.remove(from);
        self.state.queue.insert(to, item);
        if let Some(cur) = self.state.current_index {
            let next_cur = if cur == from {
                to
            } else if from < cur && cur <= to {
                cur - 1
            } else if to <= cur && cur < from {
                cur + 1
            } else {
                cur
            };
            self.state.current_index = Some(next_cur);
        }
        self.reset_shuffle_order();
    }

    /// Clears the entire queue and resets playback to Stopped (`P11`).
    pub fn clear_queue(&mut self) {
        self.state.queue.clear();
        self.state.current_index = None;
        self.state.status = PlaybackStatus::Stopped;
        self.state.position_ms = 0;
        self.state.energy = 0.0;
        self.state.error = None;
        self.shuffle_order.clear();
    }

    pub fn advance_after_finished(&mut self) -> Option<&Track> {
        if self.state.repeat_mode == RepeatMode::One && self.state.current_index.is_some() {
            self.state.position_ms = 0;
            return self.current_track();
        }
        self.next_track()
    }

    pub fn next_track(&mut self) -> Option<&Track> {
        let current = self
            .shuffle_order
            .iter()
            .position(|index| Some(*index) == self.state.current_index);
        let next = if let Some(position) = current {
            self.shuffle_order.get(position + 1).or_else(|| {
                (self.state.repeat_mode == RepeatMode::All)
                    .then(|| self.shuffle_order.first())
                    .flatten()
            })
        } else {
            self.shuffle_order.first()
        }
        .copied();
        if let Some(index) = next {
            self.state.current_index = Some(index);
            self.state.position_ms = 0;
            self.state.status = PlaybackStatus::Playing;
        } else {
            self.state.status = PlaybackStatus::Stopped;
            self.state.position_ms = 0;
            return None;
        }
        self.current_track()
    }

    pub fn previous_track(&mut self) -> Option<&Track> {
        let len = self.state.queue.len();
        if len == 0 {
            return None;
        }
        if self.state.position_ms > 3_000 {
            self.state.position_ms = 0;
            self.state.status = PlaybackStatus::Playing;
            return self.current_track();
        }
        let position = self
            .shuffle_order
            .iter()
            .position(|index| Some(*index) == self.state.current_index)
            .unwrap_or(0);
        let prev = if position == 0 && self.state.repeat_mode == RepeatMode::All {
            self.shuffle_order[len - 1]
        } else {
            self.shuffle_order[position.saturating_sub(1)]
        };
        self.state.current_index = Some(prev);
        self.state.position_ms = 0;
        self.state.status = PlaybackStatus::Playing;
        self.current_track()
    }

    pub fn to_snapshot(&self) -> QueueSnapshot {
        QueueSnapshot {
            schema_version: 3,
            items: self.state.queue.clone(),
            current_index: self.state.current_index,
            position_ms: self.state.position_ms,
            repeat_mode: self.state.repeat_mode,
            shuffle_enabled: self.state.shuffle_enabled,
            volume: self.state.volume,
        }
    }
}

#[cfg(test)]
mod tests {
    use meilox_model::ArtistCredit;

    use super::*;

    fn sample_track(id: &str) -> Track {
        Track {
            provider_id: "local".to_owned(),
            track_id: id.to_owned(),
            title: format!("Track {id}"),
            artists: vec![ArtistCredit {
                name: "Artist".to_owned(),
                artist_id: None,
            }],
            album: None,
            duration_ms: 180_000,
            artwork_uri: None,
            quality_label: Some("FLAC".to_owned()),
            explicit: false,
            local_path: None,
        }
    }

    #[test]
    fn end_of_queue_stops_and_shuffle_visits_each_track_once() {
        let mut ctrl = PlaybackController::from_snapshot(QueueSnapshot::default());
        ctrl.set_queue(
            vec![sample_track("1"), sample_track("2"), sample_track("3")],
            0,
        );
        ctrl.toggle_shuffle();
        let mut visited = vec![ctrl.current_track().unwrap().track_id.clone()];
        while let Some(track) = ctrl.advance_after_finished() {
            visited.push(track.track_id.clone());
        }
        visited.sort();
        assert_eq!(visited, ["1", "2", "3"]);
        assert_eq!(ctrl.state().status, PlaybackStatus::Stopped);
    }

    #[test]
    fn transitions_queue_and_repeat_modes() {
        let mut ctrl = PlaybackController::from_snapshot(QueueSnapshot::default());
        ctrl.set_queue(vec![sample_track("1"), sample_track("2")], 0);
        assert_eq!(ctrl.state().status, PlaybackStatus::Playing);

        ctrl.cycle_repeat_mode(); // All
        assert_eq!(ctrl.next_track().map(|t| t.track_id.as_str()), Some("2"));
        assert_eq!(ctrl.next_track().map(|t| t.track_id.as_str()), Some("1"));

        ctrl.seek(12_000);
        assert_eq!(
            ctrl.previous_track().map(|t| t.track_id.as_str()),
            Some("1")
        );
        assert_eq!(ctrl.state().position_ms, 0);
    }
}
