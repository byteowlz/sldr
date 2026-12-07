// Changing a slide's layout writes its `layout:` field; a slide several
// decks use first asks where the change applies (see share.ts).

import { useBackend } from "@/lib/backend";
import { errorText } from "@/lib/api";
import { decksUsing, useStudio } from "./context";
import { useShare } from "./share";

/** Change a slide's layout; shared slides ask where it applies. */
export function useSetLayout(path: string, index: number) {
  const backend = useBackend();
  const { usage, bump, flash } = useStudio();
  const { setShare } = useShare();
  return (layout: string) => {
    const write = async (target: string) => {
      const d = await backend.slideDetail(target);
      await backend.saveSlideMeta(target, { ...d.metadata, layout });
      bump(target);
      flash(`Layout of ${target}.md is now ${layout}.`);
    };
    if (decksUsing(usage, path).length > 1) setShare({ path, index, what: "the layout", run: write });
    else write(path).catch((e) => flash(errorText(e)));
  };
}
