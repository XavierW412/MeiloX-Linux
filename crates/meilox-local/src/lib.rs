//! Built-in `local` music library scanner with embedded artwork caching and sidecar lyric discovery.

use std::fs;
use std::path::Path;

use lofty::file::{AudioFile, TaggedFileExt};
use lofty::probe::Probe;
use lofty::tag::Accessor;
use meilox_model::{AlbumCredit, ArtistCredit, Track};
use meilox_storage::ArtworkStore;
use walkdir::WalkDir;

const AUDIO_EXTENSIONS: &[&str] = &["flac", "mp3", "m4a", "aac", "ogg", "opus", "wav", "alac"];

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SidecarLyrics {
    Ttml(String),
    Lrc(String),
}

/// Scans a directory recursively, extracting metadata and optionally caching embedded cover art.
pub fn scan_directory(root: &Path) -> Vec<Track> {
    scan_directory_with_artwork(root, None)
}

pub fn scan_directory_with_artwork(
    root: &Path,
    artwork_store: Option<&ArtworkStore>,
) -> Vec<Track> {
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

        tracks.push(probe_audio_file(path, &ext_lower, artwork_store));
    }
    tracks
}

/// Looks for a sibling `.ttml` or `.lrc` sidecar file next to a local audio track.
pub fn find_sidecar_lyrics(audio_path: &Path) -> Option<SidecarLyrics> {
    let ttml_path = audio_path.with_extension("ttml");
    if ttml_path.is_file()
        && let Ok(content) = fs::read_to_string(&ttml_path)
    {
        return Some(SidecarLyrics::Ttml(content));
    }
    let lrc_path = audio_path.with_extension("lrc");
    if lrc_path.is_file()
        && let Ok(content) = fs::read_to_string(&lrc_path)
    {
        return Some(SidecarLyrics::Lrc(content));
    }
    None
}

fn probe_audio_file(path: &Path, ext_lower: &str, artwork_store: Option<&ArtworkStore>) -> Track {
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

    let artwork_uri = tag.and_then(|t| t.pictures().first()).and_then(|pic| {
        let store = artwork_store?;
        let mime = pic.mime_type().map(lofty::picture::MimeType::as_str);
        store.store_bytes(pic.data(), mime).ok()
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
        artwork_uri,
        quality_label,
        explicit: false,
        local_path: Some(canonical),
    }
}

#[cfg(test)]
mod tests {
    use tempfile::tempdir;

    use super::*;

    #[test]
    fn skips_non_audio_detects_extensions_and_discovers_sidecar_lrc() {
        let dir = tempdir().expect("tempdir");
        fs::write(dir.path().join("notes.txt"), b"hello").expect("write txt");
        let audio = dir.path().join("demo.flac");
        fs::write(&audio, b"not-real-flac").expect("write flac");
        fs::write(dir.path().join("demo.lrc"), "[00:01.00]Hello Linux").expect("write lrc");

        let found = scan_directory(dir.path());
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].provider_id, "local");
        assert_eq!(found[0].title, "demo");
        assert_eq!(found[0].quality_label.as_deref(), Some("FLAC"));

        assert_eq!(
            find_sidecar_lyrics(&audio),
            Some(SidecarLyrics::Lrc("[00:01.00]Hello Linux".to_owned()))
        );
    }
}
