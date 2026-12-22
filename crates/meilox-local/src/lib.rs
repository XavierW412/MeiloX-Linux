//! Built-in `local` music library scanner using `lofty` metadata extraction.

use std::path::Path;

use lofty::file::{AudioFile, TaggedFileExt};
use lofty::probe::Probe;
use lofty::tag::Accessor;
use meilox_model::{AlbumCredit, ArtistCredit, Track};
use walkdir::WalkDir;

const AUDIO_EXTENSIONS: &[&str] = &["flac", "mp3", "m4a", "aac", "ogg", "opus", "wav", "alac"];

/// Scans a directory recursively and extracts metadata for supported audio files.
pub fn scan_directory(root: &Path) -> Vec<Track> {
    if !root.exists() {
        return Vec::new();
    }

    let mut tracks = Vec::new();
    for entry in WalkDir::new(root).follow_links(false).into_iter().flatten() {
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let Some(ext) = path.extension().and_then(|e| e.to_str()) else {
            continue;
        };
        let ext_lower = ext.to_ascii_lowercase();
        if !AUDIO_EXTENSIONS.contains(&ext_lower.as_str()) {
            continue;
        }

        tracks.push(probe_audio_file(path, &ext_lower));
    }
    tracks
}

fn probe_audio_file(path: &Path, ext_lower: &str) -> Track {
    let fallback_title = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("Unknown Track")
        .to_owned();
    let canonical = path.to_string_lossy().into_owned();

    let Ok(tagged_file) = Probe::open(path).and_then(Probe::read) else {
        return Track {
            provider_id: "local".to_owned(),
            track_id: format!("local:{canonical}"),
            title: fallback_title,
            artists: vec![ArtistCredit {
                name: "Unknown Artist".to_owned(),
                artist_id: None,
            }],
            album: None,
            duration_ms: 0,
            artwork_uri: None,
            quality_label: Some(ext_lower.to_ascii_uppercase()),
            explicit: false,
            local_path: Some(canonical),
        };
    };

    let properties = tagged_file.properties();
    let duration_ms = u64::try_from(properties.duration().as_millis()).unwrap_or(u64::MAX);
    let quality_label = match (properties.bit_depth(), properties.sample_rate()) {
        (Some(bits), Some(sr)) if bits >= 24 || sr > 48_000 => {
            Some(format!("Hi-Res {bits}bit/{}kHz", sr / 1000))
        }
        (Some(bits), Some(sr)) => Some(format!("无损 {bits}bit/{}kHz", sr / 1000)),
        _ => Some(ext_lower.to_ascii_uppercase()),
    };

    let tag = tagged_file
        .primary_tag()
        .or_else(|| tagged_file.first_tag());
    let title = tag
        .and_then(|t| t.title().map(std::borrow::Cow::into_owned))
        .filter(|s| !s.trim().is_empty())
        .unwrap_or(fallback_title);
    let artist = tag
        .and_then(|t| t.artist().map(std::borrow::Cow::into_owned))
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| "Unknown Artist".to_owned());
    let album = tag
        .and_then(|t| t.album().map(std::borrow::Cow::into_owned))
        .filter(|s| !s.trim().is_empty())
        .map(|title| AlbumCredit {
            title,
            album_id: None,
        });

    Track {
        provider_id: "local".to_owned(),
        track_id: format!("local:{canonical}"),
        title,
        artists: vec![ArtistCredit {
            name: artist,
            artist_id: None,
        }],
        album,
        duration_ms,
        artwork_uri: None,
        quality_label,
        explicit: false,
        local_path: Some(canonical),
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use tempfile::tempdir;

    use super::*;

    #[test]
    fn skips_non_audio_and_detects_supported_extensions() {
        let dir = tempdir().expect("tempdir");
        fs::write(dir.path().join("notes.txt"), b"hello").expect("write txt");
        fs::write(dir.path().join("demo.flac"), b"not-real-flac").expect("write flac");

        let found = scan_directory(dir.path());
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].provider_id, "local");
        assert_eq!(found[0].title, "demo");
        assert_eq!(found[0].quality_label.as_deref(), Some("FLAC"));
    }
}
