import { describe, expect, it, vi, beforeEach } from "vitest";
import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { WorkflowsView } from "@/features/workflows/WorkflowsView";
import { ipc } from "@/lib/ipc";

describe("M9 Productivity Suite UI", () => {
  beforeEach(() => {
    vi.restoreAllMocks();
  });

  it("creates and runs a versioned workflow in Automation Studio", async () => {
    vi.spyOn(ipc, "listWorkflows").mockResolvedValue([]);
    const saveSpy = vi.spyOn(ipc, "saveWorkflow").mockResolvedValue({
      id: "wf-1",
      project_id: null,
      name: "Morning Briefing",
      description: "Versioned automation workflow",
      trigger_kind: "manual",
      schedule_cron: null,
      steps: [{ kind: "daily_briefing" }],
      current_version: 1,
      enabled: true,
      created_at: "2026-12-21T00:00:00Z",
      updated_at: "2026-12-21T00:00:00Z",
    });
    const runSpy = vi.spyOn(ipc, "runWorkflow").mockResolvedValue({
      id: "wfr-1",
      workflow_id: "wf-1",
      version: 1,
      trigger_kind: "manual",
      status: "completed",
      output_summary: "Executed workflow 'Morning Briefing' v1 (1 step(s)).",
      error_message: null,
      started_at: "2026-12-21T00:00:00Z",
      ended_at: "2026-12-21T00:00:01Z",
    });

    render(<WorkflowsView />);
    expect(await screen.findByText("Automation Studio")).toBeVisible();

    fireEvent.change(screen.getByPlaceholderText(/Workflow name/i), {
      target: { value: "Morning Briefing" },
    });
    fireEvent.click(screen.getByRole("button", { name: /Create Workflow/i }));
    await waitFor(() => {
      expect(saveSpy).toHaveBeenCalledTimes(1);
      expect(screen.getByText("Morning Briefing")).toBeVisible();
    });

    fireEvent.click(screen.getByRole("button", { name: /Run Now/i }));
    await waitFor(() => {
      expect(runSpy).toHaveBeenCalledWith("wf-1");
    });
  });
});
