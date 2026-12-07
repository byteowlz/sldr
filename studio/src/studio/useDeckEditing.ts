// Structural edits to one deck (insert, remove, move, flavor). Each change is
// saved at once to the playlist file, with undo and redo for this session.
// A deck is a list of slide references: these edits never change a slide.

import { useRef } from "react";
import { useMutation, useQueryClient } from "@tanstack/react-query";
import type { Playlist } from "@/lib/api";
import { errorText } from "@/lib/api";
import { useBackend } from "@/lib/backend";

type History = { undo: Playlist[]; redo: Playlist[] };

export function useDeckEditing(file: string | null, deck: Playlist | null, onError: (text: string) => void) {
  const backend = useBackend();
  const qc = useQueryClient();
  const history = useRef(new Map<string, History>());
  const h = (): History => {
    const key = file ?? "";
    if (!history.current.has(key)) history.current.set(key, { undo: [], redo: [] });
    return history.current.get(key)!;
  };

  const save = useMutation({
    mutationFn: (next: Playlist) => backend.updatePlaylist(file!, next),
    onMutate: async (next) => {
      await qc.cancelQueries({ queryKey: ["playlists"] });
      qc.setQueryData<Playlist[]>(["playlists"], (all) =>
        all?.map((p) => (p.name === deck?.name ? next : p)),
      );
    },
    onSettled: () => {
      qc.invalidateQueries({ queryKey: ["playlists"] });
      qc.invalidateQueries({ queryKey: ["decks"] });
      qc.invalidateQueries({ queryKey: ["usageIndex"] });
    },
    onError: (e) => onError(`could not save the deck: ${errorText(e)}`),
  });

  const apply = (change: (d: Playlist) => Playlist) => {
    if (!file || !deck) return;
    h().undo.push(deck);
    h().redo = [];
    save.mutate(change(deck));
  };

  const slides = (d: Playlist, edit: (s: string[]) => void) => {
    const s = [...d.slides];
    edit(s);
    return { ...d, slides: s };
  };

  return {
    canUndo: !!file && h().undo.length > 0,
    canRedo: !!file && h().redo.length > 0,
    undo: () => {
      const prev = h().undo.pop();
      if (prev && deck) {
        h().redo.push(deck);
        save.mutate(prev);
      }
    },
    redo: () => {
      const next = h().redo.pop();
      if (next && deck) {
        h().undo.push(deck);
        save.mutate(next);
      }
    },
    insert: (ref: string, at: number) => apply((d) => slides(d, (s) => s.splice(at, 0, ref))),
    remove: (at: number) => apply((d) => slides(d, (s) => s.splice(at, 1))),
    replace: (at: number, ref: string) => apply((d) => slides(d, (s) => s.splice(at, 1, ref))),
    move: (from: number, to: number) =>
      apply((d) =>
        slides(d, (s) => {
          const [x] = s.splice(from, 1);
          s.splice(to, 0, x);
        }),
      ),
    setFlavor: (flavor: string) => apply((d) => ({ ...d, flavor })),
    saving: save.isPending,
  };
}
