use crate::platform::voice::{
    CapturedAudio, LevelCallback, PttEnabledPredicate, PttEventCallback, PttHardwareEvent,
    VoiceHardware,
};
use block2::RcBlock;
use core_foundation::base::{CFType, TCFType};
use core_foundation::boolean::CFBoolean;
use core_foundation::dictionary::{CFDictionary, CFDictionaryRef};
use core_foundation::string::CFString;
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use juno_core::error::{AppError, AppResult};
use juno_core::voice::{
    AudioDeviceInfo, EnergyVad, TtsEngineKind, VadTransition, VoiceDescriptor, VoiceLevelFrame,
    VoicePillState, analyze_pcm_frame, select_default_feminine_voice,
};
use objc2::msg_send;
use objc2::runtime::{AnyClass, AnyObject};
use std::ffi::c_void;
use std::io::Cursor;
use std::process::Command;
use std::ptr::NonNull;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};
use tokio_util::sync::CancellationToken;

type CGEventTapProxy = *mut c_void;
type CGEventRef = *mut c_void;
type CFMachPortRef = *mut c_void;
type CFRunLoopSourceRef = *mut c_void;
type CFRunLoopRef = *mut c_void;
type CFStringRef = *const c_void;
type CFNotificationCenterRef = *mut c_void;

type CGEventTapCallBack =
    unsafe extern "C" fn(CGEventTapProxy, u32, CGEventRef, *mut c_void) -> CGEventRef;

const K_CG_HID_EVENT_TAP: u32 = 0;
const K_CG_HEAD_INSERT_EVENT_TAP: u32 = 0;
const K_CG_EVENT_TAP_OPTION_DEFAULT: u32 = 0;

const K_CG_EVENT_KEY_DOWN: u32 = 10;
const K_CG_EVENT_FLAGS_CHANGED: u32 = 12;
const K_CG_EVENT_TAP_DISABLED_BY_TIMEOUT: u32 = 0xFFFF_FFFE;
const K_CG_EVENT_TAP_DISABLED_BY_USER_INPUT: u32 = 0xFFFF_FFFF;

const NS_EVENT_TYPE_KEY_DOWN: usize = 10;
const NS_EVENT_TYPE_FLAGS_CHANGED: usize = 12;
const NS_EVENT_MASK_KEY_DOWN: u64 = 1u64 << 10;
const NS_EVENT_MASK_FLAGS_CHANGED: u64 = 1u64 << 12;

const K_CG_EVENT_FLAG_MASK_SECONDARY_FN: u64 = 0x0080_0000;
const K_CG_EVENT_FLAG_MASK_NUMERIC_PAD: u64 = 0x0020_0000; // Set on Arrow keys
const K_CG_EVENT_FLAG_MASK_OTHER_MODS: u64 = 0x001E_0000; // Shift | Ctrl | Opt | Cmd
const K_CG_EVENT_SOURCE_STATE_HID_SYSTEM: i32 = 1;
const K_CG_KEYBOARD_EVENT_KEYCODE: u32 = 9;

const KEYCODE_FN: i64 = 63;
const KEYCODE_GLOBE: i64 = 179;
const KEYCODE_ESCAPE: i64 = 53;

#[link(name = "Speech", kind = "framework")]
unsafe extern "C" {}

#[link(name = "ApplicationServices", kind = "framework")]
unsafe extern "C" {
    fn AXIsProcessTrusted() -> bool;
    fn AXIsProcessTrustedWithOptions(options: CFDictionaryRef) -> bool;
}

#[link(name = "CoreGraphics", kind = "framework")]
unsafe extern "C" {
    fn CGRequestListenEventAccess() -> bool;
    fn CGEventSourceFlagsState(state_id: i32) -> u64;
    fn CGEventSourceKeyState(state_id: i32, key: u16) -> bool;
    fn CGEventTapCreate(
        tap: u32,
        place: u32,
        options: u32,
        events_of_interest: u64,
        callback: CGEventTapCallBack,
        user_info: *mut c_void,
    ) -> CFMachPortRef;
    fn CGEventTapEnable(tap: CFMachPortRef, enable: bool);
    fn CGEventGetFlags(event: CGEventRef) -> u64;
    fn CGEventGetIntegerValueField(event: CGEventRef, field: u32) -> i64;
}

