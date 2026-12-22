//! Background pure-Rust audio playback engine using Symphonia + cpal (PipeWire/ALSA).
//!
//! Gracefully falls back to a silent hardware-free driver when running in headless CI.

use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use std::thread;
use std::time::{Duration, Instant};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};

use crate::EqualizerState;
use crate::decoder::AudioDecoder;
use crate::dsp::EqualizerBank;

enum EngineCommand {
    LoadAndPlay { path: PathBuf, start_ms: u64 },
    Pause,
    Resume,
    Stop,
    Seek(u64),
    SetVolume(f32),
    SetEq(EqualizerState),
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
            .spawn(move || audio_worker_loop(&rx, &worker_rt));

        Self { tx, runtime }
    }

    pub fn load_and_play(&self, path: PathBuf, start_ms: u64) {
        self.runtime.finished.store(false, Ordering::Release);
        self.runtime.position_ms.store(start_ms, Ordering::Release);
        let _ = self.tx.send(EngineCommand::LoadAndPlay { path, start_ms });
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

fn try_open_cpal_stream(runtime: &Arc<SharedAudioRuntime>) -> Option<(cpal::Stream, u32)> {
    let host = cpal::default_host();
    let device = host.default_output_device()?;
    let supported = device.default_output_config().ok()?;
    let sample_rate = supported.sample_rate().0;
    let channels = usize::from(supported.channels()).max(1);
    let rt = Arc::clone(runtime);

    let stream = device
        .build_output_stream(
            &supported.into(),
            move |output: &mut [f32], _| {
                if !rt.playing.load(Ordering::Acquire) {
                    output.fill(0.0);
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
                        frame[0] = f32::midpoint(el, er);
                    } else {
                        frame[0] = el;
                        frame[1] = er;
                        for extra in frame.iter_mut().skip(2) {
                            *extra = 0.0;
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

    stream.play().ok()?;
    Some((stream, sample_rate))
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
) -> bool {
    match cmd {
        EngineCommand::LoadAndPlay { path, start_ms } => {
            if let Ok(mut q) = runtime.pcm_queue.lock() {
                q.clear();
            }
            if let Ok(mut dec) = AudioDecoder::open_file(&path) {
                if start_ms > 0 {
                    let _ = dec.seek_ms(start_ms);
                }
                worker.decoder = Some(dec);
                worker.eof_reached = false;
                runtime.finished.store(false, Ordering::Release);
                runtime.position_ms.store(start_ms, Ordering::Release);
                runtime.playing.store(true, Ordering::Release);
                worker.last_tick = Instant::now();
            } else {
                worker.decoder = None;
                runtime.playing.store(false, Ordering::Release);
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
        EngineCommand::Shutdown => return false,
    }
    true
}

fn audio_worker_loop(rx: &mpsc::Receiver<EngineCommand>, runtime: &Arc<SharedAudioRuntime>) {
    let output_stream = try_open_cpal_stream(runtime);
    let output_rate = output_stream.as_ref().map_or(48_000, |(_, sr)| *sr);
    let has_hardware_output = output_stream.is_some();

    if let Ok(mut eq) = runtime.eq.lock() {
        *eq = EqualizerBank::new(output_rate, &EqualizerState::default());
    }

    let mut worker = WorkerState {
        decoder: None,
        eof_reached: false,
        last_tick: Instant::now(),
    };
    let max_buffer_samples = (output_rate as usize) * 2;

    loop {
        while let Ok(cmd) = rx.try_recv() {
            if !handle_engine_command(cmd, runtime, &mut worker) {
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

                if worker.eof_reached && buffered_ms < 20 {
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
