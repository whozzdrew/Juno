use super::types::{TtsEngineKind, VoiceDescriptor};
use crate::error::{AppError, AppResult};
use crate::providers::client::build_http_client;
use futures_util::StreamExt;
use serde::{Deserialize, Serialize};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;
use tokio_util::sync::CancellationToken;

pub const KOKORO_HF_REPO_URL: &str = "https://huggingface.co/hexgrad/Kokoro-82M";
const KOKORO_HF_RESOLVE_BASE: &str = "https://huggingface.co/hexgrad/Kokoro-82M/resolve/main";

/// Files downloaded directly from `https://huggingface.co/hexgrad/Kokoro-82M`.
pub const KOKORO_MODEL_FILES: &[&str] = &[
    "config.json",
    "kokoro-v1_0.pth",
    "voices/af_heart.pt",
    "voices/af_bella.pt",
    "voices/af_nova.pt",
    "voices/af_sarah.pt",
    "voices/af_sky.pt",
    "voices/bf_emma.pt",
    "voices/am_adam.pt",
    "voices/bm_george.pt",
];

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KokoroModelStatus {
    pub installed: bool,
    pub runtime_ready: bool,
    pub espeak_available: bool,
    pub model_dir: String,
    pub repo_url: String,
    pub total_bytes: u64,
    pub installed_voices: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KokoroDownloadProgress {
    pub stage: String, // "downloading" | "installing_runtime" | "completed" | "error"
    pub current_file: String,
    pub files_completed: usize,
    pub files_total: usize,
    pub bytes_downloaded: u64,
    pub bytes_total: Option<u64>,
    pub percent: f32,
    pub message: String,
}

pub fn kokoro_model_dir(app_data_root: &Path) -> PathBuf {
    app_data_root.join("models").join("kokoro-82m")
}

pub fn kokoro_voice_descriptors() -> Vec<VoiceDescriptor> {
    let entries = [
        (
            "af_heart",
            "Heart (Kokoro-82M · Warm Default)",
            "en-US",
            "feminine",
        ),
        ("af_bella", "Bella (Kokoro-82M)", "en-US", "feminine"),
        ("af_nova", "Nova (Kokoro-82M)", "en-US", "feminine"),
        ("af_sarah", "Sarah (Kokoro-82M)", "en-US", "feminine"),
        ("af_sky", "Sky (Kokoro-82M)", "en-US", "feminine"),
        (
            "bf_emma",
            "Emma (Kokoro-82M · British)",
            "en-GB",
            "feminine",
        ),
        ("am_adam", "Adam (Kokoro-82M)", "en-US", "masculine"),
        (
            "bm_george",
            "George (Kokoro-82M · British)",
            "en-GB",
            "masculine",
        ),
    ];
    entries
        .into_iter()
        .map(|(id, name, lang, gender)| VoiceDescriptor {
            voice_id: id.to_owned(),
            display_name: name.to_owned(),
            language: lang.to_owned(),
            gender_hint: gender.to_owned(),
            quality: "neural".to_owned(),
            engine: TtsEngineKind::LocalKokoro,
        })
        .collect()
}

fn enhanced_path_env() -> String {
    let existing = std::env::var("PATH").unwrap_or_default();
    let extras = "/opt/homebrew/bin:/usr/local/bin:/usr/bin:/bin";
    if existing.is_empty() {
        extras.to_owned()
    } else {
        format!("{extras}:{existing}")
    }
}

fn find_kokoro_python(model_dir: &Path) -> Option<PathBuf> {
    let venv_py = model_dir.join(".venv").join("bin").join("python3");
    if venv_py.is_file() {
        return Some(venv_py);
    }
    let venv_py_alt = model_dir.join(".venv").join("bin").join("python");
    if venv_py_alt.is_file() {
        return Some(venv_py_alt);
    }
    None
}

fn find_system_python() -> Option<String> {
    for candidate in [
        "/opt/homebrew/bin/python3",
        "/usr/local/bin/python3",
        "python3",
    ] {
        let ok = Command::new(candidate)
            .arg("--version")
            .env("PATH", enhanced_path_env())
            .output()
            .is_ok_and(|o| o.status.success());
        if ok {
            return Some(candidate.to_owned());
        }
    }
    None
}

fn python_has_kokoro(python_bin: &str) -> bool {
    Command::new(python_bin)
        .args(["-c", "import kokoro, soundfile, torch"])
        .env("PATH", enhanced_path_env())
        .output()
        .is_ok_and(|o| o.status.success())
}

fn check_espeak_available() -> bool {
    for candidate in [
        "/opt/homebrew/bin/espeak-ng",
        "/usr/local/bin/espeak-ng",
        "espeak-ng",
    ] {
        if Command::new(candidate)
            .arg("--version")
            .env("PATH", enhanced_path_env())
            .output()
            .is_ok_and(|o| o.status.success())
        {
            return true;
        }
    }
    false
}

pub fn inspect_kokoro_status(app_data_root: &Path) -> KokoroModelStatus {
    let dir = kokoro_model_dir(app_data_root);
    let config_ok = dir
        .join("config.json")
        .metadata()
        .is_ok_and(|m| m.len() > 0);
    let weights_ok = dir
        .join("kokoro-v1_0.pth")
        .metadata()
        .is_ok_and(|m| m.len() > 1_000_000);

    let mut total_bytes: u64 = 0;
    let mut installed_voices = Vec::new();

    for rel in KOKORO_MODEL_FILES {
        let path = dir.join(rel);
        if let Ok(meta) = path.metadata()
            && meta.is_file()
            && meta.len() > 0
        {
            total_bytes = total_bytes.saturating_add(meta.len());
            if let Some(stem) = rel
                .strip_prefix("voices/")
                .and_then(|s| s.strip_suffix(".pt"))
            {
                installed_voices.push(stem.to_owned());
            }
        }
    }

    let installed = config_ok && weights_ok && !installed_voices.is_empty();
    let runtime_ready = if let Some(venv_py) = find_kokoro_python(&dir) {
        python_has_kokoro(&venv_py.to_string_lossy())
    } else if let Some(sys_py) = find_system_python() {
        python_has_kokoro(&sys_py)
    } else {
        false
    };

    KokoroModelStatus {
        installed,
        runtime_ready,
        espeak_available: check_espeak_available(),
        model_dir: dir.to_string_lossy().to_string(),
        repo_url: KOKORO_HF_REPO_URL.to_owned(),
        total_bytes,
        installed_voices,
    }
}

/// Downloads `hexgrad/Kokoro-82M` weights, config, and voice packs from Hugging Face
/// into `<app_data_root>/models/kokoro-82m` and prepares a local `.venv` runtime if needed.
pub async fn download_kokoro_model<F>(
    app_data_root: &Path,
    cancel: CancellationToken,
    on_progress: F,
) -> AppResult<KokoroModelStatus>
where
    F: Fn(KokoroDownloadProgress) + Send + Sync + 'static,
{
    let dir = kokoro_model_dir(app_data_root);
    std::fs::create_dir_all(dir.join("voices"))?;

    let client = build_http_client(Duration::from_secs(600))?;
    let total_files = KOKORO_MODEL_FILES.len();

    for (idx, rel) in KOKORO_MODEL_FILES.iter().enumerate() {
        if cancel.is_cancelled() {
            return Err(AppError::cancelled("Kokoro-82M download cancelled."));
        }
        let dest = dir.join(rel);
        if dest.metadata().is_ok_and(|m| m.is_file() && m.len() > 0) {
            on_progress(KokoroDownloadProgress {
                stage: "downloading".to_owned(),
                current_file: (*rel).to_owned(),
                files_completed: idx + 1,
                files_total: total_files,
                bytes_downloaded: dest.metadata().map(|m| m.len()).unwrap_or(0),
                bytes_total: dest.metadata().ok().map(|m| m.len()),
                percent: (((idx + 1) as f32 / total_files as f32) * 85.0).min(85.0),
                message: format!("Already downloaded {rel}"),
            });
            continue;
        }

        let url = format!("{KOKORO_HF_RESOLVE_BASE}/{rel}");
        on_progress(KokoroDownloadProgress {
            stage: "downloading".to_owned(),
            current_file: (*rel).to_owned(),
            files_completed: idx,
            files_total: total_files,
            bytes_downloaded: 0,
            bytes_total: None,
            percent: ((idx as f32 / total_files as f32) * 85.0).min(85.0),
            message: format!("Downloading {rel} from Hugging Face…"),
        });

        let resp = client
            .get(&url)
            .header(reqwest::header::USER_AGENT, "Juno-Desktop/0.1")
            .send()
            .await
            .map_err(|e| AppError::network(format!("Failed to download {rel}: {e}")))?;

        if !resp.status().is_success() {
            return Err(AppError::network(format!(
                "Hugging Face returned HTTP {} for {rel}",
                resp.status().as_u16()
            )));
        }

        let content_len = resp.content_length();
        let part_path = dest.with_extension("part");
        let mut file = std::fs::File::create(&part_path)?;
        let mut downloaded: u64 = 0;
        let mut last_reported: u64 = 0;
        let mut stream = resp.bytes_stream();

        while let Some(chunk_res) = stream.next().await {
            if cancel.is_cancelled() {
                drop(file);
                let _ = std::fs::remove_file(&part_path);
                return Err(AppError::cancelled("Kokoro-82M download cancelled."));
            }
            let chunk = chunk_res
                .map_err(|e| AppError::network(format!("Stream error downloading {rel}: {e}")))?;
            file.write_all(&chunk)?;
            downloaded = downloaded.saturating_add(chunk.len() as u64);

            if downloaded.saturating_sub(last_reported) >= 262_144 {
                last_reported = downloaded;
                let file_frac = content_len
                    .filter(|&t| t > 0)
                    .map(|t| (downloaded as f32 / t as f32).clamp(0.0, 1.0))
                    .unwrap_or(0.5);
                let overall = (((idx as f32 + file_frac) / total_files as f32) * 85.0).min(85.0);
                on_progress(KokoroDownloadProgress {
                    stage: "downloading".to_owned(),
                    current_file: (*rel).to_owned(),
                    files_completed: idx,
                    files_total: total_files,
                    bytes_downloaded: downloaded,
                    bytes_total: content_len,
                    percent: overall,
                    message: format!(
                        "Downloading {rel} ({:.1} MB{})…",
                        downloaded as f64 / 1_048_576.0,
                        content_len
                            .map(|t| format!(" / {:.1} MB", t as f64 / 1_048_576.0))
                            .unwrap_or_default()
                    ),
                });
            }
        }
        file.flush()?;
        drop(file);
        std::fs::rename(&part_path, &dest)?;
    }

    // Prepare local Python runtime if `kokoro` isn't already importable.
    let status_after_dl = inspect_kokoro_status(app_data_root);
    if !status_after_dl.runtime_ready
        && let Some(sys_py) = find_system_python()
    {
        on_progress(KokoroDownloadProgress {
            stage: "installing_runtime".to_owned(),
            current_file: ".venv".to_owned(),
            files_completed: total_files,
            files_total: total_files,
            bytes_downloaded: status_after_dl.total_bytes,
            bytes_total: Some(status_after_dl.total_bytes),
            percent: 90.0,
            message: "Installing local Kokoro Python runtime (kokoro + soundfile)…".to_owned(),
        });

        let venv_dir = dir.join(".venv");
        let venv_ok = if venv_dir.exists() {
            true
        } else {
            Command::new(&sys_py)
                .args(["-m", "venv", &venv_dir.to_string_lossy()])
                .env("PATH", enhanced_path_env())
                .status()
                .is_ok_and(|s| s.success())
        };
        if venv_ok {
            let pip_bin = venv_dir.join("bin").join("pip");
            if pip_bin.is_file() {
                let _ = Command::new(&pip_bin)
                    .args(["install", "--quiet", "kokoro>=0.9.4", "soundfile"])
                    .env("PATH", enhanced_path_env())
                    .status();
            }
        }
    }

    let final_status = inspect_kokoro_status(app_data_root);
    on_progress(KokoroDownloadProgress {
        stage: "completed".to_owned(),
        current_file: String::new(),
        files_completed: total_files,
        files_total: total_files,
        bytes_downloaded: final_status.total_bytes,
        bytes_total: Some(final_status.total_bytes),
        percent: 100.0,
        message: if final_status.runtime_ready {
            "Kokoro-82M downloaded and ready.".to_owned()
        } else {
            "Kokoro-82M model weights downloaded. Install `kokoro` + `soundfile` (and `brew install espeak-ng`) to synthesize locally.".to_owned()
        },
    });
    Ok(final_status)
}

pub fn delete_kokoro_model(app_data_root: &Path) -> AppResult<KokoroModelStatus> {
    let dir = kokoro_model_dir(app_data_root);
    if dir.exists() {
        std::fs::remove_dir_all(&dir)?;
    }
    Ok(inspect_kokoro_status(app_data_root))
}

/// Synthesizes text to 24 kHz mono WAV bytes using the locally downloaded `hexgrad/Kokoro-82M`
/// weights and voice tensor. Runs completely offline once downloaded.
pub fn synthesize_kokoro_wav(
    app_data_root: &Path,
    text: &str,
    voice_id: Option<&str>,
    speed: f32,
) -> AppResult<Vec<u8>> {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return Ok(Vec::new());
    }

    let dir = kokoro_model_dir(app_data_root);
    let config_path = dir.join("config.json");
    let model_path = dir.join("kokoro-v1_0.pth");
    if !config_path.is_file() || !model_path.is_file() {
        return Err(AppError::provider_not_configured(
            "Kokoro-82M is not downloaded yet. Open Settings → Voice and click Download Kokoro-82M.",
        ));
    }

    let voice_name = voice_id
        .map(str::trim)
        .filter(|v| !v.is_empty() && v.chars().all(|c| c.is_ascii_alphanumeric() || c == '_'))
        .unwrap_or("af_heart");
    let voice_path = dir.join("voices").join(format!("{voice_name}.pt"));
    let resolved_voice_path = if voice_path.is_file() {
        voice_path
    } else {
        let fallback = dir.join("voices").join("af_heart.pt");
        if fallback.is_file() {
            fallback
        } else {
            return Err(AppError::provider_not_configured(
                "Kokoro-82M voice tensor is missing. Re-download Kokoro-82M in Settings → Voice.",
            ));
        }
    };

    let python_bin = if let Some(venv_py) = find_kokoro_python(&dir) {
        venv_py.to_string_lossy().to_string()
    } else if let Some(sys_py) = find_system_python() {
        sys_py
    } else {
        return Err(AppError::unsupported_platform(
            "Python 3 is required to run local Kokoro-82M synthesis. Install Python 3 (`brew install python espeak-ng`) and re-run Kokoro setup in Settings → Voice.",
        ));
    };

    let lang_code = if voice_name.starts_with('b') {
        "b"
    } else {
        "a"
    };
    let tmp_wav = std::env::temp_dir().join(format!("juno_kokoro_{}.wav", uuid::Uuid::now_v7()));

    let script = r#"
import sys, torch, numpy as np, soundfile as sf
from kokoro import KModel, KPipeline

config_path, model_path, voice_path, lang_code, speed_str, out_wav = sys.argv[1:7]
text = sys.stdin.read().strip()
if not text:
    sys.exit(0)

speed = float(speed_str)
device = "mps" if torch.backends.mps.is_available() else "cpu"
kmodel = KModel(config=config_path, model=model_path).to(device).eval()
pipeline = KPipeline(lang_code=lang_code, model=kmodel)
voice_tensor = torch.load(voice_path, map_location=device, weights_only=True)

chunks = []
for _, _, audio in pipeline(text, voice=voice_tensor, speed=speed):
    if audio is not None and len(audio) > 0:
        chunks.append(np.asarray(audio, dtype=np.float32))

if not chunks:
    sys.stderr.write("Kokoro-82M produced empty audio output.")
    sys.exit(2)

full = np.concatenate(chunks)
sf.write(out_wav, full, 24000, subtype="PCM_16")
"#;

    let mut child = Command::new(&python_bin)
        .args([
            "-c",
            script,
            &config_path.to_string_lossy(),
            &model_path.to_string_lossy(),
            &resolved_voice_path.to_string_lossy(),
            lang_code,
            &format!("{:.2}", speed.clamp(0.5, 2.0)),
            &tmp_wav.to_string_lossy(),
        ])
        .env("PATH", enhanced_path_env())
        .env("PYTORCH_ENABLE_MPS_FALLBACK", "1")
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .map_err(|e| AppError::internal(format!("Failed to spawn Kokoro-82M runtime: {e}")))?;

    if let Some(mut stdin) = child.stdin.take() {
        let _ = stdin.write_all(trimmed.as_bytes());
    }

    let output = child
        .wait_with_output()
        .map_err(|e| AppError::internal(format!("Failed waiting for Kokoro-82M: {e}")))?;

    if !output.status.success() {
        let _ = std::fs::remove_file(&tmp_wav);
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_owned();
        if stderr.contains("No module named 'kokoro'")
            || stderr.contains("No module named 'soundfile'")
        {
            return Err(AppError::provider_not_configured(
                "Kokoro Python packages are not installed yet. Click 'Download / Repair Kokoro-82M' in Settings → Voice (and ensure `brew install espeak-ng` is installed).",
            ));
        }
        if stderr.to_lowercase().contains("espeak") {
            return Err(AppError::provider_not_configured(
                "Kokoro-82M requires `espeak-ng` for phonemization. Install it via Homebrew: `brew install espeak-ng`.",
            ));
        }
        return Err(AppError::internal(format!(
            "Kokoro-82M synthesis failed: {}",
            stderr.chars().take(400).collect::<String>()
        )));
    }

    let wav_bytes = std::fs::read(&tmp_wav);
    let _ = std::fs::remove_file(&tmp_wav);
    Ok(wav_bytes?)
}
