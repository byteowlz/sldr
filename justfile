# sldr justfile (Rust workspace)

# Default recipe - show help
default:
    @just --list

# === Development ===

# Install the sldr CLI
install:
    cargo install --path crates/sldr-cli

# Install all binaries from workspace
install-all:
    @for crate in $(cargo metadata --no-deps --format-version 1 | jq -r '.packages[] | select(.targets[] | .kind[] == "bin") | .manifest_path | split("/") | .[-2]'); do \
        echo "Installing $crate..."; \
        cargo install --path crates/$crate; \
    done

# Install a specific crate
install-crate CRATE:
    cargo install --path crates/{{CRATE}}

# Uninstall all binaries
uninstall:
    @for crate in $(cargo metadata --no-deps --format-version 1 | jq -r '.packages[] | select(.targets[] | .kind[] == "bin") | .name'); do \
        echo "Uninstalling $crate..."; \
        cargo uninstall $crate 2>/dev/null || true; \
    done

# === Building ===

# Debug build (all crates)
build:
    cargo build --workspace

# Release build (all crates)
build-release:
    cargo build --workspace --release

# Build a specific crate
build-crate CRATE:
    cargo build -p {{CRATE}}

# Build with all features
build-all:
    cargo build --workspace --all-features

# Fast compile check
check:
    cargo check --workspace

# Check a specific crate
check-crate CRATE:
    cargo check -p {{CRATE}}

# Clean build artifacts
clean:
    cargo clean

# === Testing ===

# Run all tests
test:
    cargo test --workspace

# Run tests for a specific crate
test-crate CRATE:
    cargo test -p {{CRATE}}

# Run tests with all features
test-all:
    cargo test --workspace --all-features

# Run tests verbosely
test-v:
    cargo test --workspace -- --nocapture

# Run a specific test
test-one TEST:
    cargo test --workspace {{TEST}}

# Synthetic PDF geometry proof (installed Chrome; uv supplies pinned test tools)
check-print:
    mkdir -p target/interop
    cargo run -q -p sldr-renderer --example print_fixture -- target/interop/print.html
    uv run scripts/check-print.py target/interop/print.html target/interop/print

# Real-browser export regressions (new private output dir + open font directory)
check-rendering OUT FONT_DIR:
    cargo build -p sldr-cli
    uv run scripts/check-rendering.py "{{OUT}}" --font-dir "{{FONT_DIR}}"

# Optional-provider contracts with fake executables (no office apps or Poppler required)
check-parity:
    uv run tools/parity/test.py

# Opt-in real renderers + metric equivalence (PPTX PDF CONFIG WORDCRAFT_XTASK OUTPUT)
[positional-arguments]
check-parity-real +ARGS:
    uv run tools/parity/check_real.py "$@"

# Explicit multi-engine evidence; arguments are forwarded to parity.py matrix
[positional-arguments]
parity-matrix +ARGS:
    uv run tools/parity/parity.py matrix "$@"

# Prepare the original synthetic fixture for the optional DeckCraft parity spike
probe-deckcraft-prepare OUT FONT_DIR:
    uv run docs/pptx-spike/deckcraft-probe/prepare.py "{{OUT}}" --font-dir "{{FONT_DIR}}"

# Score existing Chrome/DeckCraft/LibreOffice PDFs using a pinned WordCraft comparator
probe-deckcraft-score OUT WORDCRAFT_XTASK:
    uv run docs/pptx-spike/deckcraft-probe/measure.py "{{OUT}}" --wordcraft-xtask "{{WORDCRAFT_XTASK}}"

# === Code Quality ===

# Format all code
fmt:
    cargo fmt --all

# Check formatting
fmt-check:
    cargo fmt --all -- --check

# Run clippy on all crates
clippy:
    cargo clippy --workspace -- -D warnings

# Alias for clippy
lint: clippy

# Clippy on a specific crate
clippy-crate CRATE:
    cargo clippy -p {{CRATE}} -- -D warnings

