use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{SampleFormat, Stream};
use parking_lot::Mutex;
use serde::Serialize;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

const TARGET_SAMPLE_RATE: u32 = 16_000;

#[derive(Debug, Clone, Serialize)]
pub struct AudioDeviceInfo {
    pub name: String,
    pub is_default: bool,
}

pub fn list_input_devices() -> Vec<AudioDeviceInfo> {
    let host = cpal::default_host();
    let default_name = host
        .default_input_device()
        .and_then(|d| d.name().ok())
        .unwrap_or_default();

    let Ok(devices) = host.input_devices() else {
        return Vec::new();
    };

    let mut out = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for dev in devices {
        if let Ok(name) = dev.name() {
            if seen.insert(name.clone()) {
                out.push(AudioDeviceInfo {
                    is_default: name == default_name,
                    name,
                });
            }
        }
    }
    out
}

struct ActiveCapture {
    _stream: Stream,
    samples: Arc<Mutex<Vec<f32>>>,
    source_rate: u32,
}

// SAFETY: ActiveCapture is always created and dropped behind a Mutex on a dedicated thread
// or synchronized safely. On Windows WASAPI, cpal::Stream is not Send; we run capture
// on a dedicated lightweight audio owner thread to stay 100% sound and lock-free!
enum AudioCommand {
    Start {
        device_name: Option<String>,
        on_level: Arc<dyn Fn(f32) + Send + Sync>,
        reply: std::sync::mpsc::Sender<Result<(), String>>,
    },
    Stop {
        reply: std::sync::mpsc::Sender<(Vec<u8>, f32)>,
    },
    Cancel,
}

pub struct AudioRecorder {
    tx: std::sync::mpsc::Sender<AudioCommand>,
    #[allow(dead_code)]
    recording: Arc<AtomicBool>,
}

impl AudioRecorder {
    pub fn new() -> Self {
        let (tx, rx) = std::sync::mpsc::channel::<AudioCommand>();
        let recording = Arc::new(AtomicBool::new(false));
        let recording_flag = recording.clone();

        std::thread::Builder::new()
            .name("voxtype-audio".into())
            .spawn(move || {
                let mut active: Option<ActiveCapture> = None;

                while let Ok(cmd) = rx.recv() {
                    match cmd {
                        AudioCommand::Start {
                            device_name,
                            on_level,
                            reply,
                        } => {
                            active = None;
                            match start_cpal_stream(device_name.as_deref(), on_level) {
                                Ok(cap) => {
                                    active = Some(cap);
                                    recording_flag.store(true, Ordering::SeqCst);
                                    let _ = reply.send(Ok(()));
                                }
                                Err(err) => {
                                    recording_flag.store(false, Ordering::SeqCst);
                                    let _ = reply.send(Err(err));
                                }
                            }
                        }
                        AudioCommand::Stop { reply } => {
                            recording_flag.store(false, Ordering::SeqCst);
                            if let Some(cap) = active.take() {
                                drop(cap._stream);
                                let raw = std::mem::take(&mut *cap.samples.lock());
                                let (wav, dur) = encode_compact_wav(&raw, cap.source_rate);
                                let _ = reply.send((wav, dur));
                            } else {
                                let _ = reply.send((Vec::new(), 0.0));
                            }
                        }
                        AudioCommand::Cancel => {
                            recording_flag.store(false, Ordering::SeqCst);
                            active = None;
                        }
                    }
                }
            })
            .expect("failed to spawn audio thread");

        Self { tx, recording }
    }

    #[allow(dead_code)]
    pub fn is_recording(&self) -> bool {
        self.recording.load(Ordering::SeqCst)
    }

    pub fn start(
        &self,
        device_name: Option<String>,
        on_level: Arc<dyn Fn(f32) + Send + Sync>,
    ) -> Result<(), String> {
        let (reply_tx, reply_rx) = std::sync::mpsc::channel();
        self.tx
            .send(AudioCommand::Start {
                device_name,
                on_level,
                reply: reply_tx,
            })
            .map_err(|_| "Audio worker stopped".to_string())?;
        match reply_rx.recv_timeout(Duration::from_secs(3)) {
            Ok(result) => result,
            Err(_) => {
                self.cancel();
                Err("Timed out opening microphone".into())
            }
        }
    }

