// What the Studio shows, never what the library holds: open decks as tabs,
// each tab's view (Edit or Assemble), selection, columns and content
// language. Kept per browser; the files stay the only shared state.

import { useCallback, useEffect, useState } from "react";

export type Mode = "edit" | "assemble";
export type Panel = "slide" | "languages" | "assistant" | "review";
export type Dialog = "new-slide" | "layout" | null;

export interface Tab {
  /** Playlist file stem (what `sldr build <file>` takes). */
  file: string;
  mode: Mode;
  /** Selected slide position in the deck. */
  sel: number;
  /** Selected region on the selected slide. */
  zone: string | null;
  /** Assemble columns: deck file stems, or `search:<query>`. */
  columns: string[];
  /** Content language; null is the deck's default. */
  lang: string | null;
}

const KEY = "sldr:studio:tabs";

function load(): { tabs: Tab[]; active: number } {
  try {
    const raw = JSON.parse(localStorage.getItem(KEY) ?? "") as { tabs?: Tab[]; active?: number };
    const tabs = (raw.tabs ?? []).filter((t) => typeof t.file === "string");
    return { tabs, active: Math.min(raw.active ?? 0, Math.max(0, tabs.length - 1)) };
  } catch {
    return { tabs: [], active: 0 };
  }
}

export function useStudioState() {
  const [{ tabs, active }, set] = useState(load);
  useEffect(() => localStorage.setItem(KEY, JSON.stringify({ tabs, active })), [tabs, active]);
  const [panel, setPanel] = useState<Panel>("slide");
  const [dialog, setDialog] = useState<Dialog>(null);

  const open = useCallback((file: string, mode: Mode = "edit") => {
    set(({ tabs }) => {
      const at = tabs.findIndex((t) => t.file === file);
      if (at >= 0) return { tabs, active: at };
      return { tabs: [...tabs, { file, mode, sel: 0, zone: null, columns: [], lang: null }], active: tabs.length };
    });
  }, []);
  const close = useCallback((i: number) => {
    set(({ tabs, active }) => {
      const next = tabs.filter((_, j) => j !== i);
      return { tabs: next, active: Math.max(0, Math.min(active > i ? active - 1 : active, next.length - 1)) };
    });
  }, []);
  const activate = useCallback((i: number) => set((s) => ({ ...s, active: i })), []);
  const update = useCallback((patch: Partial<Tab>) => {
    set(({ tabs, active }) => ({ tabs: tabs.map((t, i) => (i === active ? { ...t, ...patch } : t)), active }));
  }, []);
  const rename = useCallback((from: string, to: string) => {
    set(({ tabs, active }) => ({ tabs: tabs.map((t) => (t.file === from ? { ...t, file: to } : t)), active }));
  }, []);

  return { tabs, active, tab: tabs[active] ?? null, open, close, activate, update, rename, panel, setPanel, dialog, setDialog };
}

export type StudioState = ReturnType<typeof useStudioState>;
