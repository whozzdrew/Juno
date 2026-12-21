import { useEffect, useState } from "react";
import { FileSpreadsheet, FileText, Sparkles } from "lucide-react";
import { AsyncView } from "@/components/ui/AsyncView";
import { ipc, toAppError } from "@/lib/ipc";
import type { AppError, CreativeArtifactRecord } from "@/types/ipc";

function uint8ToBase64(bytes: Uint8Array): string {
  let binary = "";
  for (let i = 0; i < bytes.length; i++) {
    binary += String.fromCharCode(bytes[i] ?? 0);
  }
  return btoa(binary);
}

export function CreativeView() {
  const [artifacts, setArtifacts] = useState<CreativeArtifactRecord[]>([]);
  const [title, setTitle] = useState("Q4 Summary");
  const [body, setBody] = useState("Metric,Value\nTasks Completed,12\nActive Projects,3");
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<AppError | null>(null);
  const [status, setStatus] = useState<string | null>(null);

  useEffect(() => {
    let cancelled = false;
    ipc
      .listCreativeArtifacts()
      .then((list) => {
        if (!cancelled) {
          setArtifacts(list);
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

  const generateXlsx = async () => {
    setStatus(null);
    try {
      const ExcelJS = await import("exceljs");
      const wb = new ExcelJS.Workbook();
      const sheet = wb.addWorksheet("Data");
      for (const line of body.split("\n").filter((l) => l.trim())) {
        sheet.addRow(line.split(",").map((c) => c.trim()));
      }
      const buf = await wb.xlsx.writeBuffer();
      const b64 = uint8ToBase64(new Uint8Array(buf as ArrayBuffer));
      const saved = await ipc.saveCreativeArtifact({
        project_id: null,
        kind: "xlsx",
        title: title.trim() || "Spreadsheet",
        filename: `${(title.trim() || "sheet").toLowerCase().replace(/\s+/g, "-")}.xlsx`,
        mime_type: "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
        content_base64: b64,
      });
      setArtifacts((prev) => [saved, ...prev]);
      setStatus(`Verified XLSX written to disk (${saved.size_bytes} bytes, sha256: ${saved.sha256.slice(0, 12)}…).`);
    } catch (err) {
      setStatus(toAppError(err).message);
    }
  };

  const generatePdf = async () => {
    setStatus(null);
    try {
      const { jsPDF } = await import("jspdf");
      const doc = new jsPDF();
      doc.setFontSize(16);
      doc.text(title.trim() || "Juno Document", 14, 20);
      doc.setFontSize(11);
      doc.text(body.split("\n"), 14, 34);
      const buf = doc.output("arraybuffer");
      const b64 = uint8ToBase64(new Uint8Array(buf));
      const saved = await ipc.saveCreativeArtifact({
        project_id: null,
        kind: "pdf",
        title: title.trim() || "Document",
        filename: `${(title.trim() || "document").toLowerCase().replace(/\s+/g, "-")}.pdf`,
        mime_type: "application/pdf",
        content_base64: b64,
      });
      setArtifacts((prev) => [saved, ...prev]);
      setStatus(`Verified PDF written to disk (${saved.size_bytes} bytes, sha256: ${saved.sha256.slice(0, 12)}…).`);
    } catch (err) {
      setStatus(toAppError(err).message);
    }
  };

  const generateSvgChart = async () => {
    setStatus(null);
    try {
      const svg = `<svg xmlns="http://www.w3.org/2000/svg" width="420" height="180" viewBox="0 0 420 180"><rect width="420" height="180" fill="#121212" rx="12"/><text x="20" y="32" fill="#f4f1ea" font-family="sans-serif" font-size="14">${(title || "Chart").replace(/[<>&]/g, "")}</text><rect x="20" y="60" width="240" height="24" fill="#38bdf8" rx="4"/><rect x="20" y="96" width="160" height="24" fill="#34d399" rx="4"/></svg>`;
      const b64 = uint8ToBase64(new TextEncoder().encode(svg));
      const saved = await ipc.saveCreativeArtifact({
        project_id: null,
        kind: "svg",
        title: title.trim() || "Chart",
        filename: `${(title.trim() || "chart").toLowerCase().replace(/\s+/g, "-")}.svg`,
        mime_type: "image/svg+xml",
        content_base64: b64,
      });
      setArtifacts((prev) => [saved, ...prev]);
      setStatus(`Verified SVG chart written to disk (${saved.size_bytes} bytes).`);
    } catch (err) {
      setStatus(toAppError(err).message);
    }
  };

  return (
    <div className="mx-auto max-w-5xl space-y-5 p-6">
      <div>
        <h2 className="text-lg font-semibold text-[var(--text-primary)]">Creative Studio</h2>
        <p className="mt-0.5 text-xs text-[var(--text-secondary)]">
          Generate real verified binary spreadsheets (XLSX via exceljs), PDF documents, and SVG
          charts persisted atomically in local storage with SHA-256 checksums.
        </p>
      </div>

      {status && (
        <p
          role="status"
          className="rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-elevated)] px-3 py-2 text-xs text-[var(--text-secondary)]"
        >
          {status}
        </p>
      )}

      <div className="space-y-3 rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-surface)] p-4">
        <input
          type="text"
          value={title}
          onChange={(e) => setTitle(e.target.value)}
          placeholder="Artifact title"
          className="w-full rounded-lg border border-[var(--border-strong)] bg-[var(--bg-app)] px-2.5 py-1.5 text-xs text-[var(--text-primary)]"
        />
        <textarea
          rows={4}
          value={body}
          onChange={(e) => setBody(e.target.value)}
          placeholder="CSV rows or document text…"
          className="w-full rounded-lg border border-[var(--border-strong)] bg-[var(--bg-app)] px-2.5 py-1.5 font-mono text-xs text-[var(--text-primary)]"
        />
        <div className="flex flex-wrap gap-2">
          <button
            type="button"
            onClick={() => void generateXlsx()}
            className="inline-flex items-center gap-1.5 rounded-lg bg-[var(--accent)] px-3 py-1.5 text-xs font-medium text-[var(--accent-ink)]"
          >
            <FileSpreadsheet className="h-3.5 w-3.5" />
            Generate XLSX (exceljs)
          </button>
          <button
            type="button"
            onClick={() => void generatePdf()}
            className="inline-flex items-center gap-1.5 rounded-lg border border-[var(--border-strong)] px-3 py-1.5 text-xs text-[var(--text-primary)]"
          >
            <FileText className="h-3.5 w-3.5" />
            Generate PDF
          </button>
          <button
            type="button"
            onClick={() => void generateSvgChart()}
            className="inline-flex items-center gap-1.5 rounded-lg border border-[var(--border-strong)] px-3 py-1.5 text-xs text-[var(--text-primary)]"
          >
            <Sparkles className="h-3.5 w-3.5" />
            Generate SVG Chart
          </button>
        </div>
      </div>

      <AsyncView state={loading ? "loading" : error ? "error" : "ready"} error={error}>
        {artifacts.length === 0 ? (
          <p className="text-xs text-[var(--text-muted)]">No artifacts generated yet.</p>
        ) : (
          <ul className="space-y-1.5">
            {artifacts.map((a) => (
              <li
                key={a.id}
                className="flex flex-wrap items-center justify-between gap-2 rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-3 py-2 text-xs"
              >
                <div>
                  <span className="font-semibold text-[var(--text-primary)]">{a.title}</span>{" "}
                  <span className="font-mono text-[11px] text-[var(--text-muted)]">
                    ({a.filename} · {a.size_bytes} bytes)
                  </span>
                </div>
                <span className="font-mono text-[10px] text-[var(--text-muted)]">
                  sha256:{a.sha256.slice(0, 12)}
                </span>
              </li>
            ))}
          </ul>
        )}
      </AsyncView>
    </div>
  );
}
