//! Background pure-Rust audio playback engine using Symphonia + cpal (PipeWire/ALSA).
//!
//! Gracefully falls back to a silent hardware-free driver when running in headless CI.

use std::collections::VecDeque;
use std::fs::File;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use std::thread;
use std::time::{Duration, Instant};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use meilox_model::AudioOutputDeviceInfo;

use crate::EqualizerState;
use crate::decoder::AudioDecoder;
use crate::dsp::EqualizerBank;
use crate::stream::StreamingMediaSource;

enum AudioInput {
    Local(PathBuf),
    Buffered(File),
    Memory {
        bytes: Vec<u8>,
        extension: Option<String>,
    },
    Stream {
        source: StreamingMediaSource,
        extension: Option<String>,
    },
}

enum EngineCommand {
    LoadAndPlay {
        input: AudioInput,
        start_ms: u64,
        reply: mpsc::Sender<Result<(), String>>,
    },
    Pause,
    Resume,
    Stop,
    Seek(u64),
    SetVolume(f32),
    SetEq(EqualizerState),
    SelectOutputDevice(Option<String>),
    Shutdown,
}

struct SharedAudioRuntime {
    playing: AtomicBool,
    finished: AtomicBool,
    position_ms: AtomicU64,
    volume_bits: AtomicU32,
    energy_bits: AtomicU32,
    pcm_queue: Mutex<VecDeque<f32>>,
    eq: Mutex<EqualizerBank>,
}

/// Handle to the background real-time audio worker.
pub struct AudioEngine {
    tx: mpsc::Sender<EngineCommand>,
    runtime: Arc<SharedAudioRuntime>,
}

impl AudioEngine {
    pub fn spawn() -> Self {
        Self::spawn_with_silent_driver(false)
    }

    /// 仅在无声硬件测试环境中允许模拟时钟。
    pub fn spawn_with_silent_driver(allow_silent: bool) -> Self {
        let (tx, rx) = mpsc::channel::<EngineCommand>();
        let runtime = Arc::new(SharedAudioRuntime {
            playing: AtomicBool::new(false),
            finished: AtomicBool::new(false),
            position_ms: AtomicU64::new(0),
            volume_bits: AtomicU32::new(0.85_f32.to_bits()),
            energy_bits: AtomicU32::new(0.0_f32.to_bits()),
            pcm_queue: Mutex::new(VecDeque::with_capacity(96_000)),
            eq: Mutex::new(EqualizerBank::new(48_000, &EqualizerState::default())),
        });
        let worker_rt = Arc::clone(&runtime);
        let _ = thread::Builder::new()
            .name("meilox-audio-worker".to_owned())
            .spawn(move || audio_worker_loop(&rx, &worker_rt, allow_silent));

        Self { tx, runtime }
    }

    pub fn load_and_play(&self, path: PathBuf, start_ms: u64) -> Result<(), String> {
        self.load_input(AudioInput::Local(path), start_ms)
    }

    pub fn load_buffered_and_play(&self, file: File, start_ms: u64) -> Result<(), String> {
        self.load_input(AudioInput::Buffered(file), start_ms)
    }

    /// Plays a decoded in-memory audio buffer without creating any temporary file on disk.
    pub fn load_memory_and_play(
        &self,
        bytes: Vec<u8>,
        extension: Option<String>,
        start_ms: u64,
    ) -> Result<(), String> {
        self.load_input(AudioInput::Memory { bytes, extension }, start_ms)
    }

    /// Plays a progressive pure-RAM stream as soon as initial headers arrive (zero disk writes).
    pub fn load_stream_and_play(
        &self,
        source: StreamingMediaSource,
        extension: Option<String>,
        start_ms: u64,
    ) -> Result<(), String> {
        self.load_input(AudioInput::Stream { source, extension }, start_ms)
    }

    fn load_input(&self, input: AudioInput, start_ms: u64) -> Result<(), String> {
        let (reply, result) = mpsc::channel();
        self.runtime.finished.store(false, Ordering::Release);
        self.runtime.position_ms.store(start_ms, Ordering::Release);
        self.tx
            .send(EngineCommand::LoadAndPlay {
                input,
                start_ms,
                reply,
            })
            .map_err(|_| "音频工作线程已关闭".to_owned())?;
        result
            .recv_timeout(Duration::from_secs(10))
            .map_err(|_| "音频加载超时".to_owned())?
    }

    pub fn pause(&self) {
        self.runtime.playing.store(false, Ordering::Release);
        let _ = self.tx.send(EngineCommand::Pause);
    }

    pub fn resume(&self) {
        self.runtime.playing.store(true, Ordering::Release);
        let _ = self.tx.send(EngineCommand::Resume);
    }

