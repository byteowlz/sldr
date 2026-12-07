// Saving a downloaded deck and describing what the export reported.
import type { ExportFormat, ExportResult } from "./api";

/** Hand a blob to the browser as a file download. */
export function saveBlob(blob: Blob, fileName: string) {
  const url = URL.createObjectURL(blob);
  const a = document.createElement("a");
  a.href = url;
  a.download = fileName;
  document.body.appendChild(a);
  a.click();
  a.remove();
  setTimeout(() => URL.revokeObjectURL(url), 30_000);
}

const plural = (n: number, one: string, many: string) => `${n} ${n === 1 ? one : many}`;

/** One log line for a finished download, naming any reported loss. */
export function downloadNote(r: ExportResult): string {
  const baked = r.fidelity?.baked ?? 0;
  const unsupported = r.fidelity?.unsupported ?? 0;
  const notes = [
    baked ? `${plural(baked, "region", "regions")} became pictures` : "",
    unsupported ? `${plural(unsupported, "element", "elements")} could not be carried over` : "",
  ].filter(Boolean);
  return `downloaded ${r.fileName}${notes.length ? ` · ${notes.join(", ")}` : ""}`;
}

export const formatName = (f: ExportFormat) => (f === "pdf" ? "PDF" : "PowerPoint");
