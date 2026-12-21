import { render, screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import { HomeView } from "@/features/home/HomeView";
import { StorageSection } from "@/features/settings/StorageSection";

describe("M10 Polish, Data Export/Wipe & Minimal Home", () => {
  it("renders clean minimal HomeView centerpiece and pill composer", () => {
    render(<HomeView />);
    expect(screen.getByText(/Your local-first AI assistant, powered by Juno\./i)).toBeInTheDocument();
    expect(screen.getByPlaceholderText(/Ask Juno anything/i)).toBeInTheDocument();
  });

  it("renders StorageSection cleanly in preview mode", () => {
    render(<StorageSection />);
    expect(screen.getByText(/^Storage$/i)).toBeInTheDocument();
  });
});
