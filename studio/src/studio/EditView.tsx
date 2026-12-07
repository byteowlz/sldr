// Edit view (r3): slide rail, the slide as the renderer draws it with its
// regions on top, and the side panel.

import { useEffect } from "react";
import { useSlidePreview } from "@/lib/backend/preview";
import { SlideFrame } from "../components/shell";
import type { ZoneDocument } from "@/lib/api";
import { decksUsing, useStudio } from "./context";
import { Icon } from "./icons";
import { useSlide } from "./useSlide";
import { Inspector } from "./Inspector";
import { useApplyShared, useShare } from "./share";
import { zoneKind } from "./zones";
import { languageName } from "./languages";
import { NewSlideDialog, LayoutDialog } from "./Dialogs";
import { useMediaDrop } from "./useMediaDrop";

export function EditView() {
  const { state, deck, paths, canAssemble, edit } = useStudio();
  const tab = state.tab!;
  const count = deck?.slides.length ?? 0;
  const sel = Math.min(tab.sel, Math.max(0, count - 1));
  const path = paths[sel] ?? null;

  useEffect(() => {
    const keys = (e: KeyboardEvent) => {
      const t = e.target as HTMLElement;
      if (t.closest("input, textarea, select, [contenteditable]")) return;
      const dir = e.key === "ArrowDown" || e.key === "ArrowRight" ? 1 : e.key === "ArrowUp" || e.key === "ArrowLeft" ? -1 : 0;
      if (!dir) return;
      const to = sel + dir;
      if (to < 0 || to >= count) return;
      e.preventDefault();
      if (e.altKey && canAssemble) edit.move(sel, to);
      state.update({ sel: to, zone: null });
    };
    window.addEventListener("keydown", keys);
    return () => window.removeEventListener("keydown", keys);
  });

  return (
    <div className="edit">
      <Rail sel={sel} />
      <Stage path={path} sel={sel} />
      <Inspector path={path} sel={sel} />
      {state.dialog === "new-slide" && <NewSlideDialog after={sel} />}
      {state.dialog === "layout" && path && <LayoutDialog path={path} index={sel} />}
    </div>
  );
}

function Rail({ sel }: { sel: number }) {
  const { state, deck, paths, usage, canEdit } = useStudio();
  return (
    <aside className="thumbs" aria-label="Slides">
      <div className="pane-head">
        Slides <span className="muted">{deck?.slides.length ?? 0}</span>
      </div>
      <ol className="thumb-list" role="listbox" aria-label="Slides in this presentation">
        {deck?.slides.map((entry, i) => (
          <Thumb
            key={`${i}-${entry}`}
            index={i}
            entry={entry}
            path={paths[i] ?? null}
            on={i === sel}
            shared={decksUsing(usage, paths[i] ?? null).length}
            onSelect={() => state.update({ sel: i, zone: null })}
          />
        ))}
      </ol>
      {canEdit && (
        <div className="thumb-foot">
          <button className="wide" onClick={() => state.setDialog("new-slide")}>
            <Icon name="plus" />
            New slide
          </button>
        </div>
      )}
    </aside>
  );
}

function Thumb({
  index,
  entry,
  path,
  on,
  shared,
  onSelect,
}: {
  index: number;
  entry: string;
  path: string | null;
  on: boolean;
  shared: number;
  onSelect: () => void;
}) {
  const { flavor, lang, version, titleOf } = useStudio();
  const preview = useSlidePreview(path, { flavor: flavor ?? undefined, lang, bust: version(path) });
  return (
    <li className={`thumb ${on ? "on" : ""}`} role="option" aria-selected={on} onClick={onSelect} data-entry={entry}>
      <span className="num">{index + 1}</span>
      <div className="thumb-preview">
        {path ? (
          <SlideFrame preview={preview.data} className="frame" />
        ) : (
          <div className="frame missing">Missing: {entry}</div>
        )}
        <span className="thumb-title">{titleOf(path) ?? path ?? entry}</span>
      </div>
      {shared > 1 && (
        <span className="shared" title={`Same slide file in ${shared} presentations`}>
          <Icon name="link" />
          {shared}
        </span>
      )}
    </li>
  );
}