    pub fn stop(&self) -> (Vec<u8>, f32) {
        let (reply_tx, reply_rx) = std::sync::mpsc::channel();
        if self
            .tx
            .send(AudioCommand::Stop { reply: reply_tx })
            .is_err()
        {
            return (Vec::new(), 0.0);
        }
        reply_rx
            .recv_timeout(Duration::from_secs(3))
            .unwrap_or_default()
    }

    pub fn cancel(&self) {
        let _ = self.tx.send(AudioCommand::Cancel);
    }
}

fn start_cpal_stream(
    preferred_name: Option<&str>,
    on_level: Arc<dyn Fn(f32) + Send + Sync>,
) -> Result<ActiveCapture, String> {
    let host = cpal::default_host();
    let device = if let Some(name) = preferred_name.filter(|s| !s.trim().is_empty()) {
        host.input_devices()
            .ok()
            .and_then(|mut devs| devs.find(|d| d.name().ok().as_deref() == Some(name)))
            .or_else(|| host.default_input_device())
    } else {
        host.default_input_device()
    }
    .ok_or_else(|| "No input microphone found".to_string())?;

    let default_cfg = device
        .default_input_config()
        .map_err(|e| format!("Mic config error: {e}"))?;

    let channels = default_cfg.channels() as usize;
    let source_rate = default_cfg.sample_rate().0;
    let sample_format = default_cfg.sample_format();
    let config: cpal::StreamConfig = default_cfg.into();

    let samples: Arc<Mutex<Vec<f32>>> =
        Arc::new(Mutex::new(Vec::with_capacity(source_rate as usize * 15)));
    let samples_cb = samples.clone();
    let last_emit = Arc::new(Mutex::new(Instant::now() - Duration::from_millis(100)));

    let err_fn = |err| {
        eprintln!("cpal stream error: {err}");
    };

    let push_mono = move |mono_chunk: &[f32]| {
        if mono_chunk.is_empty() {
            return;
        }
        {
            let mut guard = samples_cb.lock();
            guard.extend_from_slice(mono_chunk);
        }
        let mut last = last_emit.lock();
        if last.elapsed() >= Duration::from_millis(38) {
            *last = Instant::now();
            let sum_sq: f32 = mono_chunk.iter().map(|&s| s * s).sum();
            let rms = (sum_sq / mono_chunk.len() as f32).sqrt();
            let level = (rms * 8.0).powf(0.72).clamp(0.04, 1.0);
            on_level(level);
        }
    };

    let stream = match sample_format {
        SampleFormat::F32 => {
            let push = push_mono;
            device
                .build_input_stream(
                    &config,
                    move |data: &[f32], _| {
                        let mono: Vec<f32> = data
                            .chunks(channels)
                            .map(|f| f.iter().sum::<f32>() / channels as f32)
                            .collect();
                        push(&mono);
                    },
                    err_fn,
                    None,
                )
                .map_err(|e| format!("Stream build error: {e}"))?
        }
        SampleFormat::I16 => {
            let push = push_mono;
            device
                .build_input_stream(
                    &config,
                    move |data: &[i16], _| {
                        let mono: Vec<f32> = data
                            .chunks(channels)
                            .map(|f| {
                                f.iter().map(|&s| s as f32 / 32768.0).sum::<f32>() / channels as f32
                            })
                            .collect();
                        push(&mono);
                    },
                    err_fn,
                    None,
                )
                .map_err(|e| format!("Stream build error: {e}"))?
        }
        SampleFormat::U16 => {
            let push = push_mono;
            device
                .build_input_stream(
                    &config,
                    move |data: &[u16], _| {
                        let mono: Vec<f32> = data
                            .chunks(channels)
                            .map(|f| {
                                f.iter()
                                    .map(|&s| (s as f32 - 32768.0) / 32768.0)
                                    .sum::<f32>()
                                    / channels as f32
                            })
                            .collect();
                        push(&mono);
                    },
                    err_fn,
                    None,
                )
                .map_err(|e| format!("Stream build error: {e}"))?
        }
        other => return Err(format!("Unsupported mic sample format: {other:?}")),
    };

    stream
        .play()
        .map_err(|e| format!("Failed to start mic stream: {e}"))?;

    Ok(ActiveCapture {
        _stream: stream,
        samples,
        source_rate,
    })
}

