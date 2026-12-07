// The library at a glance (r3's start page): every presentation as a card,
// searchable and sortable by what is known about it.

import { useMemo, useState } from "react";
import { useMutation, useQueryClient } from "@tanstack/react-query";
import { useBackend } from "@/lib/backend";
import { errorText, type DeckOverview } from "@/lib/api";
import { useStudio } from "./context";
import { DeckCard } from "./DeckCard";
import { Icon } from "./icons";

type Sort = "changed" | "date" | "title";

function matches(d: DeckOverview, q: string) {
  if (!q) return true;
  const text = [d.file, d.title, d.description, ...Object.values(d.about), ...d.topics.map((t) => t.name)]
    .filter(Boolean)
    .join(" ")
    .toLowerCase();
  return q.toLowerCase().split(/\s+/).every((w) => text.includes(w));
}

const sorters: Record<Sort, (a: DeckOverview, b: DeckOverview) => number> = {
  changed: (a, b) => (b.changed ?? "").localeCompare(a.changed ?? ""),
  date: (a, b) => (b.about.date ?? "").localeCompare(a.about.date ?? ""),
  title: (a, b) => (a.title ?? a.name).localeCompare(b.title ?? b.name),
};

export function StartView({ loading }: { loading: boolean }) {
  const { overviews, state, canAssemble } = useStudio();
  const [q, setQ] = useState("");
  const [sort, setSort] = useState<Sort>("changed");
  const shown = useMemo(() => overviews.filter((d) => matches(d, q)).sort(sorters[sort]), [overviews, q, sort]);
  return (
    <div className="start">
      <section>
        <div className="start-head">
          <h2>Presentations</h2>
          <input className="search" type="search" placeholder="Search titles, occasions, owners, topics" value={q} onChange={(e) => setQ(e.target.value)} aria-label="Search presentations" />
          <label className="muted small">
            Sort{" "}
            <select value={sort} onChange={(e) => setSort(e.target.value as Sort)}>
              <option value="changed">Last changed</option>
              <option value="date">Date presented</option>
              <option value="title">Title</option>
            </select>
          </label>
        </div>
        {loading ? (
          <p className="muted">Loading the library…</p>
        ) : (
          <div className="deck-grid">
            {shown.map((d) => (
              <DeckCard key={d.file} d={d} onOpen={() => state.open(d.file)} />
            ))}
          </div>
        )}
      </section>
      <aside>
        <h2>Start</h2>
        {canAssemble ? <NewDeck /> : <p className="muted small">Your access is read-only: open a presentation to view or download it.</p>}
        <h2>Library</h2>
        <p className="muted small">
          {overviews.length} presentations. Every slide is a Markdown file you can reuse in any of them; the CLI and agents
          see the same files.
        </p>
      </aside>
    </div>
  );
}

function NewDeck() {
  const backend = useBackend();
  const qc = useQueryClient();
  const { state, flash } = useStudio();
  const [name, setName] = useState("");
  const create = useMutation({
    mutationFn: (n: string) => backend.createPlaylist({ name: n, title: n, slides: [] }),
    onSuccess: async (_, n) => {
      await Promise.all([qc.invalidateQueries({ queryKey: ["playlists"] }), qc.invalidateQueries({ queryKey: ["decks"] })]);
      state.open(n, "assemble");
      setName("");
    },
    onError: (e) => flash(errorText(e)),
  });
  const slug = name.trim().toLowerCase().replace(/[^a-z0-9]+/g, "-").replace(/^-|-$/g, "");
  return (
    <form
      className="stack new-deck"
      onSubmit={(e) => {
        e.preventDefault();
        if (slug) create.mutate(slug);
      }}
    >
      <input className="search" placeholder="New presentation name" value={name} onChange={(e) => setName(e.target.value)} aria-label="New presentation name" />
      <button className="primary" disabled={!slug || create.isPending}>
        <Icon name="plus" />
        New presentation{slug && <span className="muted"> · {slug}.toml</span>}
      </button>
    </form>
  );
}
