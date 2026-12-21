import { describe, expect, it, vi, beforeEach } from "vitest";
import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { AgentsView } from "@/features/agents/AgentsView";
import { AgentsSection } from "@/features/settings/AgentsSection";
import { ipc } from "@/lib/ipc";
import type { AgentRecord } from "@/types/ipc";

const MOCK_ATLAS: AgentRecord = {
  id: "agent-atlas",
  slug: "atlas",
  name: "Atlas",
  avatar_id: "av-1",
  avatar: {
    id: "av-1",
    kind: "library",
    library_key: "compass",
    primary_color: "#1e293b",
    accent_color: "#38bdf8",
    storage_rel_path: null,
    mime_type: null,
    generation_prompt: null,
    data_url: null,
    created_at: "2026-12-20T00:00:00Z",
  },
  description: "Systems architect",
  personality: "Structured",
  role: "Strategist & Planner",
  specialization: "Architecture",
  system_prompt: "You are Atlas.",
  provider_id: null,
  model_id: null,
  memory_enabled: true,
  memory_scopes: ["agent", "project"],
  max_steps: 8,
  max_tokens_per_run: 16000,
  budget_limit_usd: 0.5,
  current_version: 1,
  presence_state: "idle",
  is_template_origin: true,
  tool_grants: [{ tool_key: "get_current_time", enabled: true, config_json: {} }],
  archived_at: null,
  created_at: "2026-12-20T00:00:00Z",
  updated_at: "2026-12-20T00:00:00Z",
};

describe("M4 Agents & Agent Studio", () => {
  beforeEach(() => {
    vi.restoreAllMocks();
  });

  it("renders Agent Studio with templates, tabs, and live test sandbox execution", async () => {
    vi.spyOn(ipc, "listAgents").mockResolvedValue([MOCK_ATLAS]);
    vi.spyOn(ipc, "listModels").mockResolvedValue([]);
    vi.spyOn(ipc, "listBuiltinAgentTools").mockResolvedValue([
      { key: "get_current_time", label: "Current Time", description: "Return UTC timestamp" },
    ]);
    vi.spyOn(ipc, "listAgentVersions").mockResolvedValue([
      {
        id: "ver-1",
        agent_id: "agent-atlas",
        version: 1,
        snapshot_json: {},
        change_note: "Initial version",
        created_at: "2026-12-20T00:00:00Z",
      },
    ]);
    vi.spyOn(ipc, "listAgentRuns").mockResolvedValue([]);
    const runSpy = vi.spyOn(ipc, "runAgent").mockResolvedValue({
      id: "run-1",
      agent_id: "agent-atlas",
      agent_version: 1,
      project_id: null,
      conversation_id: null,
      parent_run_id: null,
      status: "completed",
      input_prompt: "Plan M4",
      final_output: "Here is the verified M4 plan.",
      steps_used: 1,
      tokens_used: 42,
      cost_usd: 0.0001,
      trace: [],
      error_message: null,
      started_at: "2026-12-20T00:00:00Z",
      ended_at: "2026-12-20T00:00:01Z",
    });

    render(<AgentsView />);
    expect(await screen.findByRole("heading", { name: "Agents" })).toBeVisible();
    expect(screen.getByRole("heading", { name: "Atlas" })).toBeVisible();

    fireEvent.click(screen.getByRole("tab", { name: /Test Sandbox/i }));
    const textarea = await screen.findByPlaceholderText(/Ask Atlas/i);
    fireEvent.change(textarea, { target: { value: "Plan M4" } });
    fireEvent.click(screen.getByRole("button", { name: /Run Atlas/i }));

    await waitFor(() => {
      expect(runSpy).toHaveBeenCalledWith("agent-atlas", "Plan M4");
      expect(screen.getByText("Here is the verified M4 plan.")).toBeVisible();
    });
  });

  it("persists Agent defaults in Settings -> Agents", async () => {
    vi.spyOn(ipc, "getAgentDefaults").mockResolvedValue({
      default_max_steps: 8,
      default_max_tokens_per_run: 16000,
      default_budget_limit_usd: 0.5,
      require_approval_for_mutating_tools: true,
    });
    const saveSpy = vi.spyOn(ipc, "saveAgentDefaults").mockImplementation(async (s) => s);

    render(<AgentsSection />);
    expect(await screen.findByText("Require approval for mutating agent tools")).toBeVisible();

    fireEvent.click(screen.getByRole("switch", { name: /Require approval for mutating agent tools/i }));
    await waitFor(() => {
      expect(saveSpy).toHaveBeenCalledWith(
        expect.objectContaining({ require_approval_for_mutating_tools: false }),
      );
    });
  });
});
