// The side panel (r3): Slide, Languages, Assistant and Review. Provenance
// sits next to the thing being edited, not on a separate dashboard.

import { useEffect, useState } from "react";
import { useMutation, useQuery } from "@tanstack/react-query";
import { useBackend } from "@/lib/backend";
import { errorText, type SlideDetail, type ZoneDocument, type ZoneEntry } from "@/lib/api";
import { decksUsing, useStudio } from "./context";
import { useSlide } from "./useSlide";
import { useShare } from "./share";
import { destination, isChrome, zoneKind } from "./zones";
import { languageName } from "./languages";
import { AssistantPanel, ReviewPanel } from "./Proposals";
import { useProposals } from "./useProposals";
import { useSetLayout } from "./useSetLayout";

export function Inspector({ path, sel }: { path: string | null; sel: number }) {
  const { state } = useStudio();
  const proposals = useProposals();
  const tabs: [typeof state.panel, string][] = [
    ["slide", "Slide"],
    ["languages", "Languages"],
    ["assistant", "Assistant"],
    ["review", proposals.length ? `Review (${proposals.length})` : "Review"],
  ];
  return (
    <aside className="side" aria-label="Inspector">
      <div className="side-tabs" role="tablist">
        {tabs.map(([k, label]) => (
          <button key={k} role="tab" aria-selected={state.panel === k} onClick={() => state.setPanel(k)}>
            {label}
          </button>
        ))}
      </div>
      <div className="side-body">
        {state.panel === "slide" && <SlidePanel path={path} sel={sel} />}
        {state.panel === "languages" && <LanguagesPanel path={path} />}
        {state.panel === "assistant" && <AssistantPanel />}
        {state.panel === "review" && <ReviewPanel />}
      </div>
    </aside>
  );
}

function SlidePanel({ path, sel }: { path: string | null; sel: number }) {
  const { state, deck, usage } = useStudio();
  const { detail, doc } = useSlide(path);
  const deckTitle = useStudioTitles();
  if (!path) return <p className="muted pad">This entry matches no slide in the library.</p>;
  const zone = doc?.zones.find((z) => z.name === state.tab?.zone) ?? null;
  const usedIn = decksUsing(usage, path);
  return (
    <div className="pad">
      <div className="inspector-heading">
        <span className="muted small">
          {String(sel + 1).padStart(2, "0")} / {String(deck?.slides.length ?? 0).padStart(2, "0")}
        </span>
        <h2>{(detail?.metadata.title as string | undefined) ?? path}</h2>
        <code>slides/{path}.md</code>
      </div>
      <h3>{zone ? `Selected: ${zone.name}` : "Content"}</h3>
      {zone && doc && detail ? (
        <ZoneField key={`${path}:${zone.name}:${doc.language}:${detail.raw.length}`} path={path} index={sel} zone={zone} doc={doc} detail={detail} />
      ) : (
        <p className="muted small">Click text on the slide to select it.</p>
      )}
      <LayoutChoice path={path} index={sel} current={doc?.layout ?? null} />
      <FlavorChoice />
      <h3>Used in</h3>
      <ul className="used">
        {usedIn.map((file) => (
          <li key={file}>
            {file === state.tab?.file ? (
              <>
                <b>{deckTitle(file)}</b> <span className="muted">(this)</span>
              </>
            ) : (
              <button className="link" onClick={() => state.open(file)}>
                {deckTitle(file)}
              </button>
            )}
          </li>
        ))}
      </ul>
      {usedIn.length > 1 && (
        <p className="muted small">One slide file, {usedIn.length} presentations. Changes ask whether they apply everywhere or only here.</p>
      )}
      {detail && <Source path={path} detail={detail} />}
    </div>
  );
}

function useStudioTitles() {
  const { overviews } = useStudio();
  return (file: string) => {
    const o = overviews.find((d) => d.file === file);
    return o?.title ?? o?.name ?? file;
  };
}

