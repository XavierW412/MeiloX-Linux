//! Progressive pure-RAM streaming `MediaSource` for `NO_STORE` remote playback.
//!
//! Allows Symphonia to probe headers and start decoding audio as soon as the first
//! chunks (~96 KiB) arrive over HTTPS while a background thread streams the rest
//! into memory, and cancels the download immediately when the track is skipped or stopped.

use std::io::{self, Read, Seek, SeekFrom};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

use symphonia::core::io::MediaSource;

struct StreamInner {
    buf: Vec<u8>,
    total_len: Option<u64>,
    finished: bool,
    cancelled: bool,
    error: Option<String>,
}

struct SharedStreamState {
    inner: Mutex<StreamInner>,
    notify: Condvar,
}

/// Producer handle used by the background HTTP download thread to append chunks.
pub struct StreamWriter {
    shared: Arc<SharedStreamState>,
}

impl StreamWriter {
    /// Appends a chunk of downloaded audio bytes. Returns `false` if the consumer cancelled.
    pub fn push_chunk(&self, chunk: &[u8]) -> bool {
        let mut inner = self
            .shared
            .inner
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if inner.cancelled {
            return false;
        }
        inner.buf.extend_from_slice(chunk);
        self.shared.notify.notify_all();
        true
    }

    pub fn is_cancelled(&self) -> bool {
        self.shared
            .inner
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .cancelled
    }

    pub fn finish(&self) {
        let mut inner = self
            .shared
            .inner
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        inner.finished = true;
        inner.total_len = Some(inner.buf.len() as u64);
        self.shared.notify.notify_all();
    }

    pub fn fail(&self, message: String) {
        let mut inner = self
            .shared
            .inner
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        inner.error = Some(message);
        inner.finished = true;
        self.shared.notify.notify_all();
    }
}

impl Drop for StreamWriter {
    fn drop(&mut self) {
        let mut inner = self
            .shared
            .inner
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if !inner.finished {
            inner.finished = true;
            self.shared.notify.notify_all();
        }
    }
}

/// Consumer handle passed to Symphonia; implements `Read + Seek + MediaSource`.
pub struct StreamingMediaSource {
    shared: Arc<SharedStreamState>,
    pos: usize,
}

impl std::fmt::Debug for StreamingMediaSource {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("StreamingMediaSource")
            .field("pos", &self.pos)
            .finish_non_exhaustive()
    }
}

impl StreamingMediaSource {
    /// Blocks until at least `min_bytes` are buffered, the stream finishes, or an error/timeout occurs.
    pub fn wait_for_initial_bytes(
        &self,
        min_bytes: usize,
        timeout: Duration,
    ) -> Result<usize, String> {
        let deadline = Instant::now() + timeout;
        let mut inner = self
            .shared
            .inner
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        loop {
            if let Some(err) = &inner.error {
                return Err(err.clone());
            }
            if inner.buf.len() >= min_bytes || inner.finished || inner.cancelled {
                if inner.buf.is_empty() {
                    return Err("远端音频流为空".to_owned());
                }
                return Ok(inner.buf.len());
            }
            let now = Instant::now();
            if now >= deadline {
                if !inner.buf.is_empty() {
                    return Ok(inner.buf.len());
                }
                return Err("音频流首包缓冲超时".to_owned());
            }
            let remaining = deadline.saturating_duration_since(now);
            let (guard, _) = self
                .shared
                .notify
                .wait_timeout(inner, remaining)
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            inner = guard;
        }
    }

    /// Cancels the underlying producer download immediately.
    pub fn cancel(&self) {
        let mut inner = self
            .shared
            .inner
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        inner.cancelled = true;
        self.shared.notify.notify_all();
    }
}

impl Drop for StreamingMediaSource {
    fn drop(&mut self) {
        self.cancel();
    }
}

impl Read for StreamingMediaSource {
    fn read(&mut self, out: &mut [u8]) -> io::Result<usize> {
        if out.is_empty() {
            return Ok(0);
        }
        let mut inner = self
            .shared
            .inner
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        loop {
            if self.pos < inner.buf.len() {
                let avail = &inner.buf[self.pos..];
                let n = avail.len().min(out.len());
                out[..n].copy_from_slice(&avail[..n]);
                self.pos += n;
                return Ok(n);
            }
            if let Some(err) = &inner.error {
                return Err(io::Error::other(err.clone()));
            }
            if inner.finished || inner.cancelled {
                return Ok(0);
            }
            inner = self
                .shared
                .notify
                .wait(inner)
                .unwrap_or_else(std::sync::PoisonError::into_inner);
        }
    }
}

