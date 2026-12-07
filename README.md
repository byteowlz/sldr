# sldr

Modular markdown presentations rendered as self-contained HTML: fully offline, zero runtime services. A single Rust binary produces a presentation directory (browser-native, media as siblings) by default, one inlined HTML file with `--single-file`, or a portable `.sldr` source bundle.

## Check a deck’s theme compatibility

Run `sldr check <playlist>` for diagnostics, or `sldr check <playlist> --flavor <name> --strict` to fail on findings. Without a playlist, `sldr check` checks all library slides and installed flavors. Builds and exports do not run the check.

Use `var(--sldr-…)` for paint in fenced SVG, including `var(--sldr-background)` for text over a solid accent. `currentColor`, `none`, `transparent`, `inherit` and local `url(#id)` paints are supported. For intentionally fixed artwork, add `data-fixed-colors="brand palette"` to its root. Separate Markdown SVG images cannot inherit the slide’s tokens.

The check compares declared flavor colors against their background, including alpha blending: text needs 4.5:1; dim text, accent and secondary need 3:1; bright borders need 1.5:1. This is a token check, not an accessibility audit of the rendered slide.

## What it does

sldr separates **content**, **layout**, and **style** for presentations:

- **Slides** - Individual markdown files with YAML frontmatter
- **Layouts** - Reusable slide structures (cover, two-cols, image-left, etc.)
- **Flavors** - Brand themes (colors, fonts, backgrounds, dark mode overrides)
- **Playlists** - Presentation definitions that reference which slides to include

Build a presentation once, export with different branding. Create a slide once, reuse across presentations.

### Using sldr with AI agents