/** Edit one region's text; shared slides ask where the change applies. */
function ZoneField({ path, index, zone, doc, detail }: { path: string; index: number; zone: ZoneEntry; doc: ZoneDocument; detail: SlideDetail }) {
  const backend = useBackend();
  const { canEdit, flavor, bump, flash, usage, state } = useStudio();
  const { setShare } = useShare();
  const [value, setValue] = useState(zone.content ?? "");
  const [error, setError] = useState<string | null>(null);
  const kind = zoneKind(zone);
  const chrome = isChrome(zone);
  const missing = !doc.languages.includes(doc.language);
  const shared = decksUsing(usage, path).length > 1;

  const write = async (target: string) => {
    const base = target === path ? detail.raw : (await backend.slideDetail(target)).raw;
    await backend.editZone(target, zone.name, { value, base, lang: doc.language, flavor: flavor ?? undefined });
    bump(target);
    flash(`Saved ${zone.name} (${doc.language.toUpperCase()}) in ${target}.md`);
  };
  const save = useMutation({
    mutationFn: () => write(path),
    onError: (e) => {
      setError(errorText(e));
      if (/changed since/i.test(errorText(e))) bump(path);
    },
  });
  const submit = () => {
    setError(null);
    if (shared) setShare({ path, index, what: `the ${zone.name}`, run: write });
    else save.mutate();
  };

  if (kind === "flavor") return <p className="muted small">This text comes from the flavor and appears on every slide that uses it. Change it in Flavors.</p>;
  if (kind === "picture") {
    const src = zone.binding.kind === "image" ? zone.binding.src : null;
    return <p className="muted small">Picture{src ? <> · <code>{src}</code></> : null}. Replace it in the Markdown source below.</p>;
  }
  if (!canEdit) return <p className="muted small">Your access is read-only for slides.</p>;
  if (missing) return <p className="muted small">This slide has no {languageName(doc.language)} version; editing is off for the fallback text.</p>;
  const unchanged = value === (zone.content ?? "");
  return (
    <form
      className="zone-form"
      onSubmit={(e) => {
        e.preventDefault();
        if (!unchanged) submit();
      }}
    >
      <p className="muted small">Writes {destination(zone, doc)}.</p>
      <textarea
        autoFocus
        rows={chrome ? 2 : 7}
        value={value}
        aria-label={`${zone.name} text`}
        onChange={(e) => setValue(e.target.value)}
        onKeyDown={(e) => {
          if (e.key === "Escape") state.update({ zone: null });
          const send = (e.metaKey || e.ctrlKey) && e.key === "Enter";
          if ((send || (chrome && e.key === "Enter" && !e.shiftKey)) && !unchanged) {
            e.preventDefault();
            submit();
          }
        }}
      />
      {error && <p className="small error">{error}</p>}
      <div className="row">
        <button className="primary" type="submit" disabled={unchanged || save.isPending}>
          {shared ? "Save…" : "Save"}
        </button>
        <button type="button" onClick={() => state.update({ zone: null })}>
          Cancel
        </button>
        <span className="muted small">{chrome ? "Enter saves" : "⌘/Ctrl+Enter saves"}</span>
      </div>
    </form>
  );
}

function LayoutChoice({ path, index, current }: { path: string; index: number; current: string | null }) {
  const backend = useBackend();
  const { lang, canEdit, state } = useStudio();
  const candidates = useQuery({
    queryKey: ["candidates", path, lang],
    queryFn: () => backend.layoutCandidates(path, { lang, limit: 6 }),
  });
  const setLayout = useSetLayout(path, index);
  return (
    <>
      <h3>Layout</h3>
      <div className="layout-grid">
        {candidates.data?.map((c) => (
          <button
            key={c.layout}
            className={`lay ${c.layout === current ? "on" : ""}`}
            aria-pressed={c.layout === current}
            disabled={!canEdit}
            title={c.hides?.length ? `Hides ${c.hides.join(", ")}` : c.layout}
            onClick={() => c.layout !== current && setLayout(c.layout)}
          >
            {c.layout}
          </button>
        ))}
      </div>
      <button className="link small" onClick={() => state.setDialog("layout")}>
        All layouts with previews
      </button>
    </>
  );
}

