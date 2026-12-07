// One slide as the editor needs it: its file, its zone document in the shown
// language, and its rendered preview. Keyed by library path and version, so
// a write reloads all three.

import { useQuery } from "@tanstack/react-query";
import { useBackend } from "@/lib/backend";
import { useSlidePreview } from "@/lib/backend/preview";
import { useStudio } from "./context";

export function useSlide(path: string | null) {
  const backend = useBackend();
  const { flavor, lang, version } = useStudio();
  const v = version(path);
  const detail = useQuery({
    queryKey: ["slideDetail", path, v],
    queryFn: () => backend.slideDetail(path!),
    enabled: !!path,
  });
  const zones = useQuery({
    queryKey: ["zones", path, v, flavor, lang],
    queryFn: () => backend.zones(path!, { flavor: flavor ?? undefined, lang }),
    enabled: !!path,
  });
  const preview = useSlidePreview(path, { flavor: flavor ?? undefined, lang, bust: v });
  return { detail: detail.data ?? null, doc: zones.data ?? null, preview: preview.data, version: v };
}
