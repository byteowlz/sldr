// A deck at a glance: its first slide, title, when/where/by whom, which
// languages it exists in, size, reuse and last change. Everything comes from
// the deck overview (derived) and its [about] facts (authored).

import { useSlidePreview } from "@/lib/backend/preview";
import type { DeckOverview } from "@/lib/api";
import { SlideFrame } from "../components/shell";
import { entryPaths, useStudio } from "./context";

const day = (iso?: string | null) => (iso ? iso.slice(0, 10) : null);

export function DeckFacts({ d }: { d: DeckOverview }) {
  const when = [d.about.date, d.about.occasion, d.about.owner].filter(Boolean).join(" · ");
  const tags = [d.about.category, d.about.audience && `for ${d.about.audience}`, d.about.client, d.about.status]
    .filter(Boolean)
    .join(" · ");
  return (
    <>
      <span className="deck-when">{when || <span className="muted">No date, occasion or owner yet</span>}</span>
      {tags && <span className="deck-tags">{tags}</span>}
      <span className="deck-langs" aria-label="Languages">
        {d.languages.map((l) => (
          <span key={l.language} className={`lang-chip ${l.complete ? "" : "partial"}`} title={`${l.slides} of ${d.slides} slides`}>
            {l.language.toUpperCase()}
            {!l.complete && ` ${l.slides}/${d.slides}`}
          </span>
        ))}
      </span>
      <span className="deck-stats muted">
        {d.slides} slide{d.slides === 1 ? "" : "s"}
        {d.shared_slides > 0 && ` · ${d.shared_slides} shared`}
        {d.missing.length > 0 && ` · ${d.missing.length} missing`}
        {day(d.changed) && ` · changed ${day(d.changed)}`}
      </span>
    </>
  );
}

export function DeckCard({ d, onOpen, cover = true }: { d: DeckOverview; onOpen: () => void; cover?: boolean }) {
  const { usage, version } = useStudio();
  const first = entryPaths(usage, d.file, d.entries)[0] ?? null;
  const preview = useSlidePreview(cover ? first : null, { flavor: d.flavor ?? undefined, bust: version(first) });
  return (
    <button className="deck-card" onClick={onOpen} data-deck={d.file} title={`playlists/${d.file}.toml`}>
      {cover && <div className="deck-cover">{first ? <SlideFrame preview={preview.data} className="frame" /> : <div className="frame missing" />}</div>}
      <b className="deck-title">{d.title ?? d.name}</b>
      <DeckFacts d={d} />
    </button>
  );
}
