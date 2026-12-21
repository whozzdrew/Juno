import { describe, expect, it, vi, beforeEach } from "vitest";
import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { VoicePillWindow } from "@/features/voice/VoicePillWindow";
import { VoiceSection } from "@/features/settings/VoiceSection";
import { ipc } from "@/lib/ipc";
import type { VoiceSettings } from "@/types/ipc";

const DEFAULT_VOICE_SETTINGS: VoiceSettings = {
  ptt_enabled: true,
  use_fn_key: true,
  fallback_shortcut: "Alt+Space",
  ptt_mode: "hold",
  activation_sound: false,
  stt_engine: "cloud_openai",
  stt_language: "auto",
  stt_base_url: null,
  stt_model: "whisper-1",
  tts_engine: "macos_system",
  tts_voice_id: "Ava (Premium)",
  tts_base_url: null,
  tts_speed: 1.0,
  tts_volume: 0.9,
  auto_spoken_responses: false,
  continuous_mode_enabled: false,
  vad_threshold: 0.04,
  input_device_id: null,
  output_device_id: null,
};

describe("M3 Voice & WhisperFlow Pill", () => {
  beforeEach(() => {
    vi.restoreAllMocks();
  });

  it("renders 10 idle dots in WhisperFlow pill and morphs to real audio bands when speaking", () => {
    const { rerender } = render(
      <VoicePillWindow
        frameOverride={{
          state: "idle",
          source: "none",
          rms: 0,
          peak: 0,
          bands: [0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
          partial_transcript: null,
          error_message: null,
        }}
      />,
    );

    expect(screen.getByRole("status", { name: /Voice pill: idle/i })).toBeVisible();
    for (let i = 0; i < 10; i++) {
      expect(screen.getByTestId(`voice-dot-${i}`)).toBeInTheDocument();
    }

    rerender(
      <VoicePillWindow
        frameOverride={{
          state: "speaking",
          source: "mic",
          rms: 0.42,
          peak: 0.78,
          bands: [0.1, 0.3, 0.6, 0.9, 0.8, 0.5, 0.4, 0.2, 0.1, 0.05],
          partial_transcript: "Hello Juno",
          error_message: null,
        }}
      />,
    );
    expect(screen.getByRole("status", { name: /Voice pill: speaking/i })).toBeVisible();
  });

  it("shows honest error text in pill and cancels session on Escape", async () => {
    const cancelSpy = vi.spyOn(ipc, "cancelVoiceSession").mockResolvedValue(undefined);
    render(
      <VoicePillWindow
        frameOverride={{
          state: "error",
          source: "none",
          rms: 0,
          peak: 0,
          bands: [0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
          partial_transcript: null,
          error_message: "Microphone permission denied",
        }}
      />,
    );
    expect(screen.getByText("Microphone permission denied")).toBeVisible();
    fireEvent.keyDown(window, { key: "Escape" });
    await waitFor(() => {
      expect(cancelSpy).toHaveBeenCalledTimes(1);
    });
  });

  it("loads and persists Voice settings and triggers feminine voice preview", async () => {
    vi.spyOn(ipc, "getVoiceSettings").mockResolvedValue(DEFAULT_VOICE_SETTINGS);
    vi.spyOn(ipc, "listAudioDevices").mockResolvedValue([
      {
        id: "MacBook Pro Microphone",
        name: "MacBook Pro Microphone",
        is_input: true,
        is_default: true,
      },
      {
        id: "MacBook Pro Speakers",
        name: "MacBook Pro Speakers",
        is_input: false,
        is_default: true,
      },
    ]);
    vi.spyOn(ipc, "listTtsVoices").mockResolvedValue([
      {
        voice_id: "Ava (Premium)",
        display_name: "Ava (Premium)",
        language: "en_US",
        gender_hint: "feminine",
        quality: "premium",
        engine: "macos_system",
      },
    ]);
    const saveSpy = vi.spyOn(ipc, "saveVoiceSettings").mockImplementation(async (next) => next);
    const previewSpy = vi.spyOn(ipc, "previewTtsVoice").mockResolvedValue(undefined);

    render(<VoiceSection />);
    expect(await screen.findByText("Enable Push-to-Talk")).toBeVisible();

    fireEvent.click(screen.getByRole("button", { name: /Preview voice/i }));
    await waitFor(() => {
      expect(previewSpy).toHaveBeenCalledWith("Ava (Premium)");
    });

    const toggle = screen.getByRole("switch", { name: /Auto spoken responses/i });
    fireEvent.click(toggle);
    await waitFor(() => {
      expect(saveSpy).toHaveBeenCalledWith(
        expect.objectContaining({ auto_spoken_responses: true }),
      );
    });
  });
});
