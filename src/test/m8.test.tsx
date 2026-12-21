import { describe, expect, it, vi, beforeEach } from "vitest";
import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { EcosystemView } from "@/features/ecosystem/EcosystemView";
import { ipc } from "@/lib/ipc";

describe("M8 Ecosystem & Dev Environment UI", () => {
  beforeEach(() => {
    vi.restoreAllMocks();
  });

  it("renders MCP, Skills review gate, APIs, and DevEnv tabs", async () => {
    vi.spyOn(ipc, "listMcpServers").mockResolvedValue([]);
    vi.spyOn(ipc, "listSkills").mockResolvedValue([
      {
        id: "sk-1",
        slug: "rust-reviewer",
        name: "Rust Reviewer",
        description: "Checks Rust safety",
        version: "1.0.0",
        author: "Juno",
        source_type: "local",
        source_uri: "/tmp/rust-reviewer",
        install_rel_path: "rust-reviewer/SKILL.md",
        declared_permissions: [],
        trust_status: "unreviewed",
        enabled: false,
        content_preview: "Always check unsafe blocks.",
        updated_at: "2026-12-21T00:00:00Z",
        installed_at: "2026-12-21T00:00:00Z",
      },
    ]);
    vi.spyOn(ipc, "listIntegrations").mockResolvedValue([]);
    vi.spyOn(ipc, "getDevenvCapabilities").mockResolvedValue({
      docker_available: false,
      git_available: true,
      python_available: true,
      node_available: true,
    });
    vi.spyOn(ipc, "listDevTraces").mockResolvedValue([]);
    const reviewSpy = vi.spyOn(ipc, "reviewSkill").mockResolvedValue({
      id: "sk-1",
      slug: "rust-reviewer",
      name: "Rust Reviewer",
      description: "Checks Rust safety",
      version: "1.0.0",
      author: "Juno",
      source_type: "local",
      source_uri: "/tmp/rust-reviewer",
      install_rel_path: "rust-reviewer/SKILL.md",
      declared_permissions: [],
      trust_status: "reviewed",
      enabled: true,
      content_preview: "Always check unsafe blocks.",
      updated_at: "2026-12-21T00:00:00Z",
      installed_at: "2026-12-21T00:00:00Z",
    });

    render(<EcosystemView />);
    expect(await screen.findByText("Ecosystem & Developer Environment")).toBeVisible();

    fireEvent.click(screen.getByRole("tab", { name: /Skills \(1\)/i }));
    expect(await screen.findByText("Rust Reviewer")).toBeVisible();
    fireEvent.click(screen.getByRole("button", { name: /Approve & Enable/i }));
    await waitFor(() => {
      expect(reviewSpy).toHaveBeenCalledWith("sk-1", "reviewed", true);
    });
  });
});