impl Seek for StreamingMediaSource {
    fn seek(&mut self, pos: SeekFrom) -> io::Result<u64> {
        let inner = self
            .shared
            .inner
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let next_pos: i64 = match pos {
            SeekFrom::Start(offset) => i64::try_from(offset)
                .map_err(|_| io::Error::new(io::ErrorKind::InvalidInput, "seek overflow"))?,
            SeekFrom::Current(delta) => i64::try_from(self.pos)
                .map_err(|_| io::Error::new(io::ErrorKind::InvalidInput, "seek overflow"))?
                .saturating_add(delta),
            SeekFrom::End(delta) => {
                let known_end = inner
                    .total_len
                    .or_else(|| inner.finished.then_some(inner.buf.len() as u64))
                    .ok_or_else(|| {
                        io::Error::new(
                            io::ErrorKind::Unsupported,
                            "cannot seek from end on unknown-length stream",
                        )
                    })?;
                i64::try_from(known_end)
                    .map_err(|_| io::Error::new(io::ErrorKind::InvalidInput, "seek overflow"))?
                    .saturating_add(delta)
            }
        };
        if next_pos < 0 {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "invalid negative seek position",
            ));
        }
        let target = usize::try_from(next_pos)
            .map_err(|_| io::Error::new(io::ErrorKind::InvalidInput, "seek target out of range"))?;
        self.pos = target;
        Ok(self.pos as u64)
    }
}

impl MediaSource for StreamingMediaSource {
    fn is_seekable(&self) -> bool {
        let inner = self
            .shared
            .inner
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        inner.total_len.is_some() || inner.finished
    }

    fn byte_len(&self) -> Option<u64> {
        let inner = self
            .shared
            .inner
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        inner
            .total_len
            .or_else(|| inner.finished.then_some(inner.buf.len() as u64))
    }
}

/// Creates a paired `(StreamWriter, StreamingMediaSource)` backed purely by RAM.
pub fn create_streaming_media_source(
    total_len: Option<u64>,
) -> (StreamWriter, StreamingMediaSource) {
    let initial_cap = total_len
        .and_then(|n| usize::try_from(n.min(2 * 1024 * 1024)).ok())
        .unwrap_or(256 * 1024);
    let shared = Arc::new(SharedStreamState {
        inner: Mutex::new(StreamInner {
            buf: Vec::with_capacity(initial_cap),
            total_len,
            finished: false,
            cancelled: false,
            error: None,
        }),
        notify: Condvar::new(),
    });
    (
        StreamWriter {
            shared: Arc::clone(&shared),
        },
        StreamingMediaSource { shared, pos: 0 },
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::thread;

    #[test]
    fn streams_chunks_progressively_supports_seek_and_cancels_on_drop() {
        let (writer, mut reader) = create_streaming_media_source(Some(12));
        let producer = thread::spawn(move || {
            assert!(writer.push_chunk(b"hello "));
            thread::sleep(Duration::from_millis(15));
            assert!(writer.push_chunk(b"world!"));
            writer.finish();
        });

        assert!(
            reader
                .wait_for_initial_bytes(4, Duration::from_secs(2))
                .expect("initial bytes")
                >= 6
        );
        let mut all = Vec::new();
        reader.read_to_end(&mut all).expect("read all");
        assert_eq!(all, b"hello world!");

        assert_eq!(reader.seek(SeekFrom::Start(6)).expect("seek"), 6);
        let mut tail = [0u8; 6];
        reader.read_exact(&mut tail).expect("read tail");
        assert_eq!(&tail, b"world!");
        producer.join().expect("producer join");

        // Verify drop cancels writer immediately.
        let (writer2, reader2) = create_streaming_media_source(None);
        drop(reader2);
        assert!(writer2.is_cancelled());
        assert!(!writer2.push_chunk(b"ignored"));
    }
}
