// The sldr Studio, built on the r3 study (design-studio classic-editor-r3):
// document tabs, one command row, Edit and Assemble views, and a side panel
// with Slide, Languages, Assistant and Review. Everything it shows comes from
// the server; everything it changes is written to the library's files.

import { useCallback, useMemo, useState } from "react";
import { useQuery } from "@tanstack/react-query";
import { useBackend } from "@/lib/backend";
import { canAssemble, canEdit } from "@/lib/access";
import type { Chrome } from "../components/chrome";
import { Ctx, entryPaths, type StudioContext } from "./context";
import { useStudioState } from "./state";
import { useDeckEditing } from "./useDeckEditing";
import { TabsBar } from "./TabsBar";
import { CommandBar } from "./CommandBar";
import { EditView } from "./EditView";
import { AssembleView } from "./AssembleView";
import { StartView } from "./StartView";
import { StatusBar } from "./StatusBar";
import { ShareContext, type ShareRequest } from "./share";

export function Studio({ chrome }: { chrome: Chrome }) {
  const backend = useBackend();
  const state = useStudioState();
  const overviews = useQuery({ queryKey: ["decks"], queryFn: backend.decks });
  const playlists = useQuery({ queryKey: ["playlists"], queryFn: backend.playlists });
  const usage = useQuery({ queryKey: ["usageIndex"], queryFn: backend.usageIndex });
  const slides = useQuery({ queryKey: ["slides"], queryFn: backend.slides });
  const titles = useMemo(
    () => new Map((slides.data ?? []).map((s) => [s.relative_path.replace(/\.md$/, ""), (s.metadata.title as string | undefined) ?? null])),
    [slides.data],
  );
  const [toast, setToast] = useState<string | null>(null);
  const [share, setShare] = useState<ShareRequest | null>(null);
  const [versions, setVersions] = useState<Record<string, number>>({});
  const flash = useCallback((text: string) => {
    setToast(text);
    window.setTimeout(() => setToast((t) => (t === text ? null : t)), 4200);
  }, []);

  const tab = state.tab;
  const overview = overviews.data?.find((o) => o.file === tab?.file) ?? null;
  const deck = playlists.data?.find((p) => p.name === overview?.name) ?? null;
  const edit = useDeckEditing(tab?.file ?? null, deck, flash);
  const paths = useMemo(
    () => (tab && deck ? entryPaths(usage.data ?? null, tab.file, deck.slides.length) : []),
    [tab, deck, usage.data],
  );

  const ctx: StudioContext = {
    state,
    role: chrome.role,
    canEdit: canEdit(chrome.role),
    canAssemble: canAssemble(chrome.role),
    overviews: overviews.data ?? [],
    playlists: playlists.data ?? [],
    usage: usage.data ?? null,
    overview,
    deck,
    paths,
    edit,
    flavor: deck?.flavor ?? null,
    lang: tab?.lang ?? overview?.default_language ?? "en",
    flash,
    titleOf: (path) => (path ? (titles.get(path) ?? null) : null),
    version: (path) => (path ? (versions[path] ?? 0) : 0),
    bump: (path) => setVersions((v) => ({ ...v, [path]: (v[path] ?? 0) + 1 })),
  };

  const loading = overviews.isLoading || playlists.isLoading;
  const main = !tab ? (
    <StartView loading={loading} />
  ) : !deck ? (
    <div className="pad muted">{loading ? "Loading…" : `The deck ${tab.file} is not in the library any more.`}</div>
  ) : tab.mode === "assemble" ? (
    <AssembleView />
  ) : (
    <EditView />
  );

  return (
    <Ctx.Provider value={ctx}>
      <ShareContext.Provider value={{ share, setShare }}>
        <div className="r3" data-role={chrome.role}>
          <TabsBar chrome={chrome} />
          {tab && deck && <CommandBar />}
          <main className="work">{main}</main>
          <StatusBar />
          {toast && (
            <div className="toast" role="status">
              {toast}
            </div>
          )}
        </div>
      </ShareContext.Provider>
    </Ctx.Provider>
  );
}
