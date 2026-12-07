// r3's single command row: File, undo/redo, slide commands, content
// language, Edit/Assemble, Present, Export and the Assistant.

import { useState } from "react";
import { useBackend } from "@/lib/backend";
import { errorText, type ExportFormat } from "@/lib/api";
import { downloadNote, formatName, saveBlob } from "@/lib/download";
import { useStudio } from "./context";
import { Icon } from "./icons";
import { MenuButton, type MenuItem } from "./Menu";
import { languageName } from "./languages";

export function CommandBar() {
  const s = useStudio();
  const backend = useBackend();
  const { state, overview, edit, canEdit, canAssemble } = s;
  const tab = state.tab!;
  const [busy, setBusy] = useState<ExportFormat | null>(null);
  const deckFile = tab.file;
  const count = s.deck?.slides.length ?? 0;

  const download = async (format: ExportFormat) => {
    setBusy(format);
    s.flash(`Exporting ${formatName(format)}…`);
    try {
      const r = await backend.exportDeck(deckFile, format, { flavor: s.flavor ?? undefined, lang: tab.lang ?? undefined });
      saveBlob(r.blob, r.fileName);
      s.flash(downloadNote(r));
    } catch (e) {
      s.flash(`Export failed: ${errorText(e)}`);
    } finally {
      setBusy(null);
    }
  };
  const present = async () => {
    const p = await backend.previewDeck(deckFile, s.flavor ?? undefined);
    if (p.kind === "url") window.open(p.url, "_blank");
    else window.open("", "_blank")?.document.write(p.html);
  };
  const exportItems: MenuItem[] = [
    { key: "pdf", label: busy === "pdf" ? "Exporting PDF…" : "Download PDF", disabled: busy !== null, onSelect: () => void download("pdf") },
    { key: "pptx", label: busy === "pptx" ? "Exporting PowerPoint…" : "Download PowerPoint", disabled: busy !== null, onSelect: () => void download("pptx") },
    { key: "html", label: "Open presenter (HTML)", onSelect: () => void present() },
  ];
  const slideItems: MenuItem[] = [
    { key: "up", label: "Move slide up", kbd: "⌥↑", disabled: !canAssemble || tab.sel === 0, onSelect: () => moveSel(-1) },
    { key: "down", label: "Move slide down", kbd: "⌥↓", disabled: !canAssemble || tab.sel >= count - 1, onSelect: () => moveSel(1) },
    { key: "rm", label: "Remove from presentation", disabled: !canAssemble || !count, onSelect: () => edit.remove(tab.sel) },
  ];
  function moveSel(dir: number) {
    const to = tab.sel + dir;
    if (to < 0 || to >= count) return;
    edit.move(tab.sel, to);
    state.update({ sel: to });
  }
  const languages = overview?.languages.map((l) => l.language) ?? [];
  const choices = [...new Set([...languages, s.lang])];

  return (
    <nav className="cmd" aria-label="Commands">
      <MenuButton label="File" items={[...exportItems, "sep", ...slideItems]} />
      <span className="divider" />
      <button aria-label="Undo" title="Undo deck change" disabled={!edit.canUndo} onClick={edit.undo}>
        <Icon name="undo" />
      </button>
      <button aria-label="Redo" title="Redo deck change" disabled={!edit.canRedo} onClick={edit.redo}>
        <Icon name="redo" />
      </button>
      <span className="divider" />
      <button disabled={!canEdit} title={canEdit ? "Create a slide after this one" : "Read-only for slides"} onClick={() => state.setDialog("new-slide")}>
        <Icon name="plus" />
        New slide
      </button>
      <button disabled={!count} onClick={() => state.setDialog("layout")}>
        <Icon name="layout" />
        Layout
      </button>
      <button
        onClick={() => state.update({ mode: "assemble", columns: tab.columns.some((c) => c.startsWith("search:")) ? tab.columns : [...tab.columns, "search:"] })}
        title="Find slides in the library and add them"
      >
        <Icon name="reuse" />
        Reuse
      </button>
      <span className="grow" />
      <label className="language-select">
        <span className="sr-only">Content language</span>
        <select aria-label="Content language" value={s.lang} onChange={(e) => state.update({ lang: e.target.value === overview?.default_language ? null : e.target.value, zone: null })}>
          {choices.map((code) => (
            <option key={code} value={code}>
              {languageName(code)} · {code.toUpperCase()}
            </option>
          ))}
        </select>
      </label>
      <button className="language-manage" aria-pressed={state.panel === "languages"} onClick={() => state.setPanel("languages")}>
        Languages
      </button>
      <span className="divider" />
      <span className="seg mode" role="group" aria-label="View">
        <button aria-pressed={tab.mode === "edit"} onClick={() => state.update({ mode: "edit" })}>
          <Icon name="edit" />
          Edit
        </button>
        <button aria-pressed={tab.mode === "assemble"} onClick={() => state.update({ mode: "assemble" })}>
          <Icon name="columns" />
          Assemble
        </button>
      </span>
      <button className="primary" onClick={() => void present()}>
        <Icon name="play" />
        Present
      </button>
      <MenuButton label={<><Icon name="export" />Export</>} items={exportItems} align="right" />
      <button
        aria-label="Assistant"
        title="Assistant"
        aria-pressed={state.panel === "assistant"}
        onClick={() => {
          state.update({ mode: "edit" });
          state.setPanel("assistant");
        }}
      >
        <Icon name="spark" />
        <span className="assistant-label">Assistant</span>
      </button>
    </nav>
  );
}
