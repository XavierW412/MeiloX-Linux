//! Bounded disk-backed artwork LRU cache served to UI over `meilox-art://<key>`.
//!
//! Ensures album covers never cross IPC as bloated Base64 payloads.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use sha2::{Digest, Sha256};

const MAX_ARTWORK_FILES: usize = 256;
const MAX_ARTWORK_BYTES: u64 = 128 * 1024 * 1024;

#[derive(Debug, Clone)]
pub struct ArtworkStore {
    root: PathBuf,
}

impl ArtworkStore {
    pub fn open(root: PathBuf) -> std::io::Result<Self> {
        fs::create_dir_all(&root)?;
        Ok(Self { root })
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    /// Stores image bytes under a SHA-256 content key and returns `meilox-art://<key>`.
    pub fn store_bytes(&self, bytes: &[u8], mime_type: Option<&str>) -> std::io::Result<String> {
        let ext = match mime_type.unwrap_or("image/jpeg") {
            "image/png" => "png",
            "image/webp" => "webp",
            "image/gif" => "gif",
            _ => "jpg",
        };
        let hash = hex::encode(Sha256::digest(bytes));
        let file_name = format!("{hash}.{ext}");
        let dest = self.root.join(&file_name);
        if !dest.exists() {
            let tmp = self.root.join(format!("{file_name}.part"));
            fs::write(&tmp, bytes)?;
            fs::rename(&tmp, &dest)?;
            let _ = self.enforce_lru_budget(&file_name);
        }
        Ok(format!("meilox-art://{file_name}"))
    }

    /// Safely resolves a `meilox-art://<key>` URI or bare `<key>` back to its file path and MIME.
    pub fn resolve_uri(&self, uri_or_key: &str) -> Option<(PathBuf, &'static str)> {
        let key = uri_or_key
            .strip_prefix("meilox-art://")
            .unwrap_or(uri_or_key)
            .trim_start_matches('/');
        if key.is_empty()
            || key.contains('/')
            || key.contains('\\')
            || key.contains("..")
            || !key
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'-' || b == b'_')
        {
            return None;
        }
        let path = self.root.join(key);
        if !path.is_file() {
            return None;
        }
        let mime = match path.extension().and_then(|e| e.to_str()) {
            Some("png") => "image/png",
            Some("webp") => "image/webp",
            Some("gif") => "image/gif",
            _ => "image/jpeg",
        };
        Some((path, mime))
    }

    fn enforce_lru_budget(&self, keep_name: &str) -> std::io::Result<()> {
        let mut entries: Vec<(String, PathBuf, u64, SystemTime)> = Vec::new();
        let mut total_bytes = 0u64;
        for entry in fs::read_dir(&self.root)?.flatten() {
            let path = entry.path();
            if !path.is_file() {
                continue;
            }
            let name = entry.file_name().to_string_lossy().into_owned();
            if let Ok(meta) = entry.metadata() {
                let len = meta.len();
                let mtime = meta.modified().unwrap_or(SystemTime::UNIX_EPOCH);
                total_bytes = total_bytes.saturating_add(len);
                entries.push((name, path, len, mtime));
            }
        }
        if entries.len() <= MAX_ARTWORK_FILES && total_bytes <= MAX_ARTWORK_BYTES {
            return Ok(());
        }
        entries.sort_by_key(|e| e.3);
        let mut remaining_files = entries.len();
        for (name, path, len, _) in entries {
            if remaining_files <= MAX_ARTWORK_FILES && total_bytes <= MAX_ARTWORK_BYTES {
                break;
            }
            if name == keep_name {
                continue;
            }
            if fs::remove_file(&path).is_ok() {
                remaining_files = remaining_files.saturating_sub(1);
                total_bytes = total_bytes.saturating_sub(len);
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use tempfile::tempdir;

    use super::*;

    #[test]
    fn stores_and_safely_resolves_artwork_uri() {
        let dir = tempdir().expect("tempdir");
        let store = ArtworkStore::open(dir.path().to_path_buf()).expect("open store");
        let uri = store
            .store_bytes(b"\x89PNGdemo-cover", Some("image/png"))
            .expect("store bytes");
        assert!(uri.starts_with("meilox-art://"));
        assert!(
            std::path::Path::new(&uri)
                .extension()
                .is_some_and(|ext| ext.eq_ignore_ascii_case("png"))
        );

        let (path, mime) = store.resolve_uri(&uri).expect("resolve stored uri");
        assert_eq!(mime, "image/png");
        assert!(path.exists());

        // Path traversal must be rejected
        assert!(store.resolve_uri("meilox-art://../secret.txt").is_none());
    }
}