    pub fn stop(&self) {
        self.runtime.playing.store(false, Ordering::Release);
        self.runtime.position_ms.store(0, Ordering::Release);
        let _ = self.tx.send(EngineCommand::Stop);
    }

    pub fn seek(&self, position_ms: u64) {
        self.runtime
            .position_ms
            .store(position_ms, Ordering::Release);
        let _ = self.tx.send(EngineCommand::Seek(position_ms));
    }

    pub fn set_volume(&self, volume: f32) {
        let clamped = volume.clamp(0.0, 1.0);
        self.runtime
            .volume_bits
            .store(clamped.to_bits(), Ordering::Release);
        let _ = self.tx.send(EngineCommand::SetVolume(clamped));
    }

    pub fn set_equalizer(&self, eq: EqualizerState) {
        let _ = self.tx.send(EngineCommand::SetEq(eq));
    }

    /// Lists available Linux/system audio output devices via `cpal` (`P11`).
    pub fn list_output_devices() -> Vec<AudioOutputDeviceInfo> {
        let host = cpal::default_host();
        let default_name = host.default_output_device().and_then(|d| d.name().ok());
        let Ok(devices) = host.output_devices() else {
            return Vec::new();
        };
        devices
            .filter_map(|d| d.name().ok())
            .map(|name| AudioOutputDeviceInfo {
                is_default: default_name.as_deref() == Some(name.as_str()),
                name,
            })
            .collect()
    }

    /// Switches the active `cpal` output stream to the named device (or system default when `None`).
    pub fn select_output_device(&self, device_name: Option<String>) {
        let _ = self.tx.send(EngineCommand::SelectOutputDevice(device_name));
    }

    pub fn position_ms(&self) -> u64 {
        self.runtime.position_ms.load(Ordering::Acquire)
    }

    pub fn energy(&self) -> f32 {
        f32::from_bits(self.runtime.energy_bits.load(Ordering::Acquire))
    }

    pub fn take_finished_flag(&self) -> bool {
        self.runtime.finished.swap(false, Ordering::AcqRel)
    }
}

impl Drop for AudioEngine {
    fn drop(&mut self) {
        let _ = self.tx.send(EngineCommand::Shutdown);
    }
}

fn try_open_cpal_stream(
    runtime: &Arc<SharedAudioRuntime>,
    preferred_name: Option<&str>,
) -> Option<(cpal::Stream, u32)> {
    let host = cpal::default_host();
    let device = preferred_name
        .and_then(|target| {
            host.output_devices()
                .ok()?
                .find(|d| d.name().ok().as_deref() == Some(target))
        })
        .or_else(|| host.default_output_device())?;
    let supported = device.default_output_config().ok()?;
    let sample_rate = supported.sample_rate().0;
    let format = supported.sample_format();
    let config = supported.into();
    let stream = match format {
        cpal::SampleFormat::I8 => build_stream::<i8>(&device, &config, runtime),
        cpal::SampleFormat::I16 => build_stream::<i16>(&device, &config, runtime),
        cpal::SampleFormat::I32 => build_stream::<i32>(&device, &config, runtime),
        cpal::SampleFormat::I64 => build_stream::<i64>(&device, &config, runtime),
        cpal::SampleFormat::U8 => build_stream::<u8>(&device, &config, runtime),
        cpal::SampleFormat::U16 => build_stream::<u16>(&device, &config, runtime),
        cpal::SampleFormat::U32 => build_stream::<u32>(&device, &config, runtime),
        cpal::SampleFormat::U64 => build_stream::<u64>(&device, &config, runtime),
        cpal::SampleFormat::F32 => build_stream::<f32>(&device, &config, runtime),
        cpal::SampleFormat::F64 => build_stream::<f64>(&device, &config, runtime),
        _ => return None,
    }?;
    stream.play().ok()?;
    Some((stream, sample_rate))
}

