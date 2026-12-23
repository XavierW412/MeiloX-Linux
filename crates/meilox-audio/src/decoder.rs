//! Symphonia-based pure-Rust audio decoder supporting FLAC, MP3, ALAC, AAC, OGG, and WAV.

use std::fs::File;
use std::io::Cursor;
use std::path::Path;

use symphonia::core::audio::SampleBuffer;
use symphonia::core::codecs::DecoderOptions;
use symphonia::core::errors::Error as SymphoniaError;
use symphonia::core::formats::{FormatOptions, SeekMode, SeekTo};
use symphonia::core::io::{MediaSource, MediaSourceStream, MediaSourceStreamOptions};
use symphonia::core::meta::MetadataOptions;
use symphonia::core::probe::Hint;
use symphonia::core::units::Time;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum DecodeError {
    #[error("I/O error opening audio file: {0}")]
    Io(#[from] std::io::Error),
    #[error("audio probe/decode failed: {0}")]
    Symphonia(#[from] SymphoniaError),
    #[error("no playable audio track found in media container")]
    NoAudioTrack,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AudioSpec {
    pub sample_rate: u32,
    pub channels: usize,
    pub duration_ms: u64,
}

/// Decodes a local audio file into interleaved stereo `f32` PCM chunks on demand.
pub struct AudioDecoder {
    format: Box<dyn symphonia::core::formats::FormatReader>,
    decoder: Box<dyn symphonia::core::codecs::Decoder>,
    track_id: u32,
    spec: AudioSpec,
    position_frames: u64,
}

impl AudioDecoder {
    pub fn open_file(path: &Path) -> Result<Self, DecodeError> {
        let file = File::open(path)?;
        Self::open_media_source(Box::new(file), path.extension().and_then(|e| e.to_str()))
    }

    pub fn open_source(file: File, extension: Option<&str>) -> Result<Self, DecodeError> {
        Self::open_media_source(Box::new(file), extension)
    }

    /// Decodes an in-memory audio buffer (used for `NO_STORE` remote streams with zero disk writes).
    pub fn open_memory(bytes: Vec<u8>, extension: Option<&str>) -> Result<Self, DecodeError> {
        Self::open_media_source(Box::new(Cursor::new(bytes)), extension)
    }

    /// Decodes a progressive pure-RAM `StreamingMediaSource` so playback starts before the whole file arrives.
    pub fn open_stream(
        source: crate::stream::StreamingMediaSource,
        extension: Option<&str>,
    ) -> Result<Self, DecodeError> {
        Self::open_media_source(Box::new(source), extension)
    }

    fn open_media_source(
        source: Box<dyn MediaSource>,
        extension: Option<&str>,
    ) -> Result<Self, DecodeError> {
        let mss = MediaSourceStream::new(source, MediaSourceStreamOptions::default());
        let mut hint = Hint::new();
        if let Some(ext) = extension {
            hint.with_extension(ext);
        }

        let probed = symphonia::default::get_probe().format(
            &hint,
            mss,
            &FormatOptions::default(),
            &MetadataOptions::default(),
        )?;
        let format = probed.format;
        let track = format
            .tracks()
            .iter()
            .find(|t| t.codec_params.codec != symphonia::core::codecs::CODEC_TYPE_NULL)
            .ok_or(DecodeError::NoAudioTrack)?;

        let track_id = track.id;
        let sample_rate = track.codec_params.sample_rate.unwrap_or(44_100);
        let channels = track.codec_params.channels.map_or(2, |c| c.count().max(1));
        let duration_ms = track.codec_params.n_frames.map_or(0, |frames| {
            frames
                .saturating_mul(1_000)
                .checked_div(u64::from(sample_rate))
                .unwrap_or(0)
        });

        let decoder = symphonia::default::get_codecs()
            .make(&track.codec_params, &DecoderOptions::default())?;

        Ok(Self {
            format,
            decoder,
            track_id,
            spec: AudioSpec {
                sample_rate,
                channels,
                duration_ms,
            },
            position_frames: 0,
        })
    }

    pub fn spec(&self) -> AudioSpec {
        self.spec
    }

    pub fn position_ms(&self) -> u64 {
        self.position_frames
            .saturating_mul(1_000)
            .checked_div(u64::from(self.spec.sample_rate))
            .unwrap_or(0)
    }

    pub fn seek_ms(&mut self, position_ms: u64) -> Result<(), DecodeError> {
        let seconds = position_ms / 1_000;
        #[allow(clippy::cast_precision_loss)]
        let frac = (position_ms % 1_000) as f64 / 1_000.0;
        let seeked = self.format.seek(
            SeekMode::Accurate,
            SeekTo::Time {
                time: Time::new(seconds, frac),
                track_id: Some(self.track_id),
            },
        )?;
        self.decoder.reset();
        self.position_frames = seeked.actual_ts;
        Ok(())
    }

    /// Reads the next decoded packet as interleaved stereo `(left, right)` `f32` samples.
    /// Returns `Ok(None)` cleanly at EOF.
    pub fn next_stereo_packet(&mut self) -> Result<Option<Vec<f32>>, DecodeError> {
        loop {
            let packet = match self.format.next_packet() {
                Ok(pkt) => pkt,
                Err(SymphoniaError::IoError(err))
                    if err.kind() == std::io::ErrorKind::UnexpectedEof =>
                {
                    return Ok(None);
                }
                Err(SymphoniaError::ResetRequired) => {
                    self.decoder.reset();
                    continue;
                }
                Err(err) => return Err(DecodeError::Symphonia(err)),
            };

            if packet.track_id() != self.track_id {
                continue;
            }

            let decoded = match self.decoder.decode(&packet) {
                Ok(buf) => buf,
                Err(SymphoniaError::DecodeError(_)) => continue,
                Err(err) => return Err(DecodeError::Symphonia(err)),
            };

            let spec = *decoded.spec();
            let channels = spec.channels.count().max(1);
            let frames = decoded.frames();
            self.position_frames = self.position_frames.saturating_add(frames as u64);

            let mut sample_buf = SampleBuffer::<f32>::new(decoded.capacity() as u64, spec);
            sample_buf.copy_interleaved_ref(decoded);
            let samples = sample_buf.samples();

            let mut stereo = Vec::with_capacity(frames * 2);
            if channels == 1 {
                for &s in samples {
                    stereo.push(s);
                    stereo.push(s);
                }
            } else {
                for frame in samples.chunks_exact(channels) {
                    stereo.push(frame[0]);
                    stereo.push(frame[1]);
                }
            }
            return Ok(Some(stereo));
        }
    }
}

#[cfg(test)]
mod tests {
    use std::io::Read;
    use std::path::PathBuf;

    use tempfile::NamedTempFile;

    use super::*;

    #[test]
    fn decodes_upstream_offline_mock_tone_wav_and_seeks() {
        let fixture = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/plugins/offline-mock.meisource");
        let file = File::open(&fixture).expect("open fixture");
        let mut archive = zip::ZipArchive::new(file).expect("open zip");
        let mut wav_bytes = Vec::new();
        archive
            .by_name("assets/tone.wav")
            .expect("tone.wav in fixture")
            .read_to_end(&mut wav_bytes)
            .expect("read wav");

        let mut tmp = NamedTempFile::with_suffix(".wav").expect("temp wav");
        std::io::Write::write_all(&mut tmp, &wav_bytes).expect("write wav");

        let mut dec = AudioDecoder::open_file(tmp.path()).expect("open decoder");
        assert!(dec.spec().sample_rate >= 8_000);
        assert!(dec.spec().duration_ms >= 500);

        let mut total_stereo_samples = 0usize;
        while let Some(pkt) = dec.next_stereo_packet().expect("decode packet") {
            total_stereo_samples += pkt.len();
        }
        assert!(total_stereo_samples > 1_000);

        dec.seek_ms(200).expect("seek should succeed");
        assert!(
            dec.next_stereo_packet()
                .expect("packet after seek")
                .is_some()
        );

        // Also verify zero-disk in-memory decoding + seeking for NO_STORE streams.
        let mut mem_dec = AudioDecoder::open_memory(wav_bytes, Some("wav")).expect("open memory");
        assert!(mem_dec.spec().sample_rate >= 8_000);
        mem_dec.seek_ms(150).expect("memory seek");
        assert!(mem_dec.next_stereo_packet().expect("memory pkt").is_some());
    }
}
