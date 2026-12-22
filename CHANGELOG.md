# Changelog

All notable changes to this project will be documented in this file.

## [Unreleased]

## [0.12.2] - 2026-12-22

### Fixed
- PDF export no longer hangs on decks whose flavor has logos with Chrome 158 or newer: the export page now adds the per-page logos when it loads, instead of when printing starts, which kept Chrome's settle timer from ever running out.

## [0.12.1] - 2026-12-21

### Fixed
- PowerPoint exports with speaker notes now include a notes master (with its own theme), listed in the presentation and linked from every notes slide. Without it, Microsoft PowerPoint could refuse to open decks that LibreOffice and Preview showed fine. Decks built on a PowerPoint template reuse the template's notes master when it has one.
- The AUR package description no longer mentions Slidev.

## [0.12.0] - 2026-12-21

### Added
- Studio rebuilt on the r3 design: document tabs, one command row, Edit and Assemble views, and a side panel with Slide, Languages, Assistant and Review, in the byteowlz 2 look with the Oqto colour tokens. It replaces the Board and Composer screens.
- Studio: edit text on the rendered slide. Click a title, subtitle, body or column; the text is written to the line of Markdown that holds it, in the selected content language (`PUT /api/slides/{name}/zones/{zone}`). Stale files, flavor-owned footers and missing languages are refused rather than overwritten.
- Studio: a slide used in several decks asks whether a change applies everywhere or only in the open deck; "only here" copies the slide for that deck first.
- Studio library page: every deck as a card with date, occasion, owner, category, languages (complete or partial), size, reuse and last change; searchable and sortable.
- Studio: PDF and PowerPoint downloads from the Export menu (`GET /api/export/{deck}`, rendered by `sldr export`, regions that became pictures reported); layout choice from real previews; paste or drop images onto a slide.
- Sharing: optional view-only (`SLDR_VIEW_TOKEN`) and assemble (`SLDR_ASSEMBLE_TOKEN`) tokens next to the edit token; `just studio [ADDR]` builds and serves Studio and API on one origin.
- Deck facts: an optional `[about]` table per playlist (date, occasion, owner, audience, status, category, client); `sldr playlist about` and `PUT /api/decks/{file}/about` change only that table. `sldr playlist overview` and `GET /api/decks` derive languages and their coverage, missing entries, topics, shared slides and git dates.
- Proposals: `sldr proposal ls|add|keep|revert` and `/api/proposals`. Assistants file changes, people keep or revert them; nothing is written until kept. `tools/deck-facts/suggest.py` suggests deck categories and audiences with a TypeSafe decision model and files them as proposals.
- `sldr check [playlist] [--flavor NAME] [--strict]` reports SVG colours that ignore flavor tokens and low-contrast flavor tokens, without changing builds. Six bundled flavor palettes were adjusted to pass.
- `[export] browser` and `[export] browser_timeout_seconds` in `config.toml`.
- Flavors are also read from a system-wide folder (`sldr/flavors` under each `XDG_DATA_DIRS` entry, default `/usr/local/share:/usr/share`), after personal and library flavors, so one installed house style serves every account on a shared host.

### Changed
- Exports prefer Playwright's `chrome-headless-shell` when installed (`CHROME_BIN`, then `[export] browser`, still win).
- `sldr import --apply` and the Studio editor share one set of write rules (`sldr_renderer::edit`); the zone document lists the languages a slide carries.

### Fixed
- Exports no longer hang when the browser does: every headless-browser run (PDF print, screenshots, diagrams) is stopped after the configured timeout (default 120 s) and the export fails with the reason.
- PowerPoint opens decks with speaker notes without offering to repair them (schema-valid notes slides).
- HTML builds keep animated GIF and WebP images animated instead of converting them to a single frame.
- Native and master-backed PowerPoint exports keep every image of a framed strip (one reported picture of the rendered region) instead of silently dropping all but the first.
- The Studio slide stage stays centred at every window and panel size.

## [0.11.0] - 2026-12-01

