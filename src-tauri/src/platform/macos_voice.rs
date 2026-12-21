use crate::platform::voice::{CapturedAudio, LevelCallback, VoiceHardware};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use juno_core::error::{AppError, AppResult};
use juno_core::voice::{
    AudioDeviceInfo, EnergyVad, TtsEngineKind, VadTransition, VoiceDescriptor, VoiceLevelFrame,
    VoicePillState, analyze_pcm_frame, select_default_feminine_voice,
};
use std::io::Cursor;
use std::process::Command;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tokio_util::sync::CancellationToken;

#[link(name = "CoreGraphics", kind = "framework")]
unsafe extern "C" {
    fn CGRequestListenEventAccess() -> bool;
}

const FEMININE_VOICE_HINTS: &[&str] = &[
    "ava",
    "zoe",
    "samantha",
    "karen",
    "moira",
    "tessa",
    "nicky",
    "siri",
    "allison",
    "victoria",
    "kate",
    "serena",
    "stephanie",
    "fiona",
    "veena",
    "martha",
    "joelle",
    "matilda",
    "ellen",
    "audrey",
    "amelie",
    "anna",
    "alice",
    "monica",
    "paulina",
    "luciana",
    "kyoko",
    "yuna",
];

const MASCULINE_VOICE_HINTS: &[&str] = &[
    "alex", "daniel", "tom", "oliver", "arthur", "aaron", "fred", "ralph", "albert", "bruce",
    "junior", "lee", "gordon", "rishi", "reed", "eddy", "jorge", "diego", "luca", "thomas",
];

pub struct MacosVoiceHardware;

impl MacosVoiceHardware {
    pub fn new() -> Self {
        Self
    }
}

impl Default for MacosVoiceHardware {
    fn default() -> Self {
        Self::new()
    }
}

impl VoiceHardware for MacosVoiceHardware {
    fn list_audio_devices(&self) -> AppResult<Vec<AudioDeviceInfo>> {
        let host = cpal::default_host();
        let default_in = host
            .default_input_device()
            .and_then(|d| d.description().ok().map(|desc| desc.name().to_owned()));
        let default_out = host
            .default_output_device()
            .and_then(|d| d.description().ok().map(|desc| desc.name().to_owned()));

        let mut devices = Vec::new();
        if let Ok(inputs) = host.input_devices() {
            for dev in inputs {
                if let Ok(desc) = dev.description() {
                    let name = desc.name().to_owned();
                    let is_default = default_in.as_deref() == Some(name.as_str());
                    devices.push(AudioDeviceInfo {
                        id: format!("in:{name}"),
                        name,
                        is_input: true,
                        is_default,
                    });
                }
            }
        }
        if let Ok(outputs) = host.output_devices() {
            for dev in outputs {
                if let Ok(desc) = dev.description() {
                    let name = desc.name().to_owned();
                    let is_default = default_out.as_deref() == Some(name.as_str());
                    devices.push(AudioDeviceInfo {
                        id: format!("out:{name}"),
                        name,
                        is_input: false,
                        is_default,
                    });
                }
            }
        }
        Ok(devices)
    }

    fn list_system_voices(&self) -> AppResult<Vec<VoiceDescriptor>> {
        let out = Command::new("say")
            .args(["-v", "?"])
            .output()
            .map_err(|e| AppError::internal(format!("Failed to enumerate macOS voices: {e}")))?;
        if !out.status.success() {
            return Err(AppError::internal(
                "macOS `say -v ?` returned non-zero status",
            ));
        }
        let text = String::from_utf8_lossy(&out.stdout);
        let mut voices = Vec::new();
        for line in text.lines() {
            let trimmed = line.trim();
            if trimmed.is_empty() {
                continue;
            }
            let Some(hash_idx) = trimmed.find('#') else {
                continue;
            };
            let left = trimmed[..hash_idx].trim();
            let mut parts = left.rsplitn(2, char::is_whitespace);
            let Some(lang) = parts.next() else {
                continue;
            };
            let Some(raw_name) = parts.next() else {
                continue;
            };
            let name = raw_name.trim();
            if name.is_empty() {
                continue;
            }
            let lower = name.to_ascii_lowercase();
            let quality = if lower.contains("premium") {
                "premium"
            } else if lower.contains("enhanced") {
                "enhanced"
            } else if lower.contains("compact") {
                "compact"
            } else {
                "standard"
            };
            let gender_hint = if FEMININE_VOICE_HINTS.iter().any(|h| lower.contains(h)) {
                "feminine"
            } else if MASCULINE_VOICE_HINTS.iter().any(|h| lower.contains(h)) {
                "masculine"
            } else {
                "unknown"
            };
            voices.push(VoiceDescriptor {
                voice_id: name.to_owned(),
                display_name: name.to_owned(),
                language: lang.replace('_', "-"),
                gender_hint: gender_hint.to_owned(),
                quality: quality.to_owned(),
                engine: TtsEngineKind::MacosSystem,
            });
        }
        Ok(voices)
    }

