// What a Studio role may do. The server enforces it; the UI only hides what
// would be refused.
import type { Role } from "./api";

/** Slide, media, flavor and layout edits. */
export const canEdit = (role: Role) => role === "edit";
/** Saving and building decks (lists of slide references). */
export const canAssemble = (role: Role) => role !== "view";