#[link(name = "CoreFoundation", kind = "framework")]
unsafe extern "C" {
    static kCFRunLoopCommonModes: CFStringRef;
    fn CFMachPortCreateRunLoopSource(
        allocator: *const c_void,
        port: CFMachPortRef,
        order: isize,
    ) -> CFRunLoopSourceRef;
    fn CFRunLoopGetCurrent() -> CFRunLoopRef;
    fn CFRunLoopAddSource(rl: CFRunLoopRef, source: CFRunLoopSourceRef, mode: CFStringRef);
    fn CFRunLoopRun();
    fn CFNotificationCenterGetDistributedCenter() -> CFNotificationCenterRef;
    fn CFNotificationCenterPostNotification(
        center: CFNotificationCenterRef,
        name: CFStringRef,
        object: *const c_void,
        user_info: CFDictionaryRef,
        deliver_immediately: bool,
    );
}

/// Thread-safe deduplicated Fn/Globe state shared between `NSEvent` monitors (which work
/// immediately with zero TCC permissions) and the active `kCGHIDEventTap` (which swallows Fn
/// at the HID layer once Accessibility is granted).
struct FnSharedState {
    fn_is_down: AtomicBool,
    should_intercept: PttEnabledPredicate,
    on_event: PttEventCallback,
}

impl FnSharedState {
    fn handle_flags_transition(&self, keycode: i64, flags: u64) -> bool {
        let is_fn_key = keycode == KEYCODE_FN || keycode == KEYCODE_GLOBE;
        let other_mods = (flags & K_CG_EVENT_FLAG_MASK_OTHER_MODS) != 0;
        let fn_flag_set = (flags & K_CG_EVENT_FLAG_MASK_SECONDARY_FN) != 0;
        let was_down = self.fn_is_down.load(Ordering::Acquire);
        let fn_transition = fn_flag_set != was_down;

        if !other_mods && (is_fn_key || fn_transition) {
            if (self.should_intercept)() {
                if fn_flag_set && !was_down && !self.fn_is_down.swap(true, Ordering::AcqRel) {
                    (self.on_event)(PttHardwareEvent::FnDown);
                } else if !fn_flag_set && was_down && self.fn_is_down.swap(false, Ordering::AcqRel)
                {
                    (self.on_event)(PttHardwareEvent::FnUp);
                }
                return true;
            } else if self.fn_is_down.swap(false, Ordering::AcqRel) {
                (self.on_event)(PttHardwareEvent::FnUp);
            }
        }
        false
    }

    fn handle_escape(&self) {
        (self.on_event)(PttHardwareEvent::EscapeCancel);
    }
}

struct FnTapContext {
    tap: CFMachPortRef,
    shared: Arc<FnSharedState>,
}

unsafe extern "C" fn fn_event_tap_callback(
    _proxy: CGEventTapProxy,
    event_type: u32,
    event: CGEventRef,
    user_info: *mut c_void,
) -> CGEventRef {
    if user_info.is_null() {
        return event;
    }
    let ctx = unsafe { &*(user_info as *const FnTapContext) };

    if event_type == K_CG_EVENT_TAP_DISABLED_BY_TIMEOUT
        || event_type == K_CG_EVENT_TAP_DISABLED_BY_USER_INPUT
    {
        if !ctx.tap.is_null() {
            unsafe { CGEventTapEnable(ctx.tap, true) };
        }
        return event;
    }

    if event.is_null() {
        return event;
    }

    if event_type == K_CG_EVENT_KEY_DOWN {
        let keycode = unsafe { CGEventGetIntegerValueField(event, K_CG_KEYBOARD_EVENT_KEYCODE) };
        if keycode == KEYCODE_ESCAPE {
            ctx.shared.handle_escape();
        }
        return event;
    }

    if event_type == K_CG_EVENT_FLAGS_CHANGED {
        let keycode = unsafe { CGEventGetIntegerValueField(event, K_CG_KEYBOARD_EVENT_KEYCODE) };
        let flags = unsafe { CGEventGetFlags(event) };
        if ctx.shared.handle_flags_transition(keycode, flags) {
            // Swallow bare Fn/Globe at the HID layer before WindowServer/HIToolbox opens Emojis.
            return std::ptr::null_mut();
        }
    }

    event
}