    fn capture_microphone(
        &self,
        input_device_id: Option<&str>,
        vad_threshold: Option<f32>,
        max_seconds: u32,
        cancel: CancellationToken,
        on_level: LevelCallback,
    ) -> AppResult<CapturedAudio> {
        let host = cpal::default_host();
        let target_name = input_device_id.and_then(|id| id.strip_prefix("in:").or(Some(id)));
        let device = if let Some(name) = target_name {
            host.input_devices()
                .ok()
                .and_then(|mut it| {
                    it.find(|d| d.description().ok().is_some_and(|desc| desc.name() == name))
                })
                .or_else(|| host.default_input_device())
        } else {
            host.default_input_device()
        }
        .ok_or_else(|| {
            AppError::permission_denied(
                "No macOS microphone device available. Check System Settings → Privacy & Security → Microphone.",
            )
        })?;

        let config = device.default_input_config().map_err(|e| {
            AppError::permission_denied(format!(
                "Could not open microphone input config (verify Microphone TCC permission): {e}"
            ))
        })?;
        let sample_rate = config.sample_rate();
        let channels = config.channels() as usize;

        let captured = Arc::new(Mutex::new(Vec::<f32>::new()));
        let captured_cb = captured.clone();
        let vad = Arc::new(Mutex::new(
            vad_threshold.map(|t| EnergyVad::new(t, 1100, 180)),
        ));
        let vad_cb = vad.clone();
        let cancel_cb = cancel.clone();
        let last_emit = Arc::new(Mutex::new(Instant::now() - Duration::from_millis(50)));
        let last_emit_cb = last_emit.clone();

        let process_mono = move |mono: Vec<f32>| {
            if cancel_cb.is_cancelled() || mono.is_empty() {
                return;
            }
            if let Ok(mut buf) = captured_cb.lock() {
                buf.extend_from_slice(&mono);
            }
            let analysis = analyze_pcm_frame(&mono, sample_rate as f32);
            let frame_ms = ((mono.len() as f32 / sample_rate as f32) * 1000.0).round() as u32;
            let mut pill_state = if analysis.rms > 0.03 {
                VoicePillState::Speaking
            } else {
                VoicePillState::Listening
            };

            if let Ok(mut guard) = vad_cb.lock()
                && let Some(ref mut v) = *guard
            {
                let tr = v.push_frame(analysis.rms, frame_ms.max(1));
                if v.is_speaking() {
                    pill_state = VoicePillState::Speaking;
                }
                if tr == VadTransition::SpeechEnded {
                    cancel_cb.cancel();
                }
            }

            if let Ok(mut t) = last_emit_cb.lock()
                && t.elapsed() >= Duration::from_millis(33)
            {
                *t = Instant::now();
                on_level(VoiceLevelFrame {
                    state: pill_state,
                    source: "mic".to_owned(),
                    rms: analysis.rms,
                    peak: analysis.peak,
                    bands: analysis.bands,
                    partial_transcript: None,
                    error_message: None,
                });
            }
        };

        let err_fn = |err| {
            tracing::warn!(error = %err, "CoreAudio input stream error");
        };

        let stream = match config.sample_format() {
            cpal::SampleFormat::F32 => {
                let f = process_mono;
                device.build_input_stream(
                    config.into(),
                    move |data: &[f32], _| {
                        let mono: Vec<f32> = data
                            .chunks(channels.max(1))
                            .map(|c| c.iter().copied().sum::<f32>() / c.len().max(1) as f32)
                            .collect();
                        f(mono);
                    },
                    err_fn,
                    None,
                )
            }
            cpal::SampleFormat::I16 => {
                let f = process_mono;
                device.build_input_stream(
                    config.into(),
                    move |data: &[i16], _| {
                        let mono: Vec<f32> = data
                            .chunks(channels.max(1))
                            .map(|c| {
                                c.iter().map(|&s| s as f32 / i16::MAX as f32).sum::<f32>()
                                    / c.len().max(1) as f32
                            })
                            .collect();
                        f(mono);
                    },
                    err_fn,
                    None,
                )
            }
            cpal::SampleFormat::U16 => {
                let f = process_mono;
                device.build_input_stream(
                    config.into(),
                    move |data: &[u16], _| {
                        let mono: Vec<f32> = data
                            .chunks(channels.max(1))
                            .map(|c| {
                                c.iter()
                                    .map(|&s| (s as f32 / u16::MAX as f32) * 2.0 - 1.0)
                                    .sum::<f32>()
                                    / c.len().max(1) as f32
                            })
                            .collect();
                        f(mono);
                    },
                    err_fn,
                    None,
                )
            }
            other => {
                return Err(AppError::unsupported_platform(format!(
                    "Unsupported CoreAudio input sample format: {other:?}"
                )));
            }
        }
        .map_err(|e| {
            AppError::permission_denied(format!("Failed to start CoreAudio input: {e}"))
        })?;

        stream.play().map_err(|e| {
            AppError::internal(format!("Failed to activate microphone stream: {e}"))
        })?;

        let deadline = Instant::now() + Duration::from_secs(max_seconds.clamp(1, 180) as u64);
        while !cancel.is_cancelled() && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(25));
        }
        drop(stream);

        let samples = captured.lock().map(|b| b.clone()).unwrap_or_default();
        Ok(CapturedAudio {
            samples,
            sample_rate,
        })
    }

    fn speak_system_tts(
        &self,
        text: &str,
        voice_id: Option<&str>,
        speed: f32,
        volume: f32,
        output_device_id: Option<&str>,
        cancel: CancellationToken,
        on_level: LevelCallback,
    ) -> AppResult<()> {
        let trimmed = text.trim();
        if trimmed.is_empty() {
            return Ok(());
        }
        let chosen_voice = match voice_id.map(str::trim).filter(|s| !s.is_empty()) {
            Some(v) => Some(v.to_owned()),
            None => self
                .list_system_voices()
                .ok()
                .and_then(|vs| select_default_feminine_voice(&vs).map(|v| v.voice_id.clone())),
        };

        let tmp_wav = std::env::temp_dir().join(format!("juno_tts_{}.wav", uuid::Uuid::now_v7()));
        let rate_wpm = (175.0 * speed.clamp(0.5, 2.0)).round() as u32;
        let mut cmd = Command::new("say");
        if let Some(ref v) = chosen_voice {
            cmd.args(["-v", v]);
        }
        cmd.args([
            "-r",
            &rate_wpm.to_string(),
            "--data-format=LEI16@22050",
            "-o",
            tmp_wav.to_string_lossy().as_ref(),
            trimmed,
        ]);
        let status = cmd
            .status()
            .map_err(|e| AppError::internal(format!("macOS `say` synthesis failed: {e}")))?;
        if !status.success() {
            let _ = std::fs::remove_file(&tmp_wav);
            return Err(AppError::internal(
                "macOS speech synthesis returned non-zero status",
            ));
        }

        let wav_bytes = std::fs::read(&tmp_wav);
        let _ = std::fs::remove_file(&tmp_wav);
        let bytes = wav_bytes?;
        self.play_wav_bytes(&bytes, volume, output_device_id, cancel, on_level)
    }

    fn play_wav_bytes(
        &self,
        wav_bytes: &[u8],
        volume: f32,
        output_device_id: Option<&str>,
        cancel: CancellationToken,
        on_level: LevelCallback,
    ) -> AppResult<()> {
        let mut reader = hound::WavReader::new(Cursor::new(wav_bytes))
            .map_err(|e| AppError::validation(format!("Invalid WAV audio stream: {e}")))?;
        let spec = reader.spec();
        let src_rate = spec.sample_rate;
        let src_channels = spec.channels as usize;

        let raw_mono: Vec<f32> = match spec.sample_format {
            hound::SampleFormat::Int => {
                let max_val =
                    ((1i64 << (spec.bits_per_sample.saturating_sub(1))) - 1).max(1) as f32;
                let samples: Vec<f32> = reader
                    .samples::<i32>()
                    .filter_map(Result::ok)
                    .map(|s| s as f32 / max_val)
                    .collect();
                samples
                    .chunks(src_channels.max(1))
                    .map(|c| c.iter().copied().sum::<f32>() / c.len().max(1) as f32)
                    .collect()
            }
            hound::SampleFormat::Float => {
                let samples: Vec<f32> = reader.samples::<f32>().filter_map(Result::ok).collect();
                samples
                    .chunks(src_channels.max(1))
                    .map(|c| c.iter().copied().sum::<f32>() / c.len().max(1) as f32)
                    .collect()
            }
        };

        if raw_mono.is_empty() {
            return Ok(());
        }

        let host = cpal::default_host();
        let target_name = output_device_id.and_then(|id| id.strip_prefix("out:").or(Some(id)));
        let device = if let Some(name) = target_name {
            host.output_devices()
                .ok()
                .and_then(|mut it| {
                    it.find(|d| d.description().ok().is_some_and(|desc| desc.name() == name))
                })
                .or_else(|| host.default_output_device())
        } else {
            host.default_output_device()
        }
        .ok_or_else(|| AppError::internal("No macOS audio output device available"))?;

        let out_cfg = device
            .default_output_config()
            .map_err(|e| AppError::internal(format!("Could not open audio output config: {e}")))?;
        let out_rate = out_cfg.sample_rate();
        let out_channels = out_cfg.channels() as usize;

        // Simple linear resampler from WAV rate to CoreAudio output rate.
        let resampled = resample_mono(&raw_mono, src_rate, out_rate);
        let vol = volume.clamp(0.0, 1.0);
        let shared = Arc::new(resampled);
        let cursor = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let done_flag = Arc::new(std::sync::atomic::AtomicBool::new(false));

        let shared_cb = shared.clone();
        let cursor_cb = cursor.clone();
        let done_cb = done_flag.clone();
        let cancel_cb = cancel.clone();

        let err_fn = |err| {
            tracing::warn!(error = %err, "CoreAudio output stream error");
        };

        let stream = match out_cfg.sample_format() {
            cpal::SampleFormat::F32 => device.build_output_stream(
                out_cfg.into(),
                move |data: &mut [f32], _| {
                    let mut pos = cursor_cb.load(std::sync::atomic::Ordering::Relaxed);
                    for frame in data.chunks_mut(out_channels.max(1)) {
                        if cancel_cb.is_cancelled() || pos >= shared_cb.len() {
                            for s in frame.iter_mut() {
                                *s = 0.0;
                            }
                            done_cb.store(true, std::sync::atomic::Ordering::Release);
                        } else {
                            let sample = shared_cb[pos] * vol;
                            for s in frame.iter_mut() {
                                *s = sample;
                            }
                            pos += 1;
                        }
                    }
                    cursor_cb.store(pos, std::sync::atomic::Ordering::Relaxed);
                },
                err_fn,
                None,
            ),
            cpal::SampleFormat::I16 => device.build_output_stream(
                out_cfg.into(),
                move |data: &mut [i16], _| {
                    let mut pos = cursor_cb.load(std::sync::atomic::Ordering::Relaxed);
                    for frame in data.chunks_mut(out_channels.max(1)) {
                        if cancel_cb.is_cancelled() || pos >= shared_cb.len() {
                            for s in frame.iter_mut() {
                                *s = 0;
                            }
                            done_cb.store(true, std::sync::atomic::Ordering::Release);
                        } else {
                            let sample =
                                ((shared_cb[pos] * vol).clamp(-1.0, 1.0) * i16::MAX as f32) as i16;
                            for s in frame.iter_mut() {
                                *s = sample;
                            }
                            pos += 1;
                        }
                    }
                    cursor_cb.store(pos, std::sync::atomic::Ordering::Relaxed);
                },
                err_fn,
                None,
            ),
            other => {
                return Err(AppError::unsupported_platform(format!(
                    "Unsupported CoreAudio output sample format: {other:?}"
                )));
            }
        }
        .map_err(|e| AppError::internal(format!("Failed to start CoreAudio output: {e}")))?;

        stream
            .play()
            .map_err(|e| AppError::internal(format!("Failed to play TTS audio: {e}")))?;

        // Emit real 10-band playback amplitude frames synchronized to the live playback cursor.
        let window_len = ((out_rate as usize) / 30).clamp(256, 1024);
        while !cancel.is_cancelled() && !done_flag.load(std::sync::atomic::Ordering::Acquire) {
            let pos = cursor.load(std::sync::atomic::Ordering::Relaxed);
            let start = pos.saturating_sub(window_len);
            let end = pos.min(shared.len());
            if end > start {
                let analysis = analyze_pcm_frame(&shared[start..end], out_rate as f32);
                on_level(VoiceLevelFrame {
                    state: VoicePillState::Responding,
                    source: "tts".to_owned(),
                    rms: analysis.rms,
                    peak: analysis.peak,
                    bands: analysis.bands,
                    partial_transcript: None,
                    error_message: None,
                });
            }
            std::thread::sleep(Duration::from_millis(33));
        }

        drop(stream);
        on_level(VoiceLevelFrame::idle());
        Ok(())
    }

    fn request_input_monitoring_permission(&self) -> AppResult<bool> {
        Ok(unsafe { CGRequestListenEventAccess() })
    }
}

fn resample_mono(input: &[f32], src_rate: u32, dst_rate: u32) -> Vec<f32> {
    if src_rate == dst_rate || src_rate == 0 || dst_rate == 0 || input.is_empty() {
        return input.to_vec();
    }
    let ratio = src_rate as f64 / dst_rate as f64;
    let out_len = ((input.len() as f64) / ratio).round().max(1.0) as usize;
    let mut out = Vec::with_capacity(out_len);
    for i in 0..out_len {
        let src_pos = i as f64 * ratio;
        let idx = (src_pos.floor() as usize).min(input.len() - 1);
        let next = (idx + 1).min(input.len() - 1);
        let frac = (src_pos - idx as f64) as f32;
        out.push(input[idx] * (1.0 - frac) + input[next] * frac);
    }
    out
}
