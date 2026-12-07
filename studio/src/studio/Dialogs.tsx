// Dialogs (r3 style): new slide, layout with real previews, deck details.

import { useState, type ReactNode } from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { useBackend } from "@/lib/backend";
import { useSlidePreview } from "@/lib/backend/preview";
import { errorText, type DeckOverview } from "@/lib/api";
import { SlideFrame } from "../components/shell";
import { useStudio } from "./context";
import { Icon } from "./icons";
import { useSetLayout } from "./useSetLayout";

function Dialog({ title, onClose, children, narrow = false }: { title: string; onClose: () => void; children: ReactNode; narrow?: boolean }) {
  return (
    <>
      <div className="scrim" onClick={onClose} />
      <div className={`dialog ${narrow ? "narrow" : ""}`} role="dialog" aria-modal="true" aria-label={title} onKeyDown={(e) => e.key === "Escape" && onClose()}>
        <header>
          <h2>{title}</h2>
          <button className="icon" aria-label="Close" onClick={onClose}>
            <Icon name="x" />
          </button>
        </header>
        {children}
      </div>
    </>
  );
}

export function NewSlideDialog({ after }: { after: number }) {
  const backend = useBackend();
  const qc = useQueryClient();
  const { state, paths, edit, flash, deck } = useStudio();
  const layouts = useQuery({ queryKey: ["layouts"], queryFn: backend.layouts });
  const near = paths[after] ?? null;
  const [dir, setDir] = useState(near?.includes("/") ? near.slice(0, near.lastIndexOf("/")) : state.tab!.file);
  const [title, setTitle] = useState("");
  const [layout, setLayout] = useState("framed");
  const close = () => state.setDialog(null);
  const slug = title.trim().toLowerCase().replace(/[^a-z0-9]+/g, "-").replace(/^-|-$/g, "");
  const create = useMutation({
    mutationFn: async () => {
      const made = await backend.createSlide(slug, dir || undefined);
      const path = made.relative_path.replace(/\.md$/, "");
      await backend.saveSlideMeta(path, { ...made.metadata, title: title.trim(), layout });
      return path;
    },
    onSuccess: (path) => {
      const at = deck?.slides.length ? after + 1 : 0;
      edit.insert(path, at);
      state.update({ sel: at, zone: "headline" });
      qc.invalidateQueries({ queryKey: ["slides"] });
      close();
    },
    onError: (e) => flash(errorText(e)),
  });
  return (
    <Dialog title="New slide" onClose={close} narrow>
      <form className="stack form" onSubmit={(e) => { e.preventDefault(); if (slug) create.mutate(); }}>
        <label>Title<input autoFocus value={title} onChange={(e) => setTitle(e.target.value)} placeholder="What this slide says" /></label>
        <label>Folder in the library<input value={dir} onChange={(e) => setDir(e.target.value)} /></label>
        <label>
          Layout
          <select value={layout} onChange={(e) => setLayout(e.target.value)}>
            {layouts.data?.map((l) => <option key={l.name} value={l.name}>{l.name}</option>)}
          </select>
        </label>
        <p className="muted small">Creates <code>slides/{dir ? `${dir}/` : ""}{slug || "…"}.md</code> and adds it after slide {after + 1}.</p>
        <div className="row">
          <button className="primary" disabled={!slug || create.isPending}>Create slide</button>
          <button type="button" onClick={close}>Cancel</button>
        </div>
      </form>
    </Dialog>
  );
}

export function LayoutDialog({ path, index }: { path: string; index: number }) {
  const backend = useBackend();
  const { state, lang, canEdit } = useStudio();
  const candidates = useQuery({ queryKey: ["candidates", path, lang, "all"], queryFn: () => backend.layoutCandidates(path, { lang, limit: 12 }) });
  const setLayout = useSetLayout(path, index);
  const close = () => state.setDialog(null);
  return (
    <Dialog title="Layout" onClose={close}>
      <p className="muted small">The same slide in each layout, best fit first. {canEdit ? "Click one to use it." : "Read-only for slides."}</p>
      <div className="layout-previews">
        {candidates.data?.map((c) => (
          <LayoutPreview key={c.layout} path={path} layout={c.layout} current={c.current} note={c.hides?.length ? `hides ${c.hides.join(", ")}` : c.empty?.length ? `leaves ${c.empty.join(", ")} empty` : ""} disabled={!canEdit} onPick={() => { if (!c.current) setLayout(c.layout); close(); }} />
        ))}
      </div>
    </Dialog>
  );
}

function LayoutPreview({ path, layout, current, note, disabled, onPick }: { path: string; layout: string; current: boolean; note: string; disabled: boolean; onPick: () => void }) {
  const { flavor, lang } = useStudio();
  const preview = useSlidePreview(path, { flavor: flavor ?? undefined, layout, lang });
  return (
    <button className={`lay-preview ${current ? "on" : ""}`} aria-pressed={current} disabled={disabled} onClick={onPick}>
      <SlideFrame preview={preview.data} className="frame" />
      <span>{layout}{current && " · current"}</span>
      {note && <span className="muted small">{note}</span>}
    </button>
  );
}

const FIELDS: [keyof DeckOverview["about"], string, string][] = [
  ["date", "Date presented", "date"],
  ["occasion", "Occasion", "text"],
  ["owner", "Owner / presenter", "text"],
  ["audience", "Audience", "text"],
  ["category", "Category", "text"],
  ["client", "Client / project", "text"],
];

export function DeckDetailsDialog({ d, onClose }: { d: DeckOverview; onClose: () => void }) {
  const backend = useBackend();
  const qc = useQueryClient();
  const { canAssemble, flash } = useStudio();
  const [values, setValues] = useState<Record<string, string>>(() => Object.fromEntries([...FIELDS.map(([k]) => [k, d.about[k] ?? ""]), ["status", d.about.status ?? ""]]));
  const save = useMutation({
    mutationFn: () => {
      const set = Object.fromEntries(Object.entries(values).map(([k, v]) => [k, v.trim() || null]));
      return backend.updateAbout(d.file, set);
    },
    onSuccess: () => {
      qc.invalidateQueries({ queryKey: ["decks"] });
      flash(`Saved the details of ${d.title ?? d.name}.`);
      onClose();
    },
    onError: (e) => flash(errorText(e)),
  });
  return (
    <Dialog title={`Details · ${d.title ?? d.name}`} onClose={onClose} narrow>
      <form className="stack form" onSubmit={(e) => { e.preventDefault(); save.mutate(); }}>
        <fieldset disabled={!canAssemble}>
          {FIELDS.map(([key, label, type]) => (
            <label key={key}>
              {label}
              <input type={type} value={values[key]} onChange={(e) => setValues((v) => ({ ...v, [key]: e.target.value }))} />
            </label>
          ))}
          <label>
            Status
            <select value={values.status} onChange={(e) => setValues((v) => ({ ...v, status: e.target.value }))}>
              <option value="">Not set</option>
              <option value="draft">Draft</option>
              <option value="presented">Presented</option>
              <option value="archived">Archived</option>
            </select>
          </label>
        </fieldset>
        <p className="muted small">Stored in <code>[about]</code> of playlists/{d.file}.toml; nothing else in the file changes.</p>
        {canAssemble && (
          <div className="row">
            <button className="primary" disabled={save.isPending}>Save details</button>
            <button type="button" onClick={onClose}>Cancel</button>
          </div>
        )}
      </form>
    </Dialog>
  );
}
