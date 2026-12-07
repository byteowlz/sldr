// Paste or drop an image onto the slide: it is stored beside the slide
// (`media/`), and a Markdown reference is added to the end of the slide.
// The server never overwrites a file, so a name clash retries with a suffix.

import { useEffect, useState } from "react";
import { useBackend } from "@/lib/backend";
import { ApiError, errorText } from "@/lib/api";
import { BackendError } from "@/lib/backend";
import { isMediaFile, markdownFor, mediaNameFor } from "@/lib/media";
import { useStudio } from "./context";

export function useMediaDrop(path: string | null) {
  const backend = useBackend();
  const { canEdit, bump, flash } = useStudio();
  const [over, setOver] = useState(false);
  const enabled = canEdit && !!path;

  const attach = async (file: File) => {
    if (!path) return;
    for (let attempt = 0; attempt < 5; attempt++) {
      try {
        const stored = await backend.uploadMedia(path, file, { name: mediaNameFor(path, file, attempt) });
        const { raw } = await backend.slideDetail(path);
        await backend.saveSlideRaw(path, `${raw.trimEnd()}\n\n${markdownFor(stored.reference)}\n`);
        bump(path);
        flash(`Added ${stored.reference} to ${path}.md`);
        return;
      } catch (e) {
        const clash = (e instanceof BackendError && e.code === "conflict") || (e instanceof ApiError && e.status === 409);
        if (!clash) {
          flash(`Could not add the image: ${errorText(e)}`);
          return;
        }
      }
    }
  };

  useEffect(() => {
    if (!enabled) return;
    const onPaste = (e: ClipboardEvent) => {
      if ((e.target as HTMLElement).closest("input, textarea")) return;
      const files = [...(e.clipboardData?.files ?? [])].filter(isMediaFile);
      if (!files.length) return;
      e.preventDefault();
      files.forEach((f) => void attach(f));
    };
    window.addEventListener("paste", onPaste);
    return () => window.removeEventListener("paste", onPaste);
  });

  return {
    over,
    handlers: enabled
      ? {
          onDragOver: (e: React.DragEvent) => {
            if ([...e.dataTransfer.types].includes("Files")) {
              e.preventDefault();
              setOver(true);
            }
          },
          onDragLeave: () => setOver(false),
          onDrop: (e: React.DragEvent) => {
            const files = [...e.dataTransfer.files].filter(isMediaFile);
            setOver(false);
            if (!files.length) return;
            e.preventDefault();
            files.forEach((f) => void attach(f));
          },
        }
      : {},
  };
}
