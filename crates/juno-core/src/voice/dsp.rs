use std::f32::consts::PI;

/// Speech-focused logarithmic center frequencies (Hz) for the 10 Voice Pill wave bars.
pub const SPEECH_BAND_CENTERS_HZ: [f32; 10] = [
    110.0, 180.0, 290.0, 460.0, 720.0, 1100.0, 1700.0, 2600.0, 3900.0, 5800.0,
];

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AudioAnalysis {
    pub rms: f32,
    pub peak: f32,
    pub bands: [f32; 10],
}

/// Computes genuine RMS, peak amplitude, and 10 Goertzel frequency-band energies from real PCM samples.
/// Returns exact zeros for silence — never adds artificial noise or random wobble.
pub fn analyze_pcm_frame(samples: &[f32], sample_rate_hz: f32) -> AudioAnalysis {
    if samples.is_empty() || sample_rate_hz <= 0.0 {
        return AudioAnalysis {
            rms: 0.0,
            peak: 0.0,
            bands: [0.0; 10],
        };
    }

    let mut sum_sq = 0.0f64;
    let mut peak = 0.0f32;
    for &s in samples {
        if s.is_finite() {
            let a = s.abs();
            if a > peak {
                peak = a;
            }
            sum_sq += (s as f64) * (s as f64);
        }
    }
    let rms = (sum_sq / samples.len() as f64).sqrt() as f32;
    if rms < 1e-5 {
        return AudioAnalysis {
            rms: 0.0,
            peak: 0.0,
            bands: [0.0; 10],
        };
    }

    // Apply a Hann window and evaluate Goertzel magnitude at each of the 10 speech bands.
    let n = samples.len().min(1024);
    let slice = &samples[samples.len() - n..];
    let nyquist = sample_rate_hz * 0.5;
    let mut bands = [0.0f32; 10];
    let norm = (n as f32 * 0.5).max(1.0);

    for (idx, &freq) in SPEECH_BAND_CENTERS_HZ.iter().enumerate() {
        if freq >= nyquist {
            bands[idx] = 0.0;
            continue;
        }
        let omega = 2.0 * PI * freq / sample_rate_hz;
        let coeff = 2.0 * omega.cos();
        let mut s_prev = 0.0f32;
        let mut s_prev2 = 0.0f32;
        for (i, &raw) in slice.iter().enumerate() {
            let sample = if raw.is_finite() { raw } else { 0.0 };
            let window =
                0.5 * (1.0 - (2.0 * PI * i as f32 / (n.saturating_sub(1).max(1)) as f32).cos());
            let s = sample * window + coeff * s_prev - s_prev2;
            s_prev2 = s_prev;
            s_prev = s;
        }
        let power = (s_prev2 * s_prev2 + s_prev * s_prev - coeff * s_prev * s_prev2).max(0.0);
        let mag = power.sqrt() / norm;
        // Soft perceptually scaled normalization into [0.0, 1.0].
        bands[idx] = (mag * 3.8).clamp(0.0, 1.0);
    }

    AudioAnalysis {
        rms: (rms * 2.5).clamp(0.0, 1.0),
        peak: peak.clamp(0.0, 1.0),
        bands,
    }
}

/// Deterministic real-energy Voice Activity Detector (VAD) with end-of-speech hangover.
#[derive(Debug, Clone)]
pub struct EnergyVad {
    threshold: f32,
    speech_active: bool,
    silent_ms: u32,
    speech_ms: u32,
    end_silence_ms: u32,
    min_speech_ms: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VadTransition {
    None,
    SpeechStarted,
    SpeechEnded,
}

impl EnergyVad {
    pub fn new(threshold: f32, end_silence_ms: u32, min_speech_ms: u32) -> Self {
        Self {
            threshold: threshold.clamp(0.005, 0.5),
            speech_active: false,
            silent_ms: 0,
            speech_ms: 0,
            end_silence_ms: end_silence_ms.max(200),
            min_speech_ms: min_speech_ms.max(80),
        }
    }

    pub fn set_threshold(&mut self, threshold: f32) {
        self.threshold = threshold.clamp(0.005, 0.5);
    }

    pub fn reset(&mut self) {
        self.speech_active = false;
        self.silent_ms = 0;
        self.speech_ms = 0;
    }

    pub fn is_speaking(&self) -> bool {
        self.speech_active
    }

    pub fn push_frame(&mut self, rms: f32, frame_ms: u32) -> VadTransition {
        if rms >= self.threshold {
            self.silent_ms = 0;
            self.speech_ms = self.speech_ms.saturating_add(frame_ms);
            if !self.speech_active && self.speech_ms >= self.min_speech_ms {
                self.speech_active = true;
                return VadTransition::SpeechStarted;
            }
            VadTransition::None
        } else {
            if self.speech_active {
                self.silent_ms = self.silent_ms.saturating_add(frame_ms);
                if self.silent_ms >= self.end_silence_ms {
                    self.reset();
                    return VadTransition::SpeechEnded;
                }
            } else {
                self.speech_ms = 0;
            }
            VadTransition::None
        }
    }
}

/// Encodes mono f32 PCM samples into a standard 16-bit PCM WAV byte buffer (for STT upload).
pub fn encode_pcm_wav_16bit(samples: &[f32], sample_rate: u32) -> Vec<u8> {
    let num_samples = samples.len() as u32;
    let data_bytes = num_samples * 2;
    let mut buf = Vec::with_capacity(44 + data_bytes as usize);
    buf.extend_from_slice(b"RIFF");
    buf.extend_from_slice(&(36 + data_bytes).to_le_bytes());
    buf.extend_from_slice(b"WAVE");
    buf.extend_from_slice(b"fmt ");
    buf.extend_from_slice(&16u32.to_le_bytes()); // PCM chunk size
    buf.extend_from_slice(&1u16.to_le_bytes()); // Linear PCM
    buf.extend_from_slice(&1u16.to_le_bytes()); // Mono
    buf.extend_from_slice(&sample_rate.to_le_bytes());
    buf.extend_from_slice(&(sample_rate * 2).to_le_bytes()); // Byte rate
    buf.extend_from_slice(&2u16.to_le_bytes()); // Block align
    buf.extend_from_slice(&16u16.to_le_bytes()); // Bits per sample
    buf.extend_from_slice(b"data");
    buf.extend_from_slice(&data_bytes.to_le_bytes());
    for &s in samples {
        let clamped = s.clamp(-1.0, 1.0);
        let pcm = (clamped * i16::MAX as f32) as i16;
        buf.extend_from_slice(&pcm.to_le_bytes());
    }
    buf
}
