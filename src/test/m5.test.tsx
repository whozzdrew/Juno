import { describe, expect, it, vi, beforeEach } from "vitest";
import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { SwarmsView } from "@/features/swarms/SwarmsView";
import { ipc } from "@/lib/ipc";

describe("M5 Swarms & Agent Rooms UI", () => {
  beforeEach(() => {
    vi.restoreAllMocks();
  });

  it("renders Swarm planner, creates a swarm, and posts to its Agent Room", async () => {
    vi.spyOn(ipc, "listSwarms").mockResolvedValue([]);
    vi.spyOn(ipc, "listAgents").mockResolvedValue([]);
    const createSpy = vi.spyOn(ipc, "createSwarm").mockResolvedValue({
      swarm: {
        id: "sw-1",
        project_id: null,
        conversation_id: null,
        room_id: "rm-1",
        goal: "Ship M5",
        selection_mode: "auto",
        status: "planned",
        max_concurrency: 3,
        budget_limit_usd: 1.0,
        tokens_used: 0,
        cost_usd: 0,
        final_output: null,
        verification_summary: null,
        error_message: null,
        created_at: "2026-12-20T00:00:00Z",
        started_at: null,
        ended_at: null,
      },
      room: {
        id: "rm-1",
        project_id: null,
        swarm_id: "sw-1",
        title: "Room: Ship M5",
        status: "active",
        created_at: "2026-12-20T00:00:00Z",
        updated_at: "2026-12-20T00:00:00Z",
      },
      tasks: [
        {
          id: "t-1",
          swarm_id: "sw-1",
          agent_id: null,
          title: "Decompose objective",
          instructions: "Break goal",
          status: "pending",
          attempt_count: 0,
          max_retries: 1,
          requires_approval: false,
          approval_id: null,
          depends_on: [],
          output_text: null,
          error_message: null,
          tokens_used: 0,
          cost_usd: 0,
          started_at: null,
          ended_at: null,
        },
      ],
      messages: [
        {
          id: "m-1",
          swarm_id: "sw-1",
          room_id: "rm-1",
          from_agent_id: null,
          to_agent_id: null,
          task_id: null,
          msg_type: "system",
          content: "Swarm planned.",
          created_at: "2026-12-20T00:00:00Z",
        },
      ],
    });
    const postSpy = vi.spyOn(ipc, "postSwarmMessage").mockResolvedValue({
      id: "m-2",
      swarm_id: "sw-1",
      room_id: "rm-1",
      from_agent_id: null,
      to_agent_id: null,
      task_id: null,
      msg_type: "message",
      content: "Prioritize security",
      created_at: "2026-12-20T00:01:00Z",
    });

    render(<SwarmsView />);
    expect(await screen.findByText("Multi-Agent Swarms & Agent Rooms")).toBeVisible();

    fireEvent.click(screen.getByRole("button", { name: /New Swarm/i }));
    fireEvent.change(screen.getByPlaceholderText(/Audit our authentication/i), {
      target: { value: "Ship M5" },
    });
    fireEvent.click(screen.getByRole("button", { name: /Create Swarm Plan/i }));

    await waitFor(() => {
      expect(createSpy).toHaveBeenCalledTimes(1);
      expect(screen.getByText("Decompose objective")).toBeVisible();
    });

    fireEvent.change(screen.getByPlaceholderText(/Post guidance/i), {
      target: { value: "Prioritize security" },
    });
    fireEvent.click(screen.getByRole("button", { name: /^Send$/i }));
    await waitFor(() => {
      expect(postSpy).toHaveBeenCalledWith("sw-1", "rm-1", "Prioritize security");
      expect(screen.getByText("Prioritize security")).toBeVisible();
    });
  });
});