fn install_nsevent_fn_monitors(shared: Arc<FnSharedState>) {
    let Some(ns_event_cls) = AnyClass::get(c"NSEvent") else {
        tracing::warn!("NSEvent class unavailable; skipping AppKit Fn monitor");
        return;
    };

    let shared_global = shared.clone();
    let global_block = RcBlock::new(move |ev: NonNull<AnyObject>| unsafe {
        let ev_ref = ev.as_ref();
        let ev_type: usize = msg_send![ev_ref, type];
        if ev_type == NS_EVENT_TYPE_FLAGS_CHANGED {
            let key_code: u16 = msg_send![ev_ref, keyCode];
            let mod_flags: usize = msg_send![ev_ref, modifierFlags];
            let _ = shared_global.handle_flags_transition(key_code as i64, mod_flags as u64);
        }
    });

    let shared_local = shared;
    let local_block = RcBlock::new(move |ev: NonNull<AnyObject>| -> *mut AnyObject {
        unsafe {
            let ev_ref = ev.as_ref();
            let ev_type: usize = msg_send![ev_ref, type];
            if ev_type == NS_EVENT_TYPE_KEY_DOWN {
                let key_code: u16 = msg_send![ev_ref, keyCode];
                if key_code as i64 == KEYCODE_ESCAPE {
                    shared_local.handle_escape();
                }
            } else if ev_type == NS_EVENT_TYPE_FLAGS_CHANGED {
                let key_code: u16 = msg_send![ev_ref, keyCode];
                let mod_flags: usize = msg_send![ev_ref, modifierFlags];
                if shared_local.handle_flags_transition(key_code as i64, mod_flags as u64) {
                    return std::ptr::null_mut();
                }
            }
            ev.as_ptr()
        }
    });

    unsafe {
        let _global_mon: *mut AnyObject = msg_send![
            ns_event_cls,
            addGlobalMonitorForEventsMatchingMask: NS_EVENT_MASK_FLAGS_CHANGED,
            handler: &*global_block
        ];
        let local_mask = NS_EVENT_MASK_FLAGS_CHANGED | NS_EVENT_MASK_KEY_DOWN;
        let _local_mon: *mut AnyObject = msg_send![
            ns_event_cls,
            addLocalMonitorForEventsMatchingMask: local_mask,
            handler: &*local_block
        ];
    }

    // Keep RcBlocks alive for the lifetime of the application.
    std::mem::forget(global_block);
    std::mem::forget(local_block);
    tracing::info!("macOS AppKit NSEvent global+local Fn/Globe monitors installed");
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
            vad_threshold.map(|t| (EnergyVad::new(t.max(0.085), 850, 160), 0.025f32)),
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
            let mut pill_state = if analysis.rms > 0.055 {
                VoicePillState::Speaking
            } else {
                VoicePillState::Listening
            };

            if let Ok(mut guard) = vad_cb.lock()
                && let Some((ref mut v, ref mut noise_floor)) = *guard
            {
                if !v.is_speaking() {
                    *noise_floor =
                        (*noise_floor * 0.92 + analysis.rms.min(0.18) * 0.08).clamp(0.01, 0.18);
                } else if analysis.rms < *noise_floor {
                    *noise_floor = (*noise_floor * 0.95 + analysis.rms * 0.05).clamp(0.01, 0.18);
                }
                let base_t = vad_threshold.unwrap_or(0.085).max(0.075);
                let adaptive_t = (*noise_floor * 2.1 + 0.035).max(base_t).min(0.35);
                v.set_threshold(adaptive_t);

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
        // 1. Trigger native macOS Microphone TCC permission dialog by briefly opening default input stream.
        let host = cpal::default_host();
        if let Some(device) = host.default_input_device()
            && let Ok(cfg) = device.default_input_config()
        {
            let stream_opt = match cfg.sample_format() {
                cpal::SampleFormat::F32 => device
                    .build_input_stream(cfg.into(), |_: &[f32], _| {}, |_| {}, None)
                    .ok(),
                cpal::SampleFormat::I16 => device
                    .build_input_stream(cfg.into(), |_: &[i16], _| {}, |_| {}, None)
                    .ok(),
                cpal::SampleFormat::U16 => device
                    .build_input_stream(cfg.into(), |_: &[u16], _| {}, |_| {}, None)
                    .ok(),
                _ => None,
            };
            if let Some(stream) = stream_opt {
                let _ = stream.play();
                std::thread::sleep(Duration::from_millis(60));
                drop(stream);
            }
        }

        // 2. Prompt for macOS Accessibility trust so active kCGHIDEventTap can swallow bare Fn/Globe.
        let ax_trusted = unsafe {
            let prompt_key = CFString::new("AXTrustedCheckOptionPrompt");
            let prompt_val: CFType = CFBoolean::true_value().as_CFType();
            let opts = CFDictionary::from_CFType_pairs(&[(prompt_key, prompt_val)]);
            AXIsProcessTrustedWithOptions(opts.as_concrete_TypeRef())
        };

        // 3. Prompt for Input Monitoring.
        let input_mon = unsafe { CGRequestListenEventAccess() };
        // 4. Request macOS Speech Recognition authorization so built-in SFSpeechRecognizer works offline/free.
        let _ = request_apple_speech_auth();
        Ok(ax_trusted && input_mon)
    }

    fn set_globe_emoji_suppressed(&self, suppressed: bool) -> AppResult<()> {
        if suppressed {
            let _ = Command::new("defaults")
                .args([
                    "write",
                    "com.apple.HIToolbox",
                    "AppleFnUsageType",
                    "-int",
                    "0",
                ])
                .status();
            unsafe {
                let center = CFNotificationCenterGetDistributedCenter();
                if !center.is_null() {
                    let notif = CFString::new("AppleKeyboardPreferencesChangedNotification");
                    CFNotificationCenterPostNotification(
                        center,
                        notif.as_concrete_TypeRef() as CFStringRef,
                        std::ptr::null(),
                        std::ptr::null(),
                        true,
                    );
                }
            }
        }
        Ok(())
    }

    fn transcribe_wav_apple_speech(
        &self,
        wav_bytes: &[u8],
        language: Option<&str>,
    ) -> AppResult<String> {
        transcribe_wav_via_sfspeech(wav_bytes, language)
    }

    fn start_fn_ptt_listener(
        &self,
        should_intercept: PttEnabledPredicate,
        on_event: PttEventCallback,
    ) {
        let shared = Arc::new(FnSharedState {
            fn_is_down: AtomicBool::new(false),
            should_intercept,
            on_event,
        });

        // 1. Install AppKit NSEvent global + local FlagsChanged monitors on the main thread.
        install_nsevent_fn_monitors(shared.clone());

        // 2. Guaranteed Zero-TCC 60Hz HID modifier state poller (`CGEventSourceFlagsState`).
        //    Works 100% globally across all apps AND inside WKWebView with ZERO Accessibility or
        //    Input Monitoring permissions required — even on freshly built ad-hoc signed `.app`s!
        let shared_poll = shared.clone();
        std::thread::Builder::new()
            .name("juno-macos-fn-hid-poller".to_owned())
            .spawn(move || {
                let mut esc_was_down = false;
                loop {
                    std::thread::sleep(Duration::from_millis(16));
                    let flags =
                        unsafe { CGEventSourceFlagsState(K_CG_EVENT_SOURCE_STATE_HID_SYSTEM) };
                    let other_mods = (flags
                        & (K_CG_EVENT_FLAG_MASK_OTHER_MODS | K_CG_EVENT_FLAG_MASK_NUMERIC_PAD))
                        != 0;
                    let fn_flag_set = (flags & K_CG_EVENT_FLAG_MASK_SECONDARY_FN) != 0;

                    // Exclude F1-F20 and Home/End/PageUp/PageDown/ForwardDelete (keycodes 96..=126),
                    // which also set SecondaryFn in HID flags when pressed.
                    let non_fn_special_key = if fn_flag_set {
                        (96u16..=126u16).any(|k| unsafe {
                            CGEventSourceKeyState(K_CG_EVENT_SOURCE_STATE_HID_SYSTEM, k)
                        })
                    } else {
                        false
                    };

                    if !other_mods && !non_fn_special_key {
                        let clean_flags = if fn_flag_set {
                            K_CG_EVENT_FLAG_MASK_SECONDARY_FN
                        } else {
                            0
                        };
                        let _ = shared_poll.handle_flags_transition(KEYCODE_FN, clean_flags);
                    } else if shared_poll.fn_is_down.load(Ordering::Acquire) && !fn_flag_set {
                        let _ = shared_poll.handle_flags_transition(KEYCODE_FN, 0);
                    }

                    let esc_down = unsafe {
                        CGEventSourceKeyState(
                            K_CG_EVENT_SOURCE_STATE_HID_SYSTEM,
                            KEYCODE_ESCAPE as u16,
                        )
                    };
                    if esc_down && !esc_was_down {
                        shared_poll.handle_escape();
                    }
                    esc_was_down = esc_down;
                }
            })
            .ok();

        // 3. Background active HID event tap (kCGHIDEventTap = 0): waits until Accessibility is granted
        //    (NEVER attaches a dead ListenOnly tap!) and once granted, swallows bare Fn/Globe at the HID
        //    layer before WindowServer/HIToolbox can trigger the Emoji picker.
        std::thread::Builder::new()
            .name("juno-macos-fn-hid-tap".to_owned())
            .spawn(move || {
                let mask: u64 = (1u64 << K_CG_EVENT_KEY_DOWN) | (1u64 << K_CG_EVENT_FLAGS_CHANGED);
                loop {
                    if !unsafe { AXIsProcessTrusted() } {
                        std::thread::sleep(Duration::from_secs(2));
                        continue;
                    }

                    let ctx = Box::new(FnTapContext {
                        tap: std::ptr::null_mut(),
                        shared: shared.clone(),
                    });
                    let ctx_ptr = Box::into_raw(ctx);

                    let tap = unsafe {
                        CGEventTapCreate(
                            K_CG_HID_EVENT_TAP,
                            K_CG_HEAD_INSERT_EVENT_TAP,
                            K_CG_EVENT_TAP_OPTION_DEFAULT,
                            mask,
                            fn_event_tap_callback,
                            ctx_ptr as *mut c_void,
                        )
                    };

                    if tap.is_null() {
                        unsafe {
                            drop(Box::from_raw(ctx_ptr));
                        }
                        std::thread::sleep(Duration::from_secs(2));
                        continue;
                    }

                    unsafe {
                        (*ctx_ptr).tap = tap;
                        let source = CFMachPortCreateRunLoopSource(std::ptr::null(), tap, 0);
                        if !source.is_null() {
                            let run_loop = CFRunLoopGetCurrent();
                            CFRunLoopAddSource(run_loop, source, kCFRunLoopCommonModes);
                            CGEventTapEnable(tap, true);
                            tracing::info!(
                                active_intercept = true,
                                "macOS active kCGHIDEventTap Fn/Globe interceptor attached"
                            );
                            CFRunLoopRun();
                        }
                        drop(Box::from_raw(ctx_ptr));
                    }
                    std::thread::sleep(Duration::from_secs(2));
                }
            })
            .ok();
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

fn request_apple_speech_auth() -> isize {
    let Some(sf_cls) = AnyClass::get(c"SFSpeechRecognizer") else {
        return -1;
    };
    let status: isize = unsafe { msg_send![sf_cls, authorizationStatus] };
    if status != 0 {
        return status;
    }
    let pair = Arc::new((Mutex::new(None::<isize>), Condvar::new()));
    let pair_cb = pair.clone();
    let block = RcBlock::new(move |st: isize| {
        let (lock, cvar) = &*pair_cb;
        if let Ok(mut guard) = lock.lock() {
            *guard = Some(st);
            cvar.notify_all();
        }
    });
    unsafe {
        let _: () = msg_send![sf_cls, requestAuthorization: &*block];
    }
    let (lock, cvar) = &*pair;
    if let Ok(guard) = lock.lock()
        && let Ok((res, _)) =
            cvar.wait_timeout_while(guard, Duration::from_secs(15), |g| g.is_none())
    {
        return res.unwrap_or(0);
    }
    0
}

unsafe fn nsstring_to_rust(ns_str: *mut AnyObject) -> String {
    if ns_str.is_null() {
        return String::new();
    }
    let c_ptr: *const std::ffi::c_char = unsafe { msg_send![ns_str, UTF8String] };
    if c_ptr.is_null() {
        return String::new();
    }
    unsafe { std::ffi::CStr::from_ptr(c_ptr) }
        .to_string_lossy()
        .into_owned()
}

fn transcribe_wav_via_sfspeech(wav_bytes: &[u8], language: Option<&str>) -> AppResult<String> {
    let auth = request_apple_speech_auth();
    // 3 == SFSpeechRecognizerAuthorizationStatusAuthorized
    if auth != 3 {
        return Err(AppError::permission_denied(
            "macOS Speech Recognition permission is required for built-in voice transcription. Enable Juno in System Settings → Privacy & Security → Speech Recognition (or configure an OpenAI/Whisper STT endpoint in Settings → Voice).",
        ));
    }

    let Some(sf_cls) = AnyClass::get(c"SFSpeechRecognizer") else {
        return Err(AppError::unsupported_platform(
            "Speech.framework is unavailable on this macOS host.",
        ));
    };
    let Some(req_cls) = AnyClass::get(c"SFSpeechURLRecognitionRequest") else {
        return Err(AppError::unsupported_platform(
            "SFSpeechURLRecognitionRequest is unavailable on this macOS host.",
        ));
    };
    let Some(ns_str_cls) = AnyClass::get(c"NSString") else {
        return Err(AppError::internal("NSString class unavailable"));
    };
    let Some(ns_url_cls) = AnyClass::get(c"NSURL") else {
        return Err(AppError::internal("NSURL class unavailable"));
    };

    let tmp_wav = std::env::temp_dir().join(format!("juno_stt_{}.wav", uuid::Uuid::now_v7()));
    std::fs::write(&tmp_wav, wav_bytes)?;

    let result = (|| -> AppResult<String> {
        let recognizer: *mut AnyObject = unsafe {
            let mut rec: *mut AnyObject = std::ptr::null_mut();
            if let Some(lang) = language
                .map(str::trim)
                .filter(|l| !l.is_empty() && *l != "auto")
                && let Ok(c_lang) = std::ffi::CString::new(lang)
                && let Some(locale_cls) = AnyClass::get(c"NSLocale")
            {
                let ns_lang: *mut AnyObject =
                    msg_send![ns_str_cls, stringWithUTF8String: c_lang.as_ptr()];
                if !ns_lang.is_null() {
                    let locale: *mut AnyObject =
                        msg_send![locale_cls, localeWithLocaleIdentifier: ns_lang];
                    if !locale.is_null() {
                        let alloced: *mut AnyObject = msg_send![sf_cls, alloc];
                        rec = msg_send![alloced, initWithLocale: locale];
                    }
                }
            }
            if rec.is_null() {
                rec = msg_send![sf_cls, new];
            }
            rec
        };

        if recognizer.is_null() {
            return Err(AppError::internal(
                "Could not initialize macOS SFSpeechRecognizer for the active locale.",
            ));
        }

        // Dispatch callbacks onto a background NSOperationQueue so blocking waits never deadlock main thread.
        if let Some(op_q_cls) = AnyClass::get(c"NSOperationQueue") {
            unsafe {
                let bg_q: *mut AnyObject = msg_send![op_q_cls, new];
                if !bg_q.is_null() {
                    let _: () = msg_send![recognizer, setQueue: bg_q];
                }
            }
        }

        let path_c = std::ffi::CString::new(tmp_wav.to_string_lossy().as_bytes())
            .map_err(|_| AppError::internal("Invalid temporary WAV path"))?;
        let req_obj: *mut AnyObject = unsafe {
            let ns_path: *mut AnyObject =
                msg_send![ns_str_cls, stringWithUTF8String: path_c.as_ptr()];
            let file_url: *mut AnyObject = msg_send![ns_url_cls, fileURLWithPath: ns_path];
            let alloced: *mut AnyObject = msg_send![req_cls, alloc];
            let r: *mut AnyObject = msg_send![alloced, initWithURL: file_url];
            if !r.is_null() {
                let _: () = msg_send![r, setShouldReportPartialResults: true];
            }
            r
        };
        if req_obj.is_null() {
            return Err(AppError::internal(
                "Failed to build SFSpeechURLRecognitionRequest",
            ));
        }

        struct SttWaitState {
            done: bool,
            best_text: String,
            err: Option<String>,
        }

        let shared = Arc::new((
            Mutex::new(SttWaitState {
                done: false,
                best_text: String::new(),
                err: None,
            }),
            Condvar::new(),
        ));
        let shared_cb = shared.clone();

        let handler = RcBlock::new(move |res_ptr: *mut AnyObject, err_ptr: *mut AnyObject| {
            let (lock, cvar) = &*shared_cb;
            let Ok(mut st) = lock.lock() else {
                return;
            };
            if !res_ptr.is_null() {
                unsafe {
                    let best: *mut AnyObject = msg_send![res_ptr, bestTranscription];
                    if !best.is_null() {
                        let formatted: *mut AnyObject = msg_send![best, formattedString];
                        let txt = nsstring_to_rust(formatted);
                        if !txt.trim().is_empty() {
                            st.best_text = txt;
                        }
                    }
                    let is_final: bool = msg_send![res_ptr, isFinal];
                    if is_final {
                        st.done = true;
                        cvar.notify_all();
                        return;
                    }
                }
            }
            if !err_ptr.is_null() {
                unsafe {
                    let desc: *mut AnyObject = msg_send![err_ptr, localizedDescription];
                    st.err = Some(nsstring_to_rust(desc));
                }
                st.done = true;
                cvar.notify_all();
            }
        });

        let task: *mut AnyObject = unsafe {
            msg_send![
                recognizer,
                recognitionTaskWithRequest: req_obj,
                resultHandler: &*handler
            ]
        };
        if task.is_null() {
            return Err(AppError::internal(
                "Failed to start macOS speech recognition task",
            ));
        }

        let (lock, cvar) = &*shared;
        let guard = lock
            .lock()
            .map_err(|_| AppError::internal("Speech recognition mutex poisoned"))?;
        let (final_state, _) = cvar
            .wait_timeout_while(guard, Duration::from_secs(20), |s| !s.done)
            .map_err(|_| AppError::internal("Speech recognition wait failed"))?;

        if !final_state.best_text.trim().is_empty() {
            return Ok(final_state.best_text.trim().to_owned());
        }
        if let Some(ref e) = final_state.err {
            // "No speech detected" returns empty cleanly instead of alarming error
            if e.to_ascii_lowercase().contains("no speech") {
                return Ok(String::new());
            }
            return Err(AppError::network(format!("macOS Speech Recognition: {e}")));
        }
        Ok(String::new())
    })();

    let _ = std::fs::remove_file(&tmp_wav);
    result
}
