# sldr-server

Standalone HTTP API with an optional prebuilt Studio frontend. Start it with no
arguments; existing environment-based startup, routes, authentication, TLS and
bind defaults are unchanged. This does not resolve the separate `sldr serve`
entrypoint or choose a canonical Studio launcher (trx-h4xt remains open).

`--help` / `-h` and `--version` / `-V` exit successfully before constructing the
async runtime, reading configuration or library files, resolving TLS, or opening
listeners. Unknown arguments and multiple arguments exit with status 2, also
before startup. Only a single informational flag is accepted; server settings
remain environment-driven. No argument-parser dependency or lockfile change is
needed for this bounded interface.

Version output includes the package version, compile-time git description
(including a dirty marker when applicable), and Cargo target triple. Builds
without git/source history explicitly report unknown provenance. There is no
runtime git lookup or build-version environment override.

## Shared Studio routes

- `PUT /api/slides/{name}/zones/{zone}` with `{value, base, lang?, flavor?}`
  writes one region's text where the zone document says it lives (the rules
  `sldr import --apply` uses, `sldr_renderer::edit`). `base` is the file the
  edit was made against: a changed file answers 409 and writes nothing. A
  flavor-owned region answers 409, a missing language 422. Names never
  fuzzy-match for writes; the file is replaced atomically.
- `GET /api/export/{deck}?format=pdf|pptx[&flavor=][&lang=]` runs `sldr export`
  (`SLDR_BIN`, else the `sldr` beside this binary, else `PATH`) and returns the
  file. PowerPoint uses `--allow-lossy`; its report counts arrive in
  `X-Sldr-Fidelity`. Two exports run at once, each stopped after five minutes.
- `GET /api/session` returns the caller's role.
- `GET /api/decks` lists every deck with derived facts (languages and their
  coverage, slides, missing entries, topics, shared slides, git dates) and its
  `[about]`. `PUT /api/decks/{file}/about` with `{"set": {"owner": "...",
  "date": null}}` sets or removes `[about]` fields only (assemble role).
- `GET/POST /api/proposals`, `POST /api/proposals/{id}/keep|revert`: the
  proposal store (`sldr_core::proposal`, `<data_dir>/proposals`). Filing
  writes no library file; keeping applies the change, reverting discards it.

Roles come from optional tokens (`SLDR_API_TOKEN` edit, `SLDR_ASSEMBLE_TOKEN`
decks and builds, `SLDR_VIEW_TOKEN` read and download). An unknown token is
401, a known token outside its role 403. `router()` (the Oqto mount) carries the
same routes without the token layer; its host authenticates.

## Verification

```sh
cargo check --locked -p sldr-server
cargo test --locked -p sldr-server
```

`tests/studio_api.rs` covers region edits (language placement, stale base,
flavor footer, missing language, fuzzy names, no temporary files left), the
language list and per-language previews, the three roles, and downloads through
a fake `sldr` script (arguments, file, headers, refused names, the CLI's error
reaching the user). It never starts a browser.

`tests/startup_flags.rs` launches only Cargo's freshly built binary, with a
cleared environment, synthetic HOME/XDG paths, a deadline and child cleanup.
A test-owned occupied loopback port prevents even a regressed binary from
exposing a server. Correct outputs/status and an empty temporary tree rule out
startup/config/certificate creation; malformed server settings verify that argv
wins over environment validation. Unix FIFO read traps cover existing config,
private library slides and explicit TLS files. The no-argument probe confirms
that environment-driven server validation still runs. These tests do not claim
to verify live-service behavior, all networking syscalls, or the remaining
canonical-launch/Board integration work in trx-h4xt.
