# sldr Studio (frontend)

A web UI for sldr built on the r3 design study (Design Studio
`sldr/classic-editor-r3`): document tabs, one command row, an Edit view and an
Assemble view, and a side panel with Slide, Languages, Assistant and Review.
It talks to the `sldr-server` API (ADR-0009), writes only canonical files, and
runs standalone or inside Oqto. `cargo build` never touches it.

## Run it

```bash
just studio                       # build, then serve Studio + API on 127.0.0.1:4100
SLDR_TLS=1 just studio 0.0.0.0:4100
```

Set `SLDR_API_TOKEN` (and optionally `SLDR_ASSEMBLE_TOKEN`, `SLDR_VIEW_TOKEN`)
first. HTTPS is required off-localhost: browsers treat a tailnet name over
plain HTTP as insecure. `SLDR_TLS=1` makes and reuses a self-signed pair;
`SLDR_TLS_CERT`/`SLDR_TLS_KEY` use a real one.

Development: `SLDR_API_TOKEN=dev sldr-server` and `bun dev` (proxies `/api`).

## What it does

- **Library:** every presentation as a card with its first slide, date,
  occasion, owner, category, audience, the languages it exists in (complete
  or partial), size, reuse and last change. Search and sort by them.
- **Edit:** the slide as the renderer draws it. Click a title, subtitle, body
  or column; the Slide panel names the line it writes (`title in intro.md`,
  `translations.de.title`, `the content text of the de block`) and saves it
  there. Layouts are chosen from previews of the same slide in each layout.
  Paste or drop an image to add it beside the slide.
- **Shared slides:** a change to a slide that several decks use asks where it
  applies. **Everywhere** writes the shared file; **Only in this deck** copies
  the slide for this deck first. A file changed since it was opened is never
  overwritten.
- **Languages:** the content language is chosen in the command row; a slide
  with no version in it is shown read-only in its own language.
- **Assemble:** the working deck beside other decks or a library search.
  Inserting adds a reference to the same slide file. Deck details (date,
  occasion, owner, audience, status, category, client) are edited here.
- **Export:** PDF and PowerPoint downloads made by `sldr export` on the
  server; regions that become pictures in PowerPoint are reported.
- **Assistant and Review:** assistants never write files. They file
  proposals (`sldr proposal add`, e.g. `tools/deck-facts`); a person keeps or
  reverts each one in Review or with `sldr proposal keep|revert`.

## Share with colleagues

| Token | Role | May |
|---|---|---|
| `SLDR_VIEW_TOKEN` | view only | browse, preview, download PDF/PPTX |
| `SLDR_ASSEMBLE_TOKEN` | assemble | also save and build decks, set deck details, keep proposals |
| `SLDR_API_TOKEN` | edit | also change slides, media, flavors and layouts |

Colleagues open the URL and paste their token; the bar shows **View only** or
**Assemble** when their role is limited, and the server refuses anything
beyond it (403). Tokens are shared per role, not personal accounts: keep the
library in git. Serve only a library you may share, on a network you trust.
Inside Oqto the host authenticates instead.

## Layout

- `src/studio/` the Studio: `Studio.tsx` (data and context), `TabsBar`,
  `CommandBar`, `EditView` (rail, stage, regions), `Inspector` (side panel),
  `AssembleView`, `StartView`, `DeckCard`, `Dialogs`, `Proposals`. Hooks in
  `use*.ts`; `share.ts` is the shared-slide scope flow.
- `src/styles/r3.css` the r3 study's CSS scoped to `.r3`, ported once from
  design-studio `8f6f37e`, with Studio additions at the end;
  `src/styles/oqto-tokens.css` is a copy of the generated Oqto tokens (copy
  again, never edit). Fonts: `public/fonts/byteowlz2/` (OFL, see LICENSES.txt).
- `src/sections/Flavors.tsx`, `Layouts.tsx` the flavor and layout editors,
  reached from Library in the tab bar.
- `lib/backend/` the one interface: `http.ts` (sldr-server) and `oqto.ts`
  (Oqto app operations, one id per method). `lib/api-types.ts` is generated
  from the Rust models (`just studio-types`).

Rules: every question the UI asks is a core function first (CLI + API); the
Studio never ranks, resolves or diffs; only the server writes files.
