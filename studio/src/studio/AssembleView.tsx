// Assemble (r3): the working deck beside source columns (other decks or a
// library search). Inserting adds a reference to the same slide file; it
// never copies a slide.

import { useState } from "react";
import { useQuery } from "@tanstack/react-query";
import { useBackend } from "@/lib/backend";
import { useSlidePreview } from "@/lib/backend/preview";
import type { DeckOverview } from "@/lib/api";
import { SlideFrame } from "../components/shell";
import { decksUsing, entryPaths, useStudio } from "./context";
import { Icon } from "./icons";
import { DeckCard, DeckFacts } from "./DeckCard";
import { DeckDetailsDialog } from "./Dialogs";

export function AssembleView() {
  const { state, overviews } = useStudio();
  const tab = state.tab!;
  const [adding, setAdding] = useState(false);
  const addable = overviews.filter((o) => o.file !== tab.file && !tab.columns.includes(o.file));
  const closeCol = (i: number) => state.update({ columns: tab.columns.filter((_, j) => j !== i) });
  return (
    <div className="assemble">
      <WorkingColumn />
      {tab.columns.map((c, i) =>
        c.startsWith("search:") ? (
          <SearchColumn key={`search-${i}`} query={c.slice(7)} onQuery={(q) => state.update({ columns: tab.columns.map((x, j) => (j === i ? `search:${q}` : x)) })} onClose={() => closeCol(i)} />
        ) : (
          <SourceColumn key={c} file={c} onClose={() => closeCol(i)} />
        ),
      )}
      <div className="add-col">
        <button aria-expanded={adding} onClick={() => setAdding((a) => !a)}>
          <Icon name="plus" />
          Add column
        </button>
        {adding && (
          <div className="add-col-list">
            <button className="wide" onClick={() => { state.update({ columns: [...tab.columns, "search:"] }); setAdding(false); }}>
              <Icon name="search" />
              Library search
            </button>
            {addable.map((d: DeckOverview) => (
              <DeckCard key={d.file} d={d} cover={false} onOpen={() => { state.update({ columns: [...tab.columns, d.file] }); setAdding(false); }} />
            ))}
          </div>
        )}
      </div>
    </div>
  );
}

function WorkingColumn() {
  const s = useStudio();
  const { state, deck, overview, paths, edit, canAssemble } = s;
  const tab = state.tab!;
  const [details, setDetails] = useState(false);
  return (
    <section className="col working" aria-label="Working presentation">
      <header>
        <div>
          <h3>{overview?.title ?? deck?.name}</h3>
          <span className="col-role saves">Working presentation · saves to playlists/{tab.file}.toml</span>
          {overview && (
            <span className="col-facts">
              <DeckFacts d={overview} />
            </span>
          )}
          <button className="link small" onClick={() => setDetails(true)}>
            {canAssemble ? "Edit details" : "Details"}
          </button>
        </div>
      </header>
      <ol>
        {deck?.slides.map((entry, i) => (
          <SlideCard
            key={`${i}-${entry}`}
            path={paths[i] ?? null}
            label={s.titleOf(paths[i] ?? null) ?? entry}
            index={i}
            on={i === tab.sel}
            onSelect={() => state.update({ sel: i })}
            tools={
              canAssemble && (
                <>
                  <button aria-label="Move up" disabled={i === 0} onClick={() => edit.move(i, i - 1)}>
                    <Icon name="up" />
                  </button>
                  <button aria-label="Move down" disabled={i === deck.slides.length - 1} onClick={() => edit.move(i, i + 1)}>
                    <Icon name="down" />
                  </button>
                  <button aria-label="Remove from presentation" onClick={() => edit.remove(i)}>
                    <Icon name="x" />
                  </button>
                </>
              )
            }
          />
        ))}
      </ol>
      {details && overview && <DeckDetailsDialog d={overview} onClose={() => setDetails(false)} />}
    </section>
  );
}

