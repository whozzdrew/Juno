import { useEffect, useState } from "react";
import { Check, Download, ExternalLink, Mic, Play, ShieldAlert, Square, Trash2, Volume2 } from "lucide-react";
import { AsyncView } from "@/components/ui/AsyncView";
import { ToggleRow } from "@/features/settings/GeneralAppearanceSections";
import { ipc, toAppError } from "@/lib/ipc";
import type {
  AppError,
  AudioDeviceInfo,
  KokoroDownloadProgress,
  KokoroModelStatus,
  PttMode,
  SttEngineKind,
  TtsEngineKind,
  VoiceDescriptor,
  VoiceSettings,
} from "@/types/ipc";

export function VoiceSection() {
  const [settings, setSettings] = useState<VoiceSettings | null>(null);
  const [devices, setDevices] = useState<AudioDeviceInfo[]>([]);
  const [voices, setVoices] = useState<VoiceDescriptor[]>([]);
  const [kokoro, setKokoro] = useState<KokoroModelStatus | null>(null);
  const [kokoroProgress, setKokoroProgress] = useState<KokoroDownloadProgress | null>(null);
  const [downloadingKokoro, setDownloadingKokoro] = useState(false);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<AppError | null>(null);
  const [status, setStatus] = useState<string | null>(null);
  const [pillVisible, setPillVisible] = useState(false);

  useEffect(() => {
    let cancelled = false;
    Promise.all([
      ipc.getVoiceSettings(),
      ipc.listAudioDevices(),
      ipc.listTtsVoices(),
      ipc.getKokoroModelStatus().catch(() => null),
    ])
      .then(([s, d, v, k]) => {
        if (!cancelled) {
          setSettings(s);
          setDevices(d);
          setVoices(v);
          setKokoro(k);
          setError(null);
        }
      })
      .catch((err) => {
        if (!cancelled) setError(toAppError(err));
      })
      .finally(() => {
        if (!cancelled) setLoading(false);
      });
    return () => {
      cancelled = true;
    };
  }, []);

  useEffect(() => {
    let unlisten: (() => void) | undefined;
    void ipc
      .subscribeKokoroProgress((prog) => {
        setKokoroProgress(prog);
      })
      .then((fn) => {
        unlisten = fn;
      });
    return () => {
      unlisten?.();
    };
  }, []);

  const handleDownloadKokoro = async () => {
    setDownloadingKokoro(true);
    setStatus(null);
    setKokoroProgress({
      stage: "downloading",
      current_file: "config.json",
      files_completed: 0,
      files_total: 10,
      bytes_downloaded: 0,
      bytes_total: null,
      percent: 2,
      message: "Starting Kokoro-82M download from Hugging Face…",
    });
    try {
      const nextStatus = await ipc.downloadKokoroTtsModel();
      setKokoro(nextStatus);
      setStatus(
        nextStatus.runtime_ready
          ? "Kokoro-82M downloaded and ready. Click 'Use as Juno's TTS' to activate it."
          : "Kokoro-82M weights downloaded from Hugging Face. Ensure Python 3 + `brew install espeak-ng` are installed to run local synthesis.",
      );
    } catch (err) {
      setStatus(toAppError(err).message);
    } finally {
      setDownloadingKokoro(false);
    }
  };

  const handleDeleteKokoro = async () => {
    try {
      const nextStatus = await ipc.deleteKokoroTtsModel();
      setKokoro(nextStatus);
      setKokoroProgress(null);
      setStatus("Local Kokoro-82M model files removed.");
    } catch (err) {
      setStatus(toAppError(err).message);
    }
  };

  const persist = async (next: VoiceSettings) => {
    setSettings(next);
    setStatus(null);
    try {
      const saved = await ipc.saveVoiceSettings(next);
      setSettings(saved);
      setStatus("Voice settings saved.");
    } catch (err) {
      setStatus(toAppError(err).message);
    }
  };

  const inputDevices = devices.filter((d) => d.is_input);
  const outputDevices = devices.filter((d) => !d.is_input);
  const engineVoices = settings
    ? voices.filter((v) =>
        settings.tts_engine === "local_kokoro"
          ? v.engine === "local_kokoro"
          : settings.tts_engine === "cloud_openai"
            ? v.engine === "cloud_openai"
            : settings.tts_engine === "macos_system"
              ? v.engine === "macos_system"
              : true,
      )
    : voices;
  const feminineVoices = engineVoices.filter((v) => v.gender_hint === "feminine");
  const otherVoices = engineVoices.filter((v) => v.gender_hint !== "feminine");

  return (
    <div className="space-y-6">
      <div className="flex flex-wrap items-center justify-between gap-2">
        <div>
          <h3 className="text-base font-semibold text-[var(--text-primary)]">Voice</h3>
          <p className="mt-0.5 text-xs text-[var(--text-secondary)]">
            Global push-to-talk (Fn + fallback shortcut), WhisperFlow audio-reactive pill, STT,
            feminine default TTS voice, and continuous VAD mode.
          </p>
        </div>
        <div className="flex gap-2">
          <button
            type="button"
            onClick={() =>
              void (pillVisible ? ipc.hideVoicePill() : ipc.showVoicePill())
                .then(() => setPillVisible((v) => !v))
                .catch((err) => setStatus(toAppError(err).message))
            }
            className="rounded-lg border border-[var(--border-strong)] bg-[var(--bg-surface)] px-3 py-1.5 text-xs text-[var(--text-primary)]"
          >
            {pillVisible ? "Hide Voice Pill" : "Show Voice Pill"}
          </button>
          <button
            type="button"
            onClick={() =>
              void ipc
                .requestMacosVoicePermissions()
                .then((granted) =>
                  setStatus(
                    granted
                      ? "Input Monitoring permission granted."
                      : "macOS Input Monitoring prompt requested. Enable Juno in System Settings → Privacy & Security → Input Monitoring.",
                  ),
                )
                .catch((err) => setStatus(toAppError(err).message))
            }
            className="inline-flex items-center gap-1.5 rounded-lg border border-[var(--border-strong)] bg-[var(--bg-elevated)] px-3 py-1.5 text-xs text-[var(--text-primary)]"
          >
            <ShieldAlert className="h-3.5 w-3.5" />
            macOS Permissions
          </button>
        </div>
      </div>

      {status && (
        <p role="status" className="rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-elevated)] px-3 py-2 text-xs text-[var(--text-secondary)]">
          {status}
        </p>
      )}

      <AsyncView
        state={loading ? "loading" : error ? "error" : "ready"}
        error={error}
      >
        {settings && (
          <div className="space-y-5">
            {/* Push-to-talk & shortcuts */}
            <div className="divide-y divide-[var(--border-subtle)] rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-5">
              <ToggleRow
                label="Enable Push-to-Talk"
                description="Activate the floating Voice Pill from any app via Fn or your configured fallback shortcut. Press Escape anytime to cancel."
                checked={settings.ptt_enabled}
                onChange={(next) => void persist({ ...settings, ptt_enabled: next })}
              />
              <ToggleRow
                label="Use macOS Fn / Globe key"
                description="Actively intercepts Fn/Globe via native CGEventTap and suppresses the macOS Emoji picker (requires Accessibility + Input Monitoring permissions in System Settings)."
                checked={settings.use_fn_key}
                onChange={(next) => void persist({ ...settings, use_fn_key: next })}
              />
              <div className="grid gap-3 py-3.5 sm:grid-cols-2">
                <label className="text-xs text-[var(--text-secondary)]">
                  Fallback global shortcut
                  <input
                    type="text"
                    value={settings.fallback_shortcut}
                    onChange={(e) =>
                      void persist({ ...settings, fallback_shortcut: e.target.value })
                    }
                    className="mt-1 block w-full rounded-lg border border-[var(--border-strong)] bg-[var(--bg-app)] px-2.5 py-1.5 font-mono text-xs text-[var(--text-primary)]"
                  />
                </label>
                <label className="text-xs text-[var(--text-secondary)]">
                  Push-to-talk mode
                  <select
                    value={settings.ptt_mode}
                    onChange={(e) =>
                      void persist({ ...settings, ptt_mode: e.target.value as PttMode })
                    }
                    className="mt-1 block w-full rounded-lg border border-[var(--border-strong)] bg-[var(--bg-app)] px-2.5 py-1.5 text-xs text-[var(--text-primary)]"
                  >
                    <option value="hold">Hold to talk</option>
                    <option value="toggle">Toggle on / off</option>
                  </select>
                </label>
              </div>
              <ToggleRow
                label="Activation sound"
                description="Play a subtle cue when listening starts."
                checked={settings.activation_sound}
                onChange={(next) => void persist({ ...settings, activation_sound: next })}
              />
            </div>

            {/* STT & Continuous VAD */}
            <div className="divide-y divide-[var(--border-subtle)] rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-5">
              <div className="grid gap-3 py-4 sm:grid-cols-2">
                <label className="text-xs text-[var(--text-secondary)]">
                  Speech-to-Text engine
                  <select
                    value={settings.stt_engine}
                    onChange={(e) =>
                      void persist({ ...settings, stt_engine: e.target.value as SttEngineKind })
                    }
                    className="mt-1 block w-full rounded-lg border border-[var(--border-strong)] bg-[var(--bg-app)] px-2.5 py-1.5 text-xs text-[var(--text-primary)]"
                  >
                    <option value="apple_speech">Apple Speech On-Device (Free · Zero API Key)</option>
                    <option value="cloud_openai">OpenAI-Compatible Whisper API</option>
                    <option value="local_whisper">Local Whisper HTTP / whisper-rs</option>
                  </select>
                </label>
                <label className="text-xs text-[var(--text-secondary)]">
                  STT language
                  <input
                    type="text"
                    value={settings.stt_language}
                    onChange={(e) => void persist({ ...settings, stt_language: e.target.value })}
                    placeholder="auto, en, es, fr…"
                    className="mt-1 block w-full rounded-lg border border-[var(--border-strong)] bg-[var(--bg-app)] px-2.5 py-1.5 text-xs text-[var(--text-primary)]"
                  />
                </label>
                <label className="text-xs text-[var(--text-secondary)]">
                  STT model
                  <input
                    type="text"
                    value={settings.stt_model}
                    onChange={(e) => void persist({ ...settings, stt_model: e.target.value })}
                    className="mt-1 block w-full rounded-lg border border-[var(--border-strong)] bg-[var(--bg-app)] px-2.5 py-1.5 font-mono text-xs text-[var(--text-primary)]"
                  />
                </label>
                <label className="text-xs text-[var(--text-secondary)]">
                  Custom STT endpoint (optional)
                  <input
                    type="url"
                    value={settings.stt_base_url ?? ""}
                    onChange={(e) =>
                      void persist({
                        ...settings,
                        stt_base_url: e.target.value.trim() || null,
                      })
                    }
                    placeholder="e.g. http://127.0.0.1:8080/v1"
                    className="mt-1 block w-full rounded-lg border border-[var(--border-strong)] bg-[var(--bg-app)] px-2.5 py-1.5 font-mono text-xs text-[var(--text-primary)]"
                  />
                </label>
              </div>
              <ToggleRow
                label="Continuous voice mode (VAD)"
                description="Explicitly enables hands-free turn-taking with energy voice activity detection and barge-in. Juno NEVER listens silently when inactive."
                checked={settings.continuous_mode_enabled}
                onChange={(next) =>
                  void persist({ ...settings, continuous_mode_enabled: next })
                }
              />
            </div>

            {/* Feminine Default TTS & Devices */}
            <div className="divide-y divide-[var(--border-subtle)] rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-5">
              <div className="py-4 space-y-3">
                <div className="grid gap-3 sm:grid-cols-2">
                  <label className="text-xs text-[var(--text-secondary)]">
                    Text-to-Speech engine
                    <select
                      value={settings.tts_engine}
                      onChange={(e) => {
                        const nextEngine = e.target.value as TtsEngineKind;
                        const defaultVoice =
                          nextEngine === "local_kokoro"
                            ? "af_heart"
                            : nextEngine === "cloud_openai"
                              ? "nova"
                              : null;
                        void persist({
                          ...settings,
                          tts_engine: nextEngine,
                          tts_voice_id: defaultVoice,
                        });
                      }}
                      className="mt-1 block w-full rounded-lg border border-[var(--border-strong)] bg-[var(--bg-app)] px-2.5 py-1.5 text-xs text-[var(--text-primary)]"
                    >
                      <option value="macos_system">macOS System Voices (Feminine Default)</option>
                      <option value="local_kokoro">Kokoro-82M Local Neural TTS (Hugging Face)</option>
                      <option value="cloud_openai">OpenAI TTS (Nova / Shimmer / Coral)</option>
                      <option value="custom_http">Custom OpenAI-Compatible TTS</option>
                    </select>
                  </label>
                  <label className="text-xs text-[var(--text-secondary)]">
                    Voice (warm feminine default)
                    <select
                      value={settings.tts_voice_id ?? ""}
                      onChange={(e) =>
                        void persist({
                          ...settings,
                          tts_voice_id: e.target.value || null,
                        })
                      }
                      className="mt-1 block w-full rounded-lg border border-[var(--border-strong)] bg-[var(--bg-app)] px-2.5 py-1.5 text-xs text-[var(--text-primary)]"
                    >
                      <option value="">Auto (best installed feminine voice)</option>
                      {feminineVoices.length > 0 && (
                        <optgroup label="Feminine voices">
                          {feminineVoices.map((v) => (
                            <option key={`${v.engine}:${v.voice_id}`} value={v.voice_id}>
                              {v.display_name} ({v.language} · {v.quality})
                            </option>
                          ))}
                        </optgroup>
                      )}
                      {otherVoices.length > 0 && (
                        <optgroup label="Other voices">
                          {otherVoices.map((v) => (
                            <option key={`${v.engine}:${v.voice_id}`} value={v.voice_id}>
                              {v.display_name} ({v.language})
                            </option>
                          ))}
                        </optgroup>
                      )}
                    </select>
                  </label>
                </div>

                <div className="grid gap-3 sm:grid-cols-2">
                  <label className="text-xs text-[var(--text-secondary)]">
                    Speed ({settings.tts_speed.toFixed(2)}x)
                    <input
                      type="range"
                      min="0.5"
                      max="2.0"
                      step="0.05"
                      value={settings.tts_speed}
                      onChange={(e) =>
                        void persist({ ...settings, tts_speed: Number(e.target.value) })
                      }
                      className="mt-1.5 block w-full"
                    />
                  </label>
                  <label className="text-xs text-[var(--text-secondary)]">
                    Volume ({Math.round(settings.tts_volume * 100)}%)
                    <input
                      type="range"
                      min="0"
                      max="1"
                      step="0.05"
                      value={settings.tts_volume}
                      onChange={(e) =>
                        void persist({ ...settings, tts_volume: Number(e.target.value) })
                      }
                      className="mt-1.5 block w-full"
                    />
                  </label>
                </div>

                {/* Kokoro-82M Local Neural TTS Download & Activation Card */}
                <div className="rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-app)] p-4">
                  <div className="flex flex-wrap items-start justify-between gap-3">
                    <div>
                      <div className="flex items-center gap-2">
                        <span className="text-xs font-semibold text-[var(--text-primary)]">
                          Kokoro-82M (Local Neural TTS)
                        </span>
                        <span
                          className={`rounded-full px-2 py-0.5 text-[10px] font-medium ${
                            kokoro?.installed
                              ? "bg-emerald-500/15 text-emerald-700 dark:text-emerald-300"
                              : "bg-[var(--bg-elevated)] text-[var(--text-muted)]"
                          }`}
                        >
                          {kokoro?.installed
                            ? `Installed · ${(kokoro.total_bytes / 1_048_576).toFixed(0)} MB`
                            : "Not downloaded"}
                        </span>
                      </div>
                      <p className="mt-1 text-[11px] text-[var(--text-secondary)]">
                        Download the open-weight 82M-parameter neural TTS model from{" "}
                        <a
                          href="https://huggingface.co/hexgrad/Kokoro-82M"
                          target="_blank"
                          rel="noopener noreferrer"
                          className="inline-flex items-center gap-0.5 font-medium text-[var(--text-primary)] underline underline-offset-2"
                        >
                          hexgrad/Kokoro-82M
                          <ExternalLink className="h-2.5 w-2.5" />
                        </a>{" "}
                        and run Juno&apos;s voice 100% locally on Apple Silicon (MPS) or CPU.
                      </p>
                      {kokoro && (
                        <div className="mt-1.5 flex flex-wrap gap-3 text-[10px] text-[var(--text-muted)]">
                          <span>
                            Python runtime: {kokoro.runtime_ready ? "Ready" : "Installed on download"}
                          </span>
                          <span>
                            espeak-ng: {kokoro.espeak_available ? "Detected" : "Run `brew install espeak-ng`"}
                          </span>
                          {kokoro.installed_voices.length > 0 && (
                            <span>Voices: {kokoro.installed_voices.length} downloaded</span>
                          )}
                        </div>
                      )}
                    </div>

                    <div className="flex flex-wrap items-center gap-2">
                      <button
                        type="button"
                        disabled={downloadingKokoro}
                        onClick={() => void handleDownloadKokoro()}
                        className="inline-flex items-center gap-1.5 rounded-lg bg-[var(--accent)] px-3 py-1.5 text-xs font-medium text-[var(--accent-ink)] disabled:opacity-50"
                      >
                        <Download className="h-3.5 w-3.5" />
                        {downloadingKokoro
                          ? "Downloading…"
                          : kokoro?.installed
                            ? "Verify / Repair"
                            : "Download Kokoro-82M"}
                      </button>

                      {kokoro?.installed && settings.tts_engine !== "local_kokoro" && (
                        <button
                          type="button"
                          onClick={() =>
                            void persist({
                              ...settings,
                              tts_engine: "local_kokoro",
                              tts_voice_id: "af_heart",
                            })
                          }
                          className="inline-flex items-center gap-1.5 rounded-lg border border-[var(--border-strong)] bg-[var(--bg-surface)] px-3 py-1.5 text-xs font-medium text-[var(--text-primary)]"
                        >
                          <Check className="h-3.5 w-3.5" />
                          Use as Juno&apos;s TTS
                        </button>
                      )}

                      {kokoro?.installed && (
                        <button
                          type="button"
                          disabled={downloadingKokoro}
                          onClick={() => void handleDeleteKokoro()}
                          className="inline-flex items-center gap-1 rounded-lg border border-[var(--border-subtle)] px-2.5 py-1.5 text-xs text-[var(--text-secondary)] hover:text-red-500"
                          title="Delete downloaded Kokoro-82M weights"
                        >
                          <Trash2 className="h-3.5 w-3.5" />
                        </button>
                      )}
                    </div>
                  </div>

                  {kokoroProgress && downloadingKokoro && (
                    <div className="mt-3 space-y-1.5">
                      <div className="flex items-center justify-between text-[11px] text-[var(--text-secondary)]">
                        <span className="truncate">{kokoroProgress.message}</span>
                        <span className="font-mono">{Math.round(kokoroProgress.percent)}%</span>
                      </div>
                      <div className="h-1.5 w-full overflow-hidden rounded-full bg-[var(--bg-elevated)]">
                        <div
                          className="h-full rounded-full bg-[var(--accent)] transition-all duration-200"
                          style={{ width: `${Math.min(100, Math.max(2, kokoroProgress.percent))}%` }}
                        />
                      </div>
                    </div>
                  )}
                </div>

                <div className="flex flex-wrap gap-2 pt-1">
                  <button
                    type="button"
                    onClick={() =>
                      void ipc
                        .previewTtsVoice(settings.tts_voice_id)
                        .catch((err) => setStatus(toAppError(err).message))
                    }
                    className="inline-flex items-center gap-1.5 rounded-lg bg-[var(--accent)] px-3 py-1.5 text-xs font-medium text-[var(--accent-ink)]"
                  >
                    <Play className="h-3.5 w-3.5" />
                    Preview voice
                  </button>
                  <button
                    type="button"
                    onClick={() =>
                      void ipc
                        .cancelVoiceSession()
                        .catch((err) => setStatus(toAppError(err).message))
                    }
                    className="inline-flex items-center gap-1.5 rounded-lg border border-[var(--border-strong)] px-3 py-1.5 text-xs text-[var(--text-primary)]"
                  >
                    <Square className="h-3.5 w-3.5" />
                    Stop / Interrupt
                  </button>
                </div>
              </div>

              <ToggleRow
                label="Auto spoken responses"
                description="Automatically read Juno's replies aloud after voice input."
                checked={settings.auto_spoken_responses}
                onChange={(next) => void persist({ ...settings, auto_spoken_responses: next })}
              />

              <div className="grid gap-3 py-4 sm:grid-cols-2">
                <label className="text-xs text-[var(--text-secondary)]">
                  <span className="inline-flex items-center gap-1">
                    <Mic className="h-3 w-3" /> Microphone input
                  </span>
                  <select
                    value={settings.input_device_id ?? ""}
                    onChange={(e) =>
                      void persist({ ...settings, input_device_id: e.target.value || null })
                    }
                    className="mt-1 block w-full rounded-lg border border-[var(--border-strong)] bg-[var(--bg-app)] px-2.5 py-1.5 text-xs text-[var(--text-primary)]"
                  >
                    <option value="">System default microphone</option>
                    {inputDevices.map((d) => (
                      <option key={d.id} value={d.id}>
                        {d.name} {d.is_default ? "(Default)" : ""}
                      </option>
                    ))}
                  </select>
                </label>
                <label className="text-xs text-[var(--text-secondary)]">
                  <span className="inline-flex items-center gap-1">
                    <Volume2 className="h-3 w-3" /> Audio output
                  </span>
                  <select
                    value={settings.output_device_id ?? ""}
                    onChange={(e) =>
                      void persist({ ...settings, output_device_id: e.target.value || null })
                    }
                    className="mt-1 block w-full rounded-lg border border-[var(--border-strong)] bg-[var(--bg-app)] px-2.5 py-1.5 text-xs text-[var(--text-primary)]"
                  >
                    <option value="">System default output</option>
                    {outputDevices.map((d) => (
                      <option key={d.id} value={d.id}>
                        {d.name} {d.is_default ? "(Default)" : ""}
                      </option>
                    ))}
                  </select>
                </label>
              </div>
            </div>
          </div>
        )}
      </AsyncView>
    </div>
  );
}
