// Changing a slide that several decks use: the change waits until the user
// says where it applies (r3). "Everywhere" writes the shared file. "Only
// here" first copies the slide for this deck and points this deck's entry
// at the copy, then writes the copy; other decks keep the original.

import { createContext } from "react";
import { useRequiredContext } from "@/lib/required-context";
import { useQueryClient } from "@tanstack/react-query";
import { useBackend } from "@/lib/backend";
import { errorText } from "@/lib/api";
import { useStudio } from "./context";

export interface ShareRequest {
  /** Library path of the shared slide (no `.md`). */
  path: string;
  /** Its position in the open deck. */
  index: number;
  /** What is being changed, for the banner ("the headline"). */
  what: string;
  /** Make the change on the slide at `path`. */
  run: (path: string) => Promise<void>;
}

export const ShareContext = createContext<{
  share: ShareRequest | null;
  setShare: (s: ShareRequest | null) => void;
} | null>(null);

export function useShare() {
  return useRequiredContext(ShareContext, "useShare", "Studio");
}

/** Apply a pending shared change everywhere, or only in the open deck. */
export function useApplyShared() {
  const backend = useBackend();
  const qc = useQueryClient();
  const { state, edit, flash } = useStudio();
  const { setShare } = useShare();

  return async (req: ShareRequest, where: "everywhere" | "here") => {
    try {
      if (where === "everywhere") {
        await req.run(req.path);
      } else {
        const copy = await forkForDeck(backend, req.path, state.tab!.file);
        edit.replace(req.index, copy);
        await req.run(copy);
        flash(`This deck now uses its own copy: ${copy}.md`);
      }
      setShare(null);
      qc.invalidateQueries({ queryKey: ["usageIndex"] });
      qc.invalidateQueries({ queryKey: ["decks"] });
    } catch (e) {
      flash(errorText(e));
    }
  };
}

/** Copy `path` to `<path>-<deck>` (or `-2`, `-3`, ...) beside it; returns the copy's path. */
async function forkForDeck(backend: ReturnType<typeof useBackend>, path: string, deck: string): Promise<string> {
  const original = await backend.slideDetail(path);
  const slash = path.lastIndexOf("/");
  const dir = slash >= 0 ? path.slice(0, slash) : undefined;
  const stem = path.slice(slash + 1);
  for (let n = 1; n < 20; n++) {
    const name = `${stem}-${deck}${n > 1 ? `-${n}` : ""}`;
    try {
      const created = await backend.createSlide(name, dir);
      const copy = created.relative_path.replace(/\.md$/, "");
      await backend.saveSlideRaw(copy, original.raw);
      return copy;
    } catch (e) {
      if (!/exists/i.test(errorText(e))) throw e;
    }
  }
  throw new Error("could not find a free name for the copy");
}
