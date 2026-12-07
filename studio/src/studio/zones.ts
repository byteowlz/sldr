// Reading the zone document for the on-slide editor: what a click on a
// region can do and where its text is written. No rules of its own; it only
// names what the zone document already says.
import type { ZoneDocument, ZoneEntry } from "@/lib/api";

export type ZoneKind = "text" | "flavor" | "picture" | "decoration";

/** What clicking a zone can do, read straight off the zone document. */
export function zoneKind(z: ZoneEntry): ZoneKind {
  if (z.writes?.target === "flavor") return "flavor";
  const b = z.binding.kind;
  if (z.writes?.target === "slide" && (b === "frontmatter" || b === "markdown")) return "text";
  if (z.writes?.target === "slide" && z.name === "footer" && b === "none") return "text";
  if (b === "image") return "picture";
  return "decoration";
}

export const isChrome = (z: ZoneEntry) => z.binding.kind === "frontmatter" || z.name === "footer";

/** One line on where an edit to `z` lands, in the file's own words. */
export function destination(z: ZoneEntry, doc: ZoneDocument): string {
  const own = doc.languages[0] ?? doc.language;
  const path = z.writes?.target === "slide" ? z.writes.path : "";
  if (z.binding.kind === "frontmatter" || z.name === "footer") {
    const field = z.binding.kind === "frontmatter" ? z.binding.field : "footer";
    return doc.language === own ? `${field} in ${path}` : `translations.${doc.language}.${field} in ${path}`;
  }
  if (z.binding.kind === "markdown") {
    const block = doc.languages.length > 1 ? ` of the ${doc.language} block` : "";
    return `the ${z.binding.slot} text${block} in ${path}`;
  }
  return path;
}