fn build_stream<T: cpal::SizedSample + cpal::FromSample<f32>>(
    device: &cpal::Device,
    config: &cpal::StreamConfig,
    runtime: &Arc<SharedAudioRuntime>,
) -> Option<cpal::Stream> {
    let channels = usize::from(config.channels).max(1);
    let rt = Arc::clone(runtime);
    let stream = device
        .build_output_stream(
            config,
            move |output: &mut [T], _| {
                if !rt.playing.load(Ordering::Acquire) {
                    output.fill(T::from_sample(0.0));
                    rt.energy_bits.store(0.0_f32.to_bits(), Ordering::Release);
                    return;
                }
                let vol = f32::from_bits(rt.volume_bits.load(Ordering::Acquire));
                let mut sum_sq = 0.0_f32;
                let mut count = 0usize;

                let mut queue = match rt.pcm_queue.lock() {
                    Ok(g) => g,
                    Err(p) => p.into_inner(),
                };
                let mut eq = match rt.eq.lock() {
                    Ok(g) => g,
                    Err(p) => p.into_inner(),
                };

                for frame in output.chunks_mut(channels) {
                    let l = queue.pop_front().unwrap_or(0.0);
                    let r = queue.pop_front().unwrap_or(l);
                    let (el, er) = eq.process_stereo(l * vol, r * vol);
                    if channels == 1 {
                        frame[0] = T::from_sample(f32::midpoint(el, er).clamp(-1.0, 1.0));
                    } else {
                        frame[0] = T::from_sample(el.clamp(-1.0, 1.0));
                        frame[1] = T::from_sample(er.clamp(-1.0, 1.0));
                        for extra in frame.iter_mut().skip(2) {
                            *extra = T::from_sample(0.0);
                        }
                    }
                    sum_sq += el * el + er * er;
                    count += 2;
                }
                if count > 0 {
                    #[allow(clippy::cast_precision_loss)]
                    let rms = (sum_sq / count as f32).sqrt().clamp(0.0, 1.0);
                    rt.energy_bits.store(rms.to_bits(), Ordering::Release);
                }
            },
            |_err| {},
            None,
        )
        .ok()?;

    Some(stream)
}

#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_precision_loss
)]
fn resample_stereo(input: &[f32], src_rate: u32, dst_rate: u32) -> Vec<f32> {
    if src_rate == dst_rate || input.len() < 4 {
        return input.to_vec();
    }
    let in_frames = input.len() / 2;
    let ratio = f64::from(src_rate) / f64::from(dst_rate);
    let out_frames = ((in_frames as f64) / ratio).round().max(1.0) as usize;
    let mut out = Vec::with_capacity(out_frames * 2);

    for i in 0..out_frames {
        let src_pos = (i as f64) * ratio;
        let idx = (src_pos.floor() as usize).min(in_frames - 1);
        let next = (idx + 1).min(in_frames - 1);
        let frac = (src_pos - idx as f64) as f32;
        let l = input[idx * 2] * (1.0 - frac) + input[next * 2] * frac;
        let r = input[idx * 2 + 1] * (1.0 - frac) + input[next * 2 + 1] * frac;
        out.push(l);
        out.push(r);
    }
    out
}

struct WorkerState {
    decoder: Option<AudioDecoder>,
    eof_reached: bool,
    last_tick: Instant,
}

fn handle_engine_command(
    cmd: EngineCommand,
    runtime: &Arc<SharedAudioRuntime>,
    worker: &mut WorkerState,
    output_available: bool,
) -> bool {
    match cmd {
        EngineCommand::LoadAndPlay {
            input,
            start_ms,
            reply,
        } => {
            runtime.playing.store(false, Ordering::Release);
            if let Ok(mut q) = runtime.pcm_queue.lock() {
                q.clear();
            }
            worker.decoder = None;
            worker.eof_reached = false;
            let result = if output_available {
                match input {
                    AudioInput::Local(path) => AudioDecoder::open_file(&path),
                    AudioInput::Buffered(file) => AudioDecoder::open_source(file, None),
                    AudioInput::Memory { bytes, extension } => {
                        AudioDecoder::open_memory(bytes, extension.as_deref())
                    }
                    AudioInput::Stream { source, extension } => {
                        AudioDecoder::open_stream(source, extension.as_deref())
                    }
                }
                .and_then(|mut decoder| {
                    if start_ms > 0 {
                        decoder.seek_ms(start_ms)?;
                    }
                    Ok(decoder)
                })
                .map_err(|err| format!("无法播放音频：{err}"))
            } else {
                Err("无法连接系统音频输出，请检查音频设备".to_owned())
            };
            match result {
                Ok(decoder) => {
                    worker.decoder = Some(decoder);
                    runtime.finished.store(false, Ordering::Release);
                    runtime.position_ms.store(start_ms, Ordering::Release);
                    runtime.playing.store(true, Ordering::Release);
                    worker.last_tick = Instant::now();
                    let _ = reply.send(Ok(()));
                }
                Err(error) => {
                    let _ = reply.send(Err(error));
                }
            }
        }
        EngineCommand::Pause => {
            runtime.playing.store(false, Ordering::Release);
        }
        EngineCommand::Resume => {
            if worker.decoder.is_some() {
                runtime.playing.store(true, Ordering::Release);
                worker.last_tick = Instant::now();
            }
        }
        EngineCommand::Stop => {
            worker.decoder = None;
            worker.eof_reached = false;
            runtime.playing.store(false, Ordering::Release);
            runtime.position_ms.store(0, Ordering::Release);
            if let Ok(mut q) = runtime.pcm_queue.lock() {
                q.clear();
            }
        }
        EngineCommand::Seek(ms) => {
            if let Some(dec) = worker.decoder.as_mut() {
                if let Ok(mut q) = runtime.pcm_queue.lock() {
                    q.clear();
                }
                let _ = dec.seek_ms(ms);
                worker.eof_reached = false;
                runtime.position_ms.store(ms, Ordering::Release);
            }
        }
        EngineCommand::SetVolume(vol) => {
            runtime
                .volume_bits
                .store(vol.clamp(0.0, 1.0).to_bits(), Ordering::Release);
        }
        EngineCommand::SetEq(eq_state) => {
            if let Ok(mut eq) = runtime.eq.lock() {
                eq.update(&eq_state);
            }
        }
        EngineCommand::SelectOutputDevice(_) => {}
        EngineCommand::Shutdown => return false,
    }
    true
}

