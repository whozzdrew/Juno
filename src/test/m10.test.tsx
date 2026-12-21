import { render, screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import { HomeView } from "@/features/home/HomeView";
import { StorageSection } from "@/features/settings/StorageSection";

describe("M10 Polish, Data Export/Wipe & Platform Status", () => {
  it("renders Platform Status v0.1.0 on HomeView with all phases active", () => {
    render(<HomeView />);
    expect(screen.getByText(/Platform Status \(v0\.1\.0\)/i)).toBeInTheDocument();
    expect(screen.getByText(/Local API, CLI & v0\.1\.0 Hardening/i)).toBeInTheDocument();
  });

  it("renders StorageSection cleanly in preview mode", () => {
    render(<StorageSection />);
    expect(screen.getByText(/^Storage$/i)).toBeInTheDocument();
  });
});