function FlavorChoice() {
  const backend = useBackend();
  const { flavor, edit, canAssemble } = useStudio();
  const flavors = useQuery({ queryKey: ["flavors"], queryFn: backend.flavors });
  return (
    <>
      <h3>Deck flavor</h3>
      <p className="muted small">The deck's artwork and colours. Independent of the editor theme.</p>
      <div className="flavor-row">
        {flavors.data?.map((f) => (
          <button
            key={f.name}
            className={`flavor-swatch ${f.name === flavor ? "on" : ""}`}
            aria-pressed={f.name === flavor}
            disabled={!canAssemble}
            title={f.description ?? f.name}
            onClick={() => f.name !== flavor && edit.setFlavor(f.name)}
          >
            <span style={{ background: f.colors?.background ?? undefined, borderColor: f.colors?.accent ?? undefined }}>
              <i style={{ background: f.colors?.accent ?? undefined }} />
            </span>
            {f.display_name ?? f.name}
          </button>
        ))}
      </div>
    </>
  );
}

function Source({ path, detail }: { path: string; detail: SlideDetail }) {
  const backend = useBackend();
  const { canEdit, bump, flash } = useStudio();
  const [raw, setRaw] = useState(detail.raw);
  useEffect(() => setRaw(detail.raw), [detail.raw]);
  const save = useMutation({
    mutationFn: () => backend.saveSlideRaw(path, raw),
    onSuccess: () => {
      bump(path);
      flash(`Saved ${path}.md`);
    },
    onError: (e) => flash(errorText(e)),
  });
  return (
    <details className="source">
      <summary>Markdown source</summary>
      <textarea
        className="source-text"
        value={raw}
        readOnly={!canEdit}
        spellCheck={false}
        rows={16}
        aria-label="Markdown source"
        onChange={(e) => setRaw(e.target.value)}
        onKeyDown={(e) => {
          if ((e.metaKey || e.ctrlKey) && e.key === "s" && raw !== detail.raw) {
            e.preventDefault();
            save.mutate();
          }
        }}
      />
      {canEdit && (
        <div className="row">
          <button disabled={raw === detail.raw || save.isPending} onClick={() => save.mutate()}>
            Save source
          </button>
          <span className="muted small">Plain text in your library, readable by the CLI and any agent.</span>
        </div>
      )}
    </details>
  );
}

function LanguagesPanel({ path }: { path: string | null }) {
  const { overview, state, lang } = useStudio();
  const { doc } = useSlide(path);
  const total = overview?.slides ?? 0;
  return (
    <div className="pad language-panel">
      <h2>Content languages</h2>
      <p className="muted small">Choose the language this presentation is shown, edited and exported in. Editor labels stay English.</p>
      <div className="language-list">
        {overview?.languages.map((l) => (
          <button
            key={l.language}
            className="language-row"
            aria-pressed={l.language === lang}
            onClick={() => state.update({ lang: l.language === overview.default_language ? null : l.language, zone: null })}
          >
            <span>
              {languageName(l.language)}
              <code>{l.language.toUpperCase()}</code>
            </span>
            <span className="muted">
              {l.slides}/{total} slides{l.complete ? "" : " · incomplete"}
            </span>
          </button>
        ))}
      </div>
      {doc && (
        <>
          <h3>This slide</h3>
          <p className="muted small">
            {doc.languages.map((l) => languageName(l)).join(", ")}.{" "}
            {doc.languages.includes(lang)
              ? "Click text on the slide to edit it in the selected language."
              : `No ${languageName(lang)} version yet: the slide shows ${languageName(doc.languages[0])} read-only.`}
          </p>
        </>
      )}
      <details className="source">
        <summary>How languages are stored</summary>
        <p className="muted small">
          One Markdown file per slide: shared layout and media, <code>translations.de</code> for titles and{" "}
          <code>::lang:de::</code> blocks for the body. No language-specific copies.
        </p>
      </details>
    </div>
  );
}
