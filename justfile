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

# Server tests for import, search, conversion, access and web serving
test:
    cargo test

# Run the GPUI desktop reader
client:
    cargo run --locked -p mdict_client

# Build the optimised desktop executable into target/release
client-release:
    cargo build --locked --release -p mdict_client

# Package MDict.app and MDict-macOS.zip on macOS
client-macos:
    ./mdict_client/packaging/macos.sh

# Test the desktop reader, its server connection and platform hover code
client-test:
    cargo test --locked -p mdict_client -p mdict-hover

# Run all Rust tests, including desktop tests with their native dependencies
workspace-test:
    cargo test --locked --workspace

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

# Serve the embedded Fluent reader and API
serve: build
    ./target/debug/mdict_svr serve --db "{{data}}" --addr "{{addr}}"

# Install the Svelte toolchain
fluent-install:
    cd fluent && {{npm}} ci

# Run Vite with an API proxy to the Rust server
fluent-dev:
    cd fluent && {{npm}} run dev

# Regenerate the Svelte modules embedded by Cargo
fluent-build:
    cd fluent && {{npm}} run build

fluent-test:
    cd fluent && {{npm}} test

fluent-check:
    cd fluent && {{npm}} run check

# Test against a running server with BASE and MDICT_TOKEN set
fluent-test-browser:
    cd fluent && {{npm}} run test:browser

# ── android ─────────────────────────────────────────────────────────────────
# Needs JDK 17 or 21, Android SDK platform 34 and build tools 34.0.0, with
# ANDROID_HOME set or sdk.dir in android/local.properties.

# Build the debug APK into android/app/build/outputs/apk/debug
android-build:
    cd android && ./gradlew --max-workers=1 :app:assembleDebug

# Build the release APK; signed when MDICT_SIGNING_PROPERTIES is set
android-release:
    cd android && ./gradlew --max-workers=1 :app:assembleRelease

# JVM unit tests for the Android client
android-test:
    cd android && ./gradlew --max-workers=1 :app:testDebugUnitTest

# Re-run JVM tests, including the live-server test when MDICT_TEST_* is set
android-test-integration:
    cd android && ./gradlew :app:testDebugUnitTest --rerun-tasks

# Compose and Keystore tests on a connected device or emulator
android-test-device:
    cd android && ./gradlew --max-workers=1 :app:connectedDebugAndroidTest

# Install the debug APK on a connected device
android-install: android-build
    adb install -r android/app/build/outputs/apk/debug/app-debug.apk

# Remove Android build outputs
android-clean:
    cd android && ./gradlew clean

# Regenerate the embedded modules before building the server
all: fluent-build build

# Full optimised rebuild: Fluent modules, then the locked release server
all-release: fluent-build
    cargo build --release --locked

# Remove Rust build artifacts
clean:
    cargo clean

verify: test fluent-test fluent-check
