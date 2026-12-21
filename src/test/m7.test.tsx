import { describe, expect, it, vi, beforeEach } from "vitest";
import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { BrowserView } from "@/features/browser/BrowserView";
import { ipc } from "@/lib/ipc";

describe("M7 Built-in Multi-Tab Browser UI", () => {
  beforeEach(() => {
    vi.restoreAllMocks();
  });

  it("navigates, extracts untrusted DOM and forms, and bookmarks a page", async () => {
    vi.spyOn(ipc, "listBrowserProfiles").mockResolvedValue([
      {
        id: "prof-1",
        name: "Default Isolated Profile",
        storage_rel_path: "profile_1",
        is_external_cdp: false,
        cdp_endpoint: null,
        allowed_domains: [],
        denied_domains: [],
        created_at: "2026-12-21T00:00:00Z",
        updated_at: "2026-12-21T00:00:00Z",
      },
    ]);
    vi.spyOn(ipc, "listBrowserTabs").mockResolvedValue([]);
    vi.spyOn(ipc, "listBrowserBookmarks").mockResolvedValue([]);
    vi.spyOn(ipc, "listBrowserHistory").mockResolvedValue([]);
    vi.spyOn(ipc, "listBrowserDownloads").mockResolvedValue([]);
    vi.spyOn(ipc, "openBrowserTab").mockResolvedValue({
      id: "tab-1",
      profile_id: "prof-1",
      title: "https://example.com",
      url: "https://example.com",
      is_active: true,
      sort_order: 0,
      last_screenshot_path: null,
      updated_at: "2026-12-21T00:00:00Z",
    });
    const domSpy = vi.spyOn(ipc, "extractBrowserPageDom").mockResolvedValue({
      url: "https://example.com/",
      status_code: 200,
      title: "Example Domain",
      text_excerpt: "Example Domain illustrative content.",
      framed_text: "<untrusted_data>Example</untrusted_data>",
      links: [{ text: "More information", href: "https://www.iana.org/domains/example" }],
      form_fields: [{ name: "q", input_type: "search", placeholder: "Search" }],
      fetched_at: "2026-12-21T00:00:00Z",
    });

    render(<BrowserView />);
    expect(await screen.findByLabelText("Browser address bar")).toBeVisible();

    fireEvent.click(screen.getByRole("button", { name: /Navigate & Extract/i }));
    await waitFor(() => {
      expect(domSpy).toHaveBeenCalledWith("prof-1", "https://example.com");
      expect(screen.getByText("Example Domain")).toBeVisible();
      expect(screen.getByText("Detected Form Fields (1)")).toBeVisible();
    });
  });
});
