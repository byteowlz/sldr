// Display names for content languages. Codes stay the identity; unknown
// codes show as themselves.
const NAMES: Record<string, string> = {
  en: "English",
  de: "Deutsch",
  fr: "Français",
  es: "Español",
  it: "Italiano",
  nl: "Nederlands",
  pt: "Português",
  pl: "Polski",
  sv: "Svenska",
  da: "Dansk",
};

export const languageName = (code: string) => NAMES[code.toLowerCase()] ?? code.toUpperCase();