fn audio_worker_loop(
    rx: &mpsc::Receiver<EngineCommand>,
    runtime: &Arc<SharedAudioRuntime>,
    allow_silent: bool,
) {
    let mut output_stream = try_open_cpal_stream(runtime, None);
    let mut output_rate = output_stream.as_ref().map_or(48_000, |(_, sr)| *sr);
    let mut has_hardware_output = output_stream.is_some();

    if let Ok(mut eq) = runtime.eq.lock() {
        *eq = EqualizerBank::new(output_rate, &EqualizerState::default());
    }

    let mut worker = WorkerState {
        decoder: None,
        eof_reached: false,
        last_tick: Instant::now(),
    };
    let mut max_buffer_samples = (output_rate as usize) * 2;

    loop {
        while let Ok(cmd) = rx.try_recv() {
            if let EngineCommand::SelectOutputDevice(name) = cmd {
                // 切换输出设备前先释放旧流，避免双流重叠发声。
                drop(output_stream);
                output_stream = try_open_cpal_stream(runtime, name.as_deref());
                output_rate = output_stream.as_ref().map_or(48_000, |(_, sr)| *sr);
                has_hardware_output = output_stream.is_some();
                max_buffer_samples = (output_rate as usize) * 2;
                if let Ok(mut q) = runtime.pcm_queue.lock() {
                    q.clear();
                }
                continue;
            }
            if !handle_engine_command(
                cmd,
                runtime,
                &mut worker,
                has_hardware_output || allow_silent,
            ) {
                drop(output_stream);
                return;
            }
        }

        if runtime.playing.load(Ordering::Acquire)
            && let Some(dec) = worker.decoder.as_mut()
        {
            if has_hardware_output {
                let queued = runtime.pcm_queue.lock().map_or(0, |q| q.len());
                if queued < max_buffer_samples && !worker.eof_reached {
                    match dec.next_stereo_packet() {
                        Ok(Some(pkt)) => {
                            let resampled =
                                resample_stereo(&pkt, dec.spec().sample_rate, output_rate);
                            if let Ok(mut q) = runtime.pcm_queue.lock() {
                                q.extend(resampled);
                            }
                        }
                        Ok(None) | Err(_) => {
                            worker.eof_reached = true;
                        }
                    }
                }

                let buffered_ms = runtime
                    .pcm_queue
                    .lock()
                    .map_or(0, |q| (q.len() as u64 / 2) * 1_000 / u64::from(output_rate));
                let actual_pos = dec.position_ms().saturating_sub(buffered_ms);
                runtime.position_ms.store(actual_pos, Ordering::Release);

                if worker.eof_reached && runtime.pcm_queue.lock().is_ok_and(|q| q.is_empty()) {
                    runtime.playing.store(false, Ordering::Release);
                    runtime.finished.store(true, Ordering::Release);
                }
            } else {
                let elapsed_ms = u64::try_from(worker.last_tick.elapsed().as_millis()).unwrap_or(0);
                if elapsed_ms >= 20 {
                    worker.last_tick = Instant::now();
                    let next_pos =
                        runtime.position_ms.fetch_add(elapsed_ms, Ordering::AcqRel) + elapsed_ms;
                    if dec.spec().duration_ms > 0 && next_pos >= dec.spec().duration_ms {
                        runtime.playing.store(false, Ordering::Release);
                        runtime.finished.store(true, Ordering::Release);
                    }
                }
            }
        }

        thread::sleep(Duration::from_millis(12));
    }
}