/// Resamples to 16 kHz mono, trims leading/trailing dead silence (keeping 120ms padding),
/// and writes a compact 16-bit PCM WAV buffer in memory.
pub fn encode_compact_wav(samples: &[f32], source_rate: u32) -> (Vec<u8>, f32) {
    if samples.is_empty() || source_rate == 0 {
        return (Vec::new(), 0.0);
    }

    // Linear resample to 16 kHz
    let resampled: Vec<f32> = if source_rate == TARGET_SAMPLE_RATE {
        samples.to_vec()
    } else {
        let ratio = source_rate as f64 / TARGET_SAMPLE_RATE as f64;
        let out_len = ((samples.len() as f64) / ratio) as usize;
        let mut out = Vec::with_capacity(out_len);
        for i in 0..out_len {
            let src_pos = i as f64 * ratio;
            let idx = src_pos as usize;
            let frac = (src_pos - idx as f64) as f32;
            let s0 = samples[idx.min(samples.len() - 1)];
            let s1 = samples[(idx + 1).min(samples.len() - 1)];
            out.push(s0 + (s1 - s0) * frac);
        }
        out
    };

    let raw_duration = resampled.len() as f32 / TARGET_SAMPLE_RATE as f32;
    if raw_duration < 0.15 {
        return (Vec::new(), raw_duration);
    }

    // Trim leading/trailing silence to reduce upload bytes & latency
    let threshold = 0.012_f32;
    let pad = (TARGET_SAMPLE_RATE as usize * 120) / 1000;
    let first_voiced = resampled.iter().position(|&s| s.abs() > threshold);
    let last_voiced = resampled.iter().rposition(|&s| s.abs() > threshold);

    let trimmed = match (first_voiced, last_voiced) {
        (Some(start), Some(end)) if end > start => {
            let s = start.saturating_sub(pad);
            let e = (end + pad).min(resampled.len());
            &resampled[s..e]
        }
        (Some(_), Some(_)) => &resampled[..],
        _ => return (Vec::new(), 0.0),
    };

    let duration = trimmed.len() as f32 / TARGET_SAMPLE_RATE as f32;
    let data_bytes = (trimmed.len() * 2) as u32;
    let mut wav = Vec::with_capacity(44 + data_bytes as usize);

    // RIFF WAV header
    wav.extend_from_slice(b"RIFF");
    wav.extend_from_slice(&(36 + data_bytes).to_le_bytes());
    wav.extend_from_slice(b"WAVE");
    wav.extend_from_slice(b"fmt ");
    wav.extend_from_slice(&16u32.to_le_bytes()); // PCM chunk size
    wav.extend_from_slice(&1u16.to_le_bytes()); // PCM format
    wav.extend_from_slice(&1u16.to_le_bytes()); // mono
    wav.extend_from_slice(&TARGET_SAMPLE_RATE.to_le_bytes());
    wav.extend_from_slice(&(TARGET_SAMPLE_RATE * 2).to_le_bytes()); // byte rate
    wav.extend_from_slice(&2u16.to_le_bytes()); // block align
    wav.extend_from_slice(&16u16.to_le_bytes()); // bits per sample
    wav.extend_from_slice(b"data");
    wav.extend_from_slice(&data_bytes.to_le_bytes());

    for &s in trimmed {
        let clamped = s.clamp(-1.0, 1.0);
        let pcm = (clamped * 32767.0) as i16;
        wav.extend_from_slice(&pcm.to_le_bytes());
    }

    (wav, duration)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn silent_audio_has_no_payload() {
        let (wav, _) = encode_compact_wav(&[0.0; 16_000], 16_000);
        assert!(wav.is_empty());
    }

    #[test]
    fn encodes_valid_16khz_wav_with_silence_trimming() {
        let mut samples = vec![0.0f32; 16_000]; // 1s silence
        samples.extend(vec![0.25f32; 8_000]); // 0.5s tone
        samples.extend(vec![0.0f32; 16_000]); // 1s silence
        let (wav, dur) = encode_compact_wav(&samples, 16_000);
        assert!(wav.starts_with(b"RIFF"));
        assert!(
            dur > 0.5 && dur < 1.0,
            "expected trimmed duration, got {dur}"
        );
    }
}
