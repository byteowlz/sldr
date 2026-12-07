// Everything the Studio's parts share: view state, the library as the server
// reports it, the open deck, the caller's role and a way to tell the user
// something. One provider in Studio.tsx; parts read it with useStudio().

import { createContext } from "react";
import { useRequiredContext } from "@/lib/required-context";
import type { DeckOverview, Playlist, Role, UsageIndex } from "@/lib/api";
import type { StudioState } from "./state";
import type { useDeckEditing } from "./useDeckEditing";

export interface StudioContext {
  state: StudioState;
  role: Role;
  canEdit: boolean;
  canAssemble: boolean;
  overviews: DeckOverview[];
  playlists: Playlist[];
  usage: UsageIndex | null;
  /** The open deck: its overview, playlist and library path per entry. */
  overview: DeckOverview | null;
  deck: Playlist | null;
  paths: (string | null)[];
  edit: ReturnType<typeof useDeckEditing>;
  /** Flavor the deck renders with (the deck's, else the library default). */
  flavor: string | null;
  /** Content language shown; the deck default when the tab has none. */
  lang: string;
  flash: (text: string) => void;
  /** Slide title by library path (no `.md`), from the slide list. */
  titleOf: (path: string | null) => string | null;
  /** Bumped after a write so previews of that slide reload. */
  version: (path: string | null) => number;
  bump: (path: string) => void;
}

export const Ctx = createContext<StudioContext | null>(null);

export function useStudio(): StudioContext {
  return useRequiredContext(Ctx, "useStudio", "Studio");
}

/** Library path (no `.md`) for each entry of deck `file`, as the server resolved it. */
export function entryPaths(usage: UsageIndex | null, file: string, count: number): (string | null)[] {
  const out: (string | null)[] = Array.from({ length: count }, () => null);
  for (const [path, refs] of Object.entries(usage?.slides ?? {})) {
    for (const r of refs) if (r.name === file && r.position <= count) out[r.position - 1] = path.replace(/\.md$/, "");
  }
  return out;
}

/** Decks (file stems) that use the slide at `path`. */
export function decksUsing(usage: UsageIndex | null, path: string | null): string[] {
  if (!path) return [];
  const refs = usage?.slides[`${path}.md`] ?? usage?.slides[path] ?? [];
  return [...new Set(refs.map((r) => r.name))];
}
