# mdict_svr — every command you need, in one place. Run `just` to list these.

set shell := ["bash", "-uc"]

# List every recipe in this file
default:
    @just --list

# node ships an npm that always matches its own major version, while the npm on
# PATH can be an ancient one from another toolchain (miniconda's v6 refuses
# Node >=22). Default to the bundled one; override with MDICT_NPM if you must.
npm := env_var_or_default("MDICT_NPM", `
  cli="$(dirname "$(readlink -f "$(command -v node)")")/../lib/node_modules/npm/bin/npm-cli.js"
  if [ -f "$cli" ]; then printf 'node "%s"' "$cli"; else printf npm; fi
`)

# Where the packed dictionaries live, and where to bind the server.
data := env_var_or_default("MDICT_DATA", "./data")
addr := env_var_or_default("MDICT_ADDR", "127.0.0.1:8080")

# ── rust ────────────────────────────────────────────────────────────────────

# Build the debug binary into target/debug/mdict_svr
build:
    cargo build

# Build the optimised binary into target/release/mdict_svr
release:
    cargo build --release

# Rust test suite: container, decoding, lookup, @@@LINK, HTML→MD, web serving
test:
    cargo test

# Clippy and rustfmt, report-only: the tree carries long-standing style diffs
# that are not part of any single change's budget, so neither gates the build.
lint:
    cargo clippy --all-targets
    @echo '── rustfmt ──'
    -cargo fmt --check

# ── dictionaries ────────────────────────────────────────────────────────────

# Import one .mdx (words only) into a packed .qmd
import MDX:
    cargo run --quiet -- import --mdx {{MDX}}

# Import one .mdx together with its companion .mdd resource store
import-res MDX MDD:
    cargo run --quiet -- import --mdx {{MDX}} --mdd {{MDD}}

# Import every .mdx/.mdd under a directory (X.mdx → X.qmd, X.mdd → X.res.qmd)
import-dir DIR:
    cargo run --quiet -- import --mdx {{DIR}}

# Look a word up offline from a packed .qmd (format: html|md)
lookup WORD DB FORMAT="html":
    cargo run --quiet -- lookup {{WORD}} --db {{DB}} --format {{FORMAT}}

# Print a packed .qmd's metadata as JSON
info DB:
    cargo run --quiet -- info --db {{DB}}

# ── serve ──────────────────────────────────────────────────────────────────

# ffmpeg used to convert Ogg-Speex pronunciation audio; empty disables it
ffmpeg := env_var_or_default("MDICT_FFMPEG", "web/node_modules/ffmpeg-static/ffmpeg")

# Serve the HTTP API for every dictionary under $MDICT_DATA (default ./data)
serve: build
    #!/usr/bin/env bash
    args=(--db {{data}} --addr {{addr}})
    [ -x "{{ffmpeg}}" ] && args+=(--ffmpeg "{{ffmpeg}}")
    ./target/debug/mdict_svr serve "${args[@]}"

# Serve the API and the built web UI from one origin (run web-build first)
serve-web: build
    #!/usr/bin/env bash
    args=(--db {{data}} --web web/dist --addr {{addr}})
    [ -x "{{ffmpeg}}" ] && args+=(--ffmpeg "{{ffmpeg}}")
    ./target/debug/mdict_svr serve "${args[@]}"

# Serve as the browser verification does: the Sound store attached explicitly
# (directory scanning skips Sound_us_uk.res.qmd) and Speex transcoding on
serve-verify: build
    #!/usr/bin/env bash
    args=(--db {{data}} --res Sound={{data}}/Sound_us_uk.res.qmd --web web/dist --addr {{addr}})
    [ -x "{{ffmpeg}}" ] && args+=(--ffmpeg "{{ffmpeg}}")
    ./target/debug/mdict_svr serve "${args[@]}"

# The same, optimised. Measure against this one: the debug binary spends five
# times as long in a lookup, which reads as a slow network rather than a slow
# build.
serve-verify-release: release
    #!/usr/bin/env bash
    args=(--db {{data}} --res Sound={{data}}/Sound_us_uk.res.qmd --web web/dist --addr {{addr}})
    [ -x "{{ffmpeg}}" ] && args+=(--ffmpeg "{{ffmpeg}}")
    ./target/release/mdict_svr serve "${args[@]}"

# ── web frontend ────────────────────────────────────────────────────────────

# Install the frontend dependencies
web-install:
    cd web && {{npm}} install

# Dev server on :5173 with a catch-all proxy to the Rust API on :8080
web-dev:
    cd web && {{npm}} run dev

# Run the built-in Fluent reader with live updates and the same API proxy
fluent-dev:
    cd web && {{npm}} run dev:fluent

# Regenerate just the Svelte modules embedded by Cargo
fluent-build:
    cd web && {{npm}} run build:fluent

# Production builds for both the embedded reader and web/dist
web-build:
    cd web && {{npm}} run build

# Frontend unit tests (vitest + jsdom, real records from ./data)
web-test:
    cd web && {{npm}} test

# svelte-check over the whole frontend
web-check:
    cd web && {{npm}} run check

# Headless-Chromium end-to-end pass; needs a running `just serve-verify`
web-test-browser:
    cd web && {{npm}} run test:browser

# Throttled waterfall and reading-loop timings; needs a running server
web-perf:
    cd web && {{npm}} run perf

# ── everything ──────────────────────────────────────────────────────────────

# Build the binary and the frontend bundle
all: web-build build

# Every check: Rust tests, frontend unit tests, type check
verify: test web-test web-check