function useInsert() {
  const { state, deck, edit, canAssemble } = useStudio();
  return canAssemble && deck
    ? (path: string) => {
        const at = Math.min((state.tab?.sel ?? -1) + 1, deck.slides.length);
        edit.insert(path, at);
        state.update({ sel: at });
      }
    : null;
}

function SourceColumn({ file, onClose }: { file: string; onClose: () => void }) {
  const { overviews, usage, state, titleOf } = useStudio();
  const insert = useInsert();
  const d = overviews.find((o) => o.file === file);
  if (!d) return null;
  const paths = entryPaths(usage, file, d.entries);
  return (
    <section className="col" aria-label={d.title ?? d.name}>
      <header>
        <div>
          <h3>{d.title ?? d.name}</h3>
          <span className="col-role">Source · read only</span>
        </div>
        <button className="link" onClick={() => state.open(file)}>
          Open
        </button>
        <button className="icon" aria-label="Close column" onClick={onClose}>
          <Icon name="x" />
        </button>
      </header>
      <ol>
        {paths.map((p, i) => (
          <SlideCard key={`${i}-${p}`} path={p} label={titleOf(p) ?? p ?? "missing"} index={i} flavor={d.flavor ?? null} tools={insert && p && <InsertButton onClick={() => insert(p)} />} />
        ))}
      </ol>
    </section>
  );
}

function SearchColumn({ query, onQuery, onClose }: { query: string; onQuery: (q: string) => void; onClose: () => void }) {
  const backend = useBackend();
  const insert = useInsert();
  const hits = useQuery({ queryKey: ["find", query], queryFn: () => backend.find(query, { limit: 30 }), enabled: query.trim().length > 1 });
  return (
    <section className="col" aria-label="Library search">
      <header>
        <div>
          <h3>Library search</h3>
          <span className="col-role">Read only · inserting adds a reference</span>
        </div>
        <button className="icon" aria-label="Close column" onClick={onClose}>
          <Icon name="x" />
        </button>
      </header>
      <input className="search" autoFocus value={query} placeholder="Search all slides" aria-label="Search all slides" onChange={(e) => onQuery(e.target.value)} />
      <ol>
        {hits.data?.map((h) => {
          const path = h.relative_path.replace(/\.md$/, "");
          return <SlideCard key={path} path={path} label={h.title ?? path} tools={insert && <InsertButton onClick={() => insert(path)} />} />;
        })}
      </ol>
    </section>
  );
}

function InsertButton({ onClick }: { onClick: () => void }) {
  return (
    <button aria-label="Insert after the selected slide in the working presentation" onClick={onClick}>
      Insert
      <Icon name="down" className="rot" />
    </button>
  );
}

function SlideCard({
  path,
  label,
  index,
  on = false,
  flavor,
  onSelect,
  tools,
}: {
  path: string | null;
  label: string;
  index?: number;
  on?: boolean;
  flavor?: string | null;
  onSelect?: () => void;
  tools?: React.ReactNode;
}) {
  const s = useStudio();
  const shown = flavor === undefined ? s.flavor : flavor;
  const preview = useSlidePreview(path, { flavor: shown ?? undefined, lang: s.lang, bust: s.version(path) });
  const shared = decksUsing(s.usage, path).length;
  return (
    <li className={`card ${on ? "on" : ""}`} onClick={onSelect}>
      {path ? <SlideFrame preview={preview.data} className="frame" /> : <div className="frame missing">Missing: {label}</div>}
      <div className="card-meta">
        {index != null && <span className="num">{index + 1}</span>}
        <span className="title">{label}</span>
        {shared > 1 && (
          <span className="shared" title={`Used in ${shared} presentations`}>
            <Icon name="link" />
            {shared}
          </span>
        )}
      </div>
      {tools && <div className="card-tools" onClick={(e) => e.stopPropagation()}>{tools}</div>}
    </li>
  );
}