The canonical guide for driving sldr from a coding agent is the **[`use-sldr` skill](https://github.com/byteowlz/skillissues/tree/main/skills/use-sldr)** in [byteowlz/skillissues](https://github.com/byteowlz/skillissues) — the mental model, effective-use guidance, the full CLI/frontmatter/flavor reference, and worked example decks.

## Architecture

```
+-------------------------------------------------------------+
|                        Slide Library                        |
|  ~/sldr/slides/                                             |
|  +-- intro.md                                               |
|  +-- ai/transformers.md                                     |
|  +-- ai/llm-basics.md                                       |
|  +-- conclusion.md                                          |
+-------------------------------------------------------------+
                              |
                              v
+-------------------------------------------------------------+
|                         Playlist                            |
|  ~/sldr/playlists/my-talk.toml                              |
|  +-----------------------------------------------------+    |
|  | name = "my-talk"                                    |    |
|  | slides = ["intro", "ai/transformers", "conclusion"] |    |
|  | flavor = "acme"                                     |    |
|  +-----------------------------------------------------+    |
+-------------------------------------------------------------+
                              |
                              v
+-------------------------------------------------------------+
|            sldr build my-talk --flavor acme                 |
|                             |                               |
|  pulldown-cmark + syntect + flavor CSS + presenter.js       |
+-------------------------------------------------------------+
                              |
                              v
+-------------------------------------------------------------+
|             ~/sldr/presentations/my-talk/index.html         |
|             (single self-contained file, open in browser)   |
+-------------------------------------------------------------+
```

## Installation

```bash
# Build from source
cargo install --path crates/sldr-cli

# Initialize directories and default config
sldr init --global
```

## Usage

### Create a slide

```bash
sldr new my-slide
sldr new ai/transformers --scaffold two-cols
```

### List and inspect slides, playlists, flavors, layouts

```bash
sldr ls slides
sldr ls playlists
sldr ls flavors
sldr show flavor aurora     # print a flavor's resolved source (the .toml)
sldr show layout framed     # print a layout's resolved source (the .html)
sldr zones my-slide         # what a visual editor sees: regions, bindings, write targets
sldr layouts-for my-slide   # every layout ranked by fit: what it hides, folds, leaves empty
sldr where my-slide         # which decks reference it, last git touch
sldr where --layout framed  # which slides use a layout (blast radius before editing it)
sldr media ls --unused      # media no slide loads (```svg / ```html fences count, code samples do not)
sldr media add my-slide ~/Downloads/chart.png   # store beside the slide, print the reference
sldr skill install          # install the agent skill that matches this binary
```

`ls` lists names; `show` prints the actual source a name resolves to — the authored flavor `.toml` or layout `.html` — honoring the build's resolution order (your library/config dirs override the built-ins). Source goes to stdout (pipeable: `sldr show layout framed > ~/sldr/layouts/mine.html`), the origin to stderr, `--json` for both.

`zones` prints a slide's *zone document*: every region its layout declares (percent box), what fills it (a frontmatter field, a markdown segment with its byte range, an image, or a flavor field), and which file an edit to that region writes to — plus any slide input the layout shows nowhere. Geometry always belongs to the layout; there is no per-slide nudge. It is computed from the files as they stand and never stored, so it is safe to ask before any edit (`--json`, `--layout`, `--flavor`, `--lang`).

### Build a presentation

```bash
sldr build my-talk                       # Build with default flavor
sldr build my-talk --flavor acme         # Build with specific flavor
sldr build my-talk --pdf                 # Build and export to PDF
```

### Dev server with live-reload

```bash
sldr watch my-talk                       # Default port (3030)
sldr watch my-talk --flavor dark --port 8080
```

Watches slide files, playlists, flavors, and layouts for changes (library and configured dirs alike) — flavors are re-read from disk so token/background/logo edits take effect too. Rebuilds and reloads the browser automatically via Server-Sent Events.

### Export

```bash
sldr export my-talk --format pdf                   # PDF via headless Chrome
sldr export my-talk --format pptx --allow-lossy    # editable PowerPoint (native text boxes + pictures)
sldr export my-talk --format pptx --flatten        # one screenshot per slide instead
sldr import my-talk.pptx --apply --dry-run         # what changed in PowerPoint, per slide and zone
sldr import my-talk.pptx --apply                   # write those edits back into the original slides
```

**Browser.** PDF, PNG and pictured regions are rendered by a headless browser: `CHROME_BIN`, else `[export] browser` in `config.toml`, else Playwright's `chrome-headless-shell` when installed (`npx playwright install chromium-headless-shell`, the most reliable choice), else Chrome, Chromium, Edge or Brave. Each browser run is stopped after `[export] browser_timeout_seconds` (default 120) and the export fails with that reason instead of waiting forever.

**PowerPoint round trip.** Native export writes each slide's text as editable text boxes and its images as pictures, and records in the package which slide and zone every element came from. A slide whose layout has no PPTX zones is exported as one picture of the real render (reported, never silent). Strict mode refuses any loss; `--allow-lossy` accepts what the report lists.

Edit the deck in PowerPoint, then `sldr import deck.pptx --apply`: only the zones you changed are written back, each to where it belongs — titles and subtitles to frontmatter (the `translations.<lang>` block when you exported another language), body text into the matching language block and `::left::`/`::content::` segment, a replaced picture into the slide's `media/` with its alt text kept. Zones that came from the flavor (a deck footer) are never written into a slide. Other languages and anything PowerPoint cannot express stay as they were; review with `git diff`. Without `--apply`, `sldr import deck.pptx -o dir` writes fresh slide files instead.

### Add slides to a playlist

```bash
sldr add my-talk "intro, ai/transformers, conclusion"
```

### Open / Preview

```bash
sldr open my-talk           # Open built presentation in browser
sldr preview slide-name     # Quick single-slide preview
```

### Search slides

```bash
sldr search "machine learning"          # ranked: name, title, tags, topic, description, body
sldr search "eval harness" --long       # show where each hit matched, with a body snippet
sldr search agents --tags "AI,intro"
```

Search is full text — body copy included, which is the thing you cannot do across a folder of PowerPoints. Every word of the query has to land somewhere in a slide; title and tag hits rank above body hits; an exact or fuzzy slide *name* match ranks above everything. The same ranking backs the studio finder and `GET /api/find`, so a human, an agent and the UI agree on the order.

## Presenter Shortcuts

The generated HTML includes a full presenter engine:

| Key | Action |
|-----|--------|
| Arrow keys / Space / Enter | Navigate slides |
| O | Overview grid |
| S | Speaker notes window (with timer) |
| F | Fullscreen |
| D | Dark/light mode toggle |
| T | Flavor selector (multi-flavor presentations) |
| E | Edit mode (inline text editing) |
| Ctrl+S (edit mode) | Download modified HTML |
| Home / End | First / last slide |

## Slide Format

Slides are markdown files with YAML frontmatter:

```markdown
---
title: Introduction to Transformers
description: Overview of transformer architecture
tags: [AI, deep-learning, transformers]
topic: Machine Learning
layout: two-cols
---

# Transformers

::left::

The transformer architecture revolutionized NLP...

::right::

- Self-attention mechanism
- Parallel processing
- Scalable to billions of parameters
```

Speaker notes:

```markdown
# My Slide

Content here.

<!-- notes -->
Remember to mention the key insight about attention mechanisms.
```

## Flavors

Flavors define visual theming separate from content:

```toml
# ~/.config/sldr/flavors/acme/flavor.toml
#:schema https://raw.githubusercontent.com/byteowlz/schemas/refs/heads/main/sldr/sldr.flavor.schema.json

name = "acme"
display_name = "ACME Corp"

[colors]
primary = "#179c7d"
secondary = "#005b7f"
background = "#ffffff"
text = "#1f2937"

[dark_colors]
primary = "#2dd4a8"
background = "#0f172a"
text = "#e2e8f0"

[typography]
heading_font = "Inter, sans-serif"
body_font = "Inter, sans-serif"
code_font = "JetBrains Mono, monospace"

[background]
background_type = "color"
value = "#ffffff"
```

## Configuration

```toml
# ~/.config/sldr/config.toml
#:schema https://raw.githubusercontent.com/byteowlz/schemas/refs/heads/main/sldr/sldr.config.schema.json

[config]
scaffold_dir = "~/.config/sldr/scaffolds"
flavor_dir = "~/.config/sldr/flavors"
default_flavor = "default"
dev_port = "3030"            # Port for sldr watch
agent = "opencode"           # AI agent: "opencode", "claude code", "codex"

[presentations]
slide_dir = "~/sldr/slides"
output_dir = "~/sldr/presentations"
playlist_dir = "~/sldr/playlists"

[matching]
threshold = 50.0
max_suggestions = 6
```

### IDE Autocompletion

All config files support JSON Schema validation. Install the **Even Better TOML** extension in VS Code/editors for inline docs, autocompletion, and validation.

Example configs: `examples/config.toml`, `examples/example-flavor.toml`, `examples/example-playlist.toml`

### Regenerating Schemas

```bash
just schemas        # Generate all schemas and examples from Rust types
just copy-schemas   # Copy to byteowlz/schemas repository
```

## Project Structure

```
sldr/
+-- crates/
|   +-- sldr-core/       # Library: config, slides, playlists, flavors, fuzzy matching
|   +-- sldr-renderer/   # HTML compiler: markdown -> self-contained HTML
|   +-- sldr-cli/        # CLI binary (build, watch, export, open, preview, etc.)
|   +-- sldr-server/     # HTTP API for programmatic access
|   +-- schema-gen/      # JSON schema and example config generator
+-- examples/
|   +-- schemas/          # JSON schemas for IDE autocompletion
|   +-- scaffolds/        # Markdown slide scaffolds (30 bundled)
|   +-- config.toml       # Example configuration
|   +-- example-flavor.toml
|   +-- example-playlist.toml
+-- skill/                # AI agent skill for creating presentations
```

## License

MIT