function Stage({ path, sel }: { path: string | null; sel: number }) {
  const { state, deck, overview, usage, lang } = useStudio();
  const { share, setShare } = useShare();
  const applyShared = useApplyShared();
  const { doc, preview } = useSlide(path);
  const media = useMediaDrop(path);
  const tab = state.tab!;
  const usedIn = decksUsing(usage, path);
  if (!deck?.slides.length) {
    return (
      <section className="stage empty-stage">
        <div className="empty-card">
          <h2>This presentation has no slides yet</h2>
          <p className="muted">Reuse slides you already have, or create a new one.</p>
          <div className="row">
            <button onClick={() => state.update({ mode: "assemble", columns: [...tab.columns, "search:"] })}>
              <Icon name="reuse" />
              Reuse slides
            </button>
          </div>
        </div>
      </section>
    );
  }
  const missingLanguage = doc && !doc.languages.includes(lang);
  return (
    <section className="stage" aria-label={`Slide ${sel + 1}`}>
      <div className="canvas-meta">
        <span>
          {overview?.title ?? deck.name} <span className="muted">/</span> {String(sel + 1).padStart(2, "0")}
        </span>
        <span className="grow" />
        <span className="muted">{doc?.layout ?? ""}</span>
        {usedIn.length > 1 && (
          <button className="shared" title={usedIn.join(", ")} onClick={() => state.setPanel("slide")}>
            <Icon name="link" />
            Shared in {usedIn.length} decks
          </button>
        )}
      </div>
      {share && share.path === path && (
        <div className="banner share" role="alert">
          <span>
            <Icon name="link" />
            This slide is used in <b>{usedIn.length} presentations</b>. Where should the change to {share.what} apply?
          </span>
          <span className="grow" />
          <button className="primary" onClick={() => void applyShared(share, "everywhere")}>
            Everywhere ({usedIn.length})
          </button>
          <button onClick={() => void applyShared(share, "here")}>Only in {overview?.title ?? deck.name}</button>
          <button onClick={() => setShare(null)}>Cancel</button>
        </div>
      )}
      {missingLanguage && doc && (
        <div className="banner language-missing" role="status">
          <span>
            <b>{languageName(lang)} is missing on this slide.</b> Showing {languageName(doc.languages[0])} as a read-only
            fallback.
          </span>
        </div>
      )}
      <div className={`canvas-wrap ${media.over ? "dropping" : ""}`} {...media.handlers}>
        <div className="canvas" data-slide={path ?? ""}>
          {path ? <SlideFrame eager preview={preview} className="frame" /> : <div className="frame missing">This entry matches no slide.</div>}
          {doc && <Regions doc={doc} selected={tab.zone} onSelect={(z) => { state.update({ zone: z }); state.setPanel("slide"); }} />}
        </div>
      </div>
    </section>
  );
}

function Regions({ doc, selected, onSelect }: { doc: ZoneDocument; selected: string | null; onSelect: (zone: string) => void }) {
  return (
    <div className="zones" aria-label="Regions of this slide">
      {doc.zones.map((z) => {
        const kind = zoneKind(z);
        if (kind === "decoration") return null;
        const [x, y, w, h] = z.box;
        const label = kind === "text" ? `Select ${z.name}` : kind === "flavor" ? `${z.name}: from the flavor` : `${z.name}: picture`;
        return (
          <button
            key={z.name}
            type="button"
            data-zone={z.name}
            data-kind={kind}
            className={`zone zone-${kind} ${selected === z.name ? "on" : ""}`}
            style={{ left: `${x}%`, top: `${y}%`, width: `${w}%`, height: `${h}%` }}
            title={label}
            aria-label={label}
            onClick={() => onSelect(z.name)}
          />
        );
      })}
    </div>
  );
}