### Added
- Template-backed PowerPoint export (trx-4s9s.11, ADR-0010): `sldr export <deck> --format pptx --master-map org.map.toml` places slides on a real PowerPoint master's own layouts and placeholder indices, so slides pasted into decks on that master with "Use Destination Theme" keep their layout. The master is copied, never modified (its sha256 is reported); its theme, layouts and artwork stay as they are; its own slides, sections, thumbnail and document metadata are dropped. The map is explicit (sldr layout + zone -> master layout + placeholder idx, optional `fallback`, `positions` for zones without a placeholder, `slide_number`); a map that does not fit fails before anything is written. Edits come back with `sldr import --apply` under `--strict`.
- `sldr master <file.pptx> [--skeleton|--json]`: inventory of a master's slide masters, layouts and placeholders; `--skeleton` prints a map to fill in (nothing pre-mapped).

### Fixed
- Native PPTX export pictures a text zone whose whole content is one `svg` or `html` fence instead of printing its markup as text. The zone is reported `region_raster: baked` (so it needs `--allow-lossy`, like the diagram layouts), import leaves the fence alone, and the fence render fetches nothing from the network. Other code fences, and a fence next to other text in the same zone, still export as text (trx-xcn1).
- `sldr media ls --unused` follows what the renderer loads: `href`/`src` inside `svg` and `html` fences count as a use, references inside fences shown as code do not (trx-qsg9).
- `framed-timeline`: inline markup after the date (`**2001** *A Title*: ...`) stays in one line flow instead of breaking the emphasis onto its own line (trx-62m5).
- A flavor logo with a chosen `width` is no longer capped at 15% of the slide height; logos without a width keep the cap. An explicit `width = "100px"` equals the default and stays capped (trx-50bb).
- `--master-map`: a master layout name shared by several layouts is rejected with the candidate selectors instead of silently picking the last one. `sldr master` lists a `part:` selector per layout, usable in `layout` and `fallback`; unique names keep working (trx-7142).
- `sldr-server --help`, `--version` and unknown arguments exit before any configuration, library, TLS or listener is touched; with no arguments the server starts as before.
- Native PPTX export retains local SVG-only freeform blocks as transparent pictures of their isolated render, with an explicit `baked` loss requiring `--allow-lossy`. Missing/invalid SVGs remain unsupported pictures rather than falsely converted text; neighboring text stays editable (#6).
- Language-tagged slide variants emit semantic HTML `lang` as well as navigation `data-lang`, including freeform blocks; language values are attribute-escaped (#5).
- Overview thumbnails contain a complete, independently fitted slide canvas, including absolute/framed layouts and applicable flavor logos. Resizing preserves the live deck's geometry; preview clones inherit the presentation font instead of the browser's button font (#1).
- Print preparation establishes the page box before `beforeprint` measurements, refits when print media activates, and restores screen state afterward (#3). Centered/end-aligned overflow is measured from its full extent, with correct safe-alignment origins and a refit after fonts load (#4).
- PNG and PPTX raster captures use an explicit pixel canvas, not a viewport shortfall measured in Chrome's unrelated dump-DOM mode. Unexpected screenshot dimensions fail instead of silently cropping authored content (#2).
- Import accepts a zone exported as a text box when its identity proves sldr wrote it, and a master's slide-number field (writer-owned, never written back).

## [0.10.0] - 2026-10-06

### Added
- Freeform blocks: `::block x= y= w= h=::` markdown placed at exact spots on the `freeform` and `framed-freeform` layouts; each block exports to PowerPoint as an editable text box or a picture and imports back (ADR-0012). The escape hatch for the slide no layout fits.
- `framed-rows`: a list as an editorial table (lead left, context right).
- Flavor logos accept layout families (`layouts = ["framed*"]`); diagram bodies (cards, flow, timeline, rows, quote) export as pictures of the render while chrome stays editable.
- `tools/parity`: a harness that recreates real PowerPoint slides in sldr with a pi agent and scores the result visually and for sldr-nativeness.
- `sldr export --format png [--scale N]`: one PNG per slide, per language.
- Native PPTX embeds videos as movies (mp4, m4v, webm, mov) at their zone, shown as the poster frame (`![alt](clip.mp4 "poster.jpg")`); previously a video slide exported empty.
- `source_show_url` (flavor or slide): prints the source URL after its label, in HTML and PowerPoint, so provenance survives print.
- The fidelity report names theme fonts that must be installed on the viewing machine (`font_availability`).
- Browser discovery covers Brave, Arc, Vivaldi, `~/Applications`, and the Playwright and agent-browser caches on macOS; a missing-logo finding now says why.
- `sldr --version` prints the commit and date the binary was built from.
- The presenter reads the language from the URL (`#/de/3` or `?lang=de`) and writes it back, so a language is shareable and scriptable; the device's last choice is the fallback.

### Fixed
- Strict native PPTX export no longer fails on built-in layouts: their scoped CSS is how they are authored, their zones are the contract. A user layout's CSS is still reported.
- The PPTX subheadline placeholder is accent-colored like the HTML.
- Positioned flavor logos default to full opacity (was 0.8, which washed out brand marks); set `opacity` to dim one.
- PDF export names a crashed browser (exit 139) and suggests `CHROME_BIN`.
- Exports (PDF, PNG, PowerPoint pictures) no longer bake a video's control bar into the frame.
- `framed-full`: the source line sat on the footer line; it now sits above it like on every other framed layout.

### Changed
- Image columns of framed image layouts (`.sldr-frame-imgsplit > *`) are flex *columns* (since 0.9.0): `justify-content` places the image vertically, `align-items` horizontally. Images now centre horizontally by default. A flavor that used `justify-content: center` on `.sldr-col-image` for horizontal centring should switch to `align-items: center` (or drop the rule).

## [0.9.1] - 2026-09-29

### Fixed
- Linux release cross-compilation by using the `ring` crypto provider for server TLS and self-signed certificate generation. `v0.9.0` was tagged but its Linux build failed before publication.

## [0.9.0] - 2026-09-29

### Added
- Preservation-aware PPTX export and import for the supported subset: strict loss reports, stable round-trip identities, notes, links, branding, native text and pictures, and `import --apply` for source edits. Diagram regions can be baked while surrounding text stays editable; unsupported layouts use a reported picture fallback. External-deck conversion and arbitrary PowerPoint fidelity are not promised.
- Studio deck board, composer, media paste/drop, and HTTP/Oqto backend integration.
- Zone documents, where-used and full-text find queries, layout-fit candidates, media inventory, and an embedded `sldr skill` for agent authoring.
- Presenter editing in watch mode, HTTPS for the server, additional layouts, and flavor type-scale controls.

### Fixed
- PDF print-unit sizing, PPTX manifest retention after a PowerPoint save, linked sources and chrome in native PPTX, and layout/logo sizing.

## [0.8.0] - 2026-06-23

### Added
- `sldr serve` thumbnail/preview endpoints for a slide-management frontend: `GET /slide/{name}?flavor=X` renders one library slide to self-contained HTML (embed in a scaled iframe for fast, vector, no-rasterization thumbnails), and `GET /layout/{name}?flavor=X` previews a layout from an example slide that uses it (defaults to the `skeleton` lens for a flavor-independent layout picker).
- Layout categories. Every layout now declares a function group and register tags in its own file (`<!-- sldr:category body -->`, `<!-- sldr:tags classic -->`) — author-declared data, not a core heuristic. `sldr ls layouts` groups by category (Title & section / Body / Image / Branded) and shows the register tags (`classic` = predictable placement, `expressive` = dramatic, `branded` = framed chrome); `--json` carries `category` + `tags`. A custom layout self-categorizes the same way. Makes "which layout do I use?" navigable for humans and agents; categories never drive selection.

### Fixed
- The framed copyright footer is now left-aligned with the headline/body/source (it was indented at 7.4% while everything else sits at 4.4%).

## [0.7.0] - 2026-06-21

### Changed
- **Resolution-independent type.** Type and spacing are now sized relative to the *slide* instead of the *viewport*. Lengths that were `Nvw`/`Nvh` (and their `clamp()` readability floors) are now `calc(var(--sldr-u) * N)`, where the presenter sets `--sldr-u`/`--sldr-uh` per slide to 1% of the slide box. A heading is the same fraction of the slide at any display resolution — 1366p, 4K, a projector, and the PDF page all match (verified across viewport sizes). The unit defaults to `1vw`/`1vh`, so type still sizes sensibly with JS off. Converted `base.css`, all layouts, and the bundled flavors; the one tradeoff is that the absolute `clamp()` pixel floors are gone (true proportionality and an absolute minimum size are mutually exclusive).

### Added
- `aspect_lock` playlist option (`[render] aspect_lock = true`). Renders the deck as a centered, letterboxed 16:9 box instead of filling the browser window, so the on-screen slide is the exact shape that exports — browser == projector == PDF. Off by default (fill-window). It's a responsive box, not a fixed pixel canvas.
- `skeleton` flavor — a neutral wireframe lens for showing what a layout *is*, independent of any brand: system fonts (no web-font fetch, renders instantly), grayscale, dashed outlines on the structural regions (content/columns/framed zones/image cells). Pair with the reference deck (`sldr build reference --flavor skeleton`) for the layout catalog, or use it to render fast thumbnails.

## [0.6.1] - 2026-06-19

### Fixed
- Framed headlines no longer collide with a top-corner logo. The headline zone's width is now reserved from the flavor's own logo coordinates — for any logo in the top band (y < 25%) on the right half, the headline stops before its left edge (with a small gap) — so a long headline wraps instead of running under the brand mark. Derived per flavor (via a `--sldr-head-width` token), not hardcoded.

### Added
- Shrink-to-fit body content: if a slide's body overflows its region, the presenter now scales that region down so the content fits — at any viewport size, with no fixed canvas. The body region is scaled directly (transform is visual-only), so the chrome (headline/subheadline/footer/source) and the deck-level logos live in separate elements and are never scaled. Runs on slide change, on resize, and across every page of a PDF export. Only ever shrinks; a slide that already fits is untouched.
- `image-center` layout — a single image shown *whole* (uncropped, `object-fit: contain`), centered on the flavor background, no body text. Fills the gap between `image` (edge-to-edge, fills and may crop) and `feature-image` (forces a caption rail): the layout for a diagram, chart, or screenshot that *is* the slide.
- `framed-figure` layout — the framed-family counterpart of `image-center`: a single whole/centered image in the body with the persistent deck chrome (headline/subheadline/footer + flavor logos/background). For a branded diagram/screenshot slide. (To show logos on it, add `"framed-figure"` to the flavor's `[[logos]]` `layouts` lists.)

### Fixed
- PDF export geometry: PDFs now come out as **frameless 16:9 landscape** pages (one slide per page) instead of portrait Letter with a thick white margin and Chrome's header/footer metadata. The print CSS gained an `@page { size: 1920px 1080px; margin: 0 }` rule, each slide is sized to exactly one page while keeping its on-screen flex layout, and `print-color-adjust: exact` forces the flavor background and colors to print. The 1920×1080 print viewport (rather than a cramped 1280×720) keeps the `vw`/`vh`/`clamp()`-based type close to a maximized-laptop browser, so type stops shrinking and content stops overflowing. (Output is vector, so the larger page costs no sharpness. Full WYSIWYG between an arbitrary browser window and the fixed 16:9 page still requires a fixed slide canvas — tracked separately.)
- `sldr export` now accepts `--lang` (it was silently unsupported) — and `sldr build --pdf` passes the build's `--lang` through. A PDF can't toggle language at view time, so multiple languages export **one file per language** (`deck.de.pdf`, `deck.en.pdf`) rather than a single combined document.
- `sldr export` PDF now **fails loud** when the headless browser exits cleanly but writes no file (e.g. a sandbox/permission denial), surfacing Chrome's own error instead of falsely printing "Success!".
- PDF export now renders **logos on every page**. Logos are a single deck-level overlay (so they don't flicker between slides on screen), which in paged media only landed on the first page. The print-prep step now clones each slide's matching logos (by `data-logo-layouts`) into the slide itself, so every printed page carries exactly its layout's logos. On-screen rendering is unchanged (this runs only in the export/print path).
- The built-in "Source:" chrome label is now localized by `--lang` (e.g. "Quelle:" in German), not just the frontmatter `source` text. It was a hardcoded string in the renderer, so a translated deck kept an English "Source:" prefix. A small shipped label table (en/de/fr/es/it/pt/nl) is resolved by the slide's active language — falling back to the deck default's label, then English — and works for both static `--lang` builds and the live `L` switch. Add a language by appending one row to `SOURCE_LABELS`.

## [0.6.0] - 2026-06-18

### Changed
- Playlist TOML: the rendering-options table is now `[render]` instead of the legacy `[slidev_config]` (a leftover from the pre-rewrite slidev days). Existing playlists with `[slidev_config]` still load — the key is read via a serde alias — and re-saving migrates them to `[render]`. The `SlidevConfig` type alias is removed (`RenderOpts` is the type). Templates, schemas, and examples regenerated.

### Fixed
- Framed chrome (headline/subtitle/source/footer) is now translated by `--lang`, not just the body. Previously `--lang de` swapped the `::lang:de::` body but left the frontmatter-fed chrome in the base language — a German deck kept an English headline. Slides gain an optional per-language `translations:` frontmatter block (the analog of the body's `::lang:xx::`): top-level fields are the default language, `translations.<lang>` overrides the chrome for that language, and an omitted field falls back to the top-level value. A non-default language with chrome but no translation block warns loudly and falls back — never a silent wrong-language headline. Works for both static `--lang` builds and the live `L` switcher (each language is already a full `data-lang` slide section, so no presenter change). trx-2zb8.

## [0.5.0] - 2026-06-17

### Added
- `sldr show layout|flavor <name>` — print the raw source a name resolves to (the authored layout `.html` / flavor `.toml`), honoring the build's resolution order (user library/config dirs override built-ins). Source to stdout (pipeable), origin to stderr, `--json` for both. Fuzzy-matched and fail-loud with the available set. Makes both extension axes legible on a user machine: flavors already lived on disk after `init`, but layouts were binary-only — `show` reads them and reports which copy actually wins (trx-9wqc).
- `builtin_layout_source` / `builtin_layout_names` (sldr-renderer) and `builtin_flavor_files` / `builtin_flavor_slugs` (sldr-cli) accessors backing `show`.

### Fixed
- `sldr watch` now live-reloads flavor and layout edits, not just slides. It watches every dir that feeds a rebuild — all flavor and layout search dirs (library and configured-extra, de-duped) — and re-resolves flavors from disk on each rebuild, so token/background/logo edits take effect instead of rebuilding from the flavor resolved once at startup (trx-ksse).

## [0.4.0] - 2026-05-04

### Added
- Bundled sample deck (`crates/sldr-renderer/samples/sample/`) with 10 placeholder slides covering every major layout — compiled into the binary via `include_str!` (trx-jbpj.1)
- `sldr sample [--flavor X]` CLI command — renders the bundled sample deck against any flavor, opens in browser. Works offline with no slide files (trx-jbpj.1)
- `HtmlRenderer::render_sample(flavor, &[])` public helper in `sldr-renderer` (trx-jbpj.1)
- `Slide::from_str(name, virtual_path, content)` for in-memory slide construction (trx-jbpj.1)
- `sldr serve [--port N]` HTTP daemon for external agents (trx-jbpj.2). Endpoints:
  - `GET /api/health` — version + liveness
  - `GET /api/sample` — bundled markdown sources (agent slide catalog)
  - `GET /sample.html?flavor=X` — sample deck rendered against any flavor
  - `GET /api/flavors`, `GET /api/flavors/{name}` — flavor list + full schema as JSON
  - `GET /api/slides`, `GET /api/slides/{name}` — slide library introspection
  - `POST /api/slides` — create slides from `SlideInputBatch` JSON spec
  - `POST /api/assets` — base64 image upload, returns stable filename
  - `POST /api/build/{skeleton}` — trigger a build, returns output path
- Rich flavor token schema in `crates/sldr-core/src/flavor.rs` — extended from ~10 knobs to ~30 (trx-jbpj.11):
  - `ColorScheme`: surface, surface2, border, border_bright, text_dim, accent_dim, muted
  - `Typography`: heading_weight, body_weight, heading_tracking, body_tracking, heading_leading, body_leading, heading_transform, eyebrow_transform
  - New sections: `Spacing`, `Shape`, `Shadow`, `Motion`, `Decoration`, `Code`
- Per-flavor `flavor.css` escape hatch — loaded automatically alongside `flavor.toml`, inlined after generated tokens. Reserved for visual ideas tokens cannot express (decorative SVGs, magazine layouts, frame ornaments). (trx-jbpj.11)
- `editorial-serif` seed flavor with editorial flourishes via `flavor.css` (trx-jbpj.12):
  - Warm cream paper (#f5f1e8), GT Sectra serif, Solarized-light syntax theme
  - Hairline accent rule above content titles (32×2px), thicker rule above section dividers (48×3px)
  - Mono page numbers (decimal-leading-zero) in bottom-right corner, skipped on cover
  - Italic dim subtitles for cover/section, mono small-caps quote attribution
  - Bullet markers in accent color
- `MarkdownOutput::ContentImage` variant + parsing for `::content::` / `::image::` markers used by image-left/image-right layouts (trx-jbpj.13)
- Honor `[code].syntax_theme` from flavor.toml in renderer — light flavors get light code blocks (trx-jbpj.7)
- `--sldr-atmosphere` token (driven by `decoration.intensity`) — opacity multiplier for the deck-wide background glow. Flat flavors set 0; gradient/dark flavors keep the default

### Changed
- All layouts now use `justify-content: center` for content blocks — title + body flow as one centered composition (visual-explainer / Stripe Press editorial pattern). Title→body gap kept tight (8-20px margin-bottom + 16-28px flex gap). (trx-jbpj.15)
- Cover and section both left-aligned at the same column (was: cover centered, section left). Editorial coherence across hero slides.
- Two-cols layout: title and columns now flow as one centered block with tight 18px gap (was: `align-content: center` pushed cards far below the title).
- Atmospheric backgrounds unified across all slides — was rotating 3 different radial gradients per slide via `:nth-child(3n)`. Now one consistent gradient, opacity-controlled.
- Code-block frame consumes `--sldr-radius`, `--sldr-border-width`, `--sldr-border-style`, `--sldr-shadow-md` (was hardcoded 12px radius + chunky shadow).
- Default presenter nav (`.sldr-nav`) hidden in editorial-serif — replaced by editorial corner page counter.

### Fixed
- Presenter slides ghost/stuck on rapid keypress — `animationend` event doesn't fire when CSS animations are interrupted. Replaced with `setTimeout`-based cleanup that always fires. (trx-jbpj.14)
- `image-left` / `image-right` layouts emitted `::content::` and `::image::` markers as raw text — now parsed into proper column structure. (trx-jbpj.13)
- Cover slide `::after` accent glow no longer overridden by editorial page-number rule (scoped via `:not([data-layout="cover"])`).
- Two-cols `.sldr-columns` width regression — explicit `width: 100%` restored after removing `flex: 1`.

## [0.2.0] - 2026-02-17

### Added
- JSON schema generation for all config files (config.toml, flavor.toml, skeleton.toml)
- Auto-generated example configs with inline documentation and $schema references
- `schema-gen` binary for regenerating schemas and examples from Rust structs
- `just schemas` and `just copy-schemas` recipes
- Schema copy script for publishing to byteowlz/schemas repository
- `JsonSchema` derive on all config, flavor, skeleton, and slidev structs
- IDE autocompletion support via Even Better TOML extension
- `slides derive` command for AI-assisted slide generation from input files
- JSON output support (`--json` flag) for CLI commands
- Skeleton management commands (create, add, remove slides)
- Enhanced fuzzy matching with configurable resolution order
- Bundled default templates
- Background image copying for flavors during presentation build
- GitHub Actions release workflow with Homebrew and AUR publishing
- AGENTS_USE.md usage documentation

### Changed
- Workspace Cargo.toml now explicitly lists crate members
- Improved `ls` command with richer output for slides, skeletons, and flavors
- Better search with metadata and tag filtering

### Fixed
- Correct slidev frontmatter generation for per-slide layouts
- Background image paths resolved correctly during flavor asset copying

## [0.1.1] - 2025-01-30

### Added
- sldr-server crate with HTTP API endpoints for slides, skeletons, flavors, builds, and previews
- Slidev session manager with preview and template edit support
