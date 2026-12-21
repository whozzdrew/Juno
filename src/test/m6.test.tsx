import { describe, expect, it, vi, beforeEach } from "vitest";
import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { AiCursorWindow } from "@/features/computer/AiCursorWindow";
import { ComputerView } from "@/features/computer/ComputerView";
import { ipc } from "@/lib/ipc";

describe("M6 Computer Control & AI Cursor", () => {
  beforeEach(() => {
    vi.restoreAllMocks();
  });

  it("renders click-through AI cursor only when visible and shows action label", () => {
    const { rerender } = render(
      <AiCursorWindow
        eventOverride={{
          visible: false,
          x: 0,
          y: 0,
          action: "idle",
          label: "",
          clicking: false,
        }}
      />,
    );
    expect(screen.queryByText(/Juno ·/)).not.toBeInTheDocument();

    rerender(
      <AiCursorWindow
        eventOverride={{
          visible: true,
          x: 320,
          y: 180,
          action: "click",
          label: "Click Save",
          clicking: true,
        }}
      />,
    );
    expect(screen.getByText("Juno · Click Save")).toBeVisible();
  });

  it("displays TCC permissions, starts a session, and supports panic user takeover", async () => {
    vi.spyOn(ipc, "getComputerPermissions").mockResolvedValue({
      screen_recording_granted: true,
      accessibility_granted: false,
      platform_supported: true,
      detail: "Grant Accessibility in System Settings.",
    });
    vi.spyOn(ipc, "listComputerSessions").mockResolvedValue([]);
    vi.spyOn(ipc, "listComputerDisplays").mockResolvedValue([
      { id: "1", name: "Display 1 (Main)", x: 0, y: 0, width: 1440, height: 900, is_main: true },
    ]);
    const startSpy = vi.spyOn(ipc, "startComputerSession").mockResolvedValue({
      id: "cs-1",
      project_id: null,
      agent_id: null,
      status: "active",
      active_display_id: "1",
      active_app: null,
      objective: "Inspect Notes",
      started_at: "2026-12-21T00:00:00Z",
      ended_at: null,
      error_message: null,
    });
    const panicSpy = vi.spyOn(ipc, "panicStopComputerControl").mockResolvedValue(1);

    render(<ComputerView />);
    expect(await screen.findByText(/Screen Recording: Granted/i)).toBeVisible();
    expect(screen.getByText(/Accessibility: Not Granted/i)).toBeVisible();

    fireEvent.change(screen.getByPlaceholderText(/Session objective/i), {
      target: { value: "Inspect Notes" },
    });
    fireEvent.click(screen.getByRole("button", { name: /^Start$/i }));
    await waitFor(() => {
      expect(startSpy).toHaveBeenCalledWith("Inspect Notes", "1");
    });

    fireEvent.click(screen.getByRole("button", { name: /User Takeover \/ Panic Stop/i }));
    await waitFor(() => {
      expect(panicSpy).toHaveBeenCalledTimes(1);
    });
  });
});