# Auto-fix clippy warnings
fix:
    cargo clippy --workspace --fix --allow-dirty

# Run all checks
check-all: fmt-check clippy test

# === Documentation ===

# Generate docs for all crates
docs:
    cargo doc --workspace --no-deps

# Generate and open docs
docs-open:
    cargo doc --workspace --no-deps --open

# Docs for a specific crate
docs-crate CRATE:
    cargo doc -p {{CRATE}} --no-deps --open

# === Dependencies ===

# Update all dependencies
update:
    cargo update

# Check for outdated dependencies
outdated:
    cargo outdated --workspace

# === Workspace Info ===

# List all crates in workspace
list:
    @cargo metadata --no-deps --format-version 1 | jq -r '.packages[] | "\(.name) (\(.version))"'

# List binary crates
list-bins:
    @cargo metadata --no-deps --format-version 1 | jq -r '.packages[] | select(.targets[] | .kind[] == "bin") | .name'

# List library crates
list-libs:
    @cargo metadata --no-deps --format-version 1 | jq -r '.packages[] | select(.targets[] | .kind[] == "bin") | .name'

# === Release ===

# Release build and show binary sizes
release: build-release
    @echo "Binary sizes:"
    @find target/release -maxdepth 1 -type f -perm +111 ! -name "*.d" -exec ls -lh {} \; 2>/dev/null || true

# Tag and push a release
release-tag VERSION:
    git tag v{{VERSION}}
    git push --tags

# Set up GitHub secrets for automated releases (requires byt)
setup-secrets:
    byt secrets setup sldr

# Install to /usr/local/bin (system-wide)
install-system:
    #!/usr/bin/env bash
    set -euo pipefail
    
    just install
    
    for bin in sldr sldr-server; do
      src="$HOME/.cargo/bin/$bin"
      if [[ ! -x "$src" ]]; then
        src="$(command -v "$bin" || true)"
      fi
      if [[ -z "${src:-}" ]] || [[ ! -x "$src" ]]; then
        echo "warning: $bin not found"
        continue
      fi
      
      dst="/usr/local/bin/$bin"
      
      # If destination exists and is identical, skip.
      if [[ -e "$dst" ]] && cmp -s "$src" "$dst"; then
        echo "$bin: already up to date"
        continue
      fi
      
      sudo install -m 0755 "$src" "$dst"
      echo "$bin: installed to $dst"
    done

# === sldr specific ===

# Generate JSON schemas for all config files
schemas:
    cargo run --bin schema-gen

# Refresh the vendored agent skill from byteowlz/skillissues (embedded by `sldr skill`)
sync-skill src="../skillissues/skills/use-sldr":
    cp {{src}}/SKILL.md {{src}}/REFERENCE.md {{src}}/EXAMPLES.md crates/sldr-cli/assets/skill/use-sldr/

# Regenerate the studio's TypeScript API types from the Rust models
studio-types: schemas
    cd studio && bun run types

# Copy schemas to byteowlz/schemas repository
copy-schemas:
    ./scripts/copy_config_schema.sh

# Run the CLI in development mode
run *ARGS:
    cargo run -p sldr-cli -- {{ARGS}}

# Start the sldr server (development)
serve:
    cargo run -p sldr-server

# Start the sldr server (release)
serve-release:
    cargo run -p sldr-server --release

# Export SLDR_API_TOKEN, and optionally SLDR_ASSEMBLE_TOKEN / SLDR_VIEW_TOKEN, first;
# add SLDR_TLS=1 when ADDR is not loopback. Sharing guide: studio/README.md.
# Build the Studio and serve it with the API on one origin
studio ADDR="127.0.0.1:4100":
    cd studio && bun install --frozen-lockfile && bun run build
    cargo build --release -p sldr-cli -p sldr-server
    SLDR_STUDIO_DIR="{{justfile_directory()}}/studio/dist" SLDR_SERVER_ADDR="{{ADDR}}" target/release/sldr-server
