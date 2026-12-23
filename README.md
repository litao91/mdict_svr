# mdict_svr

Search your MDict dictionaries in a browser, from the command line, or through
an HTTP API. This Rust server imports `.mdx` entries and `.mdd` resources into
read-only `.qmd` files. One server can search several dictionaries and serve
their illustrations and pronunciation recordings.

The built-in Fluent reader is a Svelte 5 single-page app for desktop and
mobile. The
[native Windows and macOS client](https://github.com/litao91/mdict_client)
uses the same API. Both require a token issued on the server. There is no
registration page.

[Quick start](#quick-start) · [Import dictionaries](#import-dictionaries) ·
[Images and audio](#images-and-audio) · [HTTP API](#http-api) ·
[Full reference](docs/API.md)

## Quick start

You need Rust with Cargo and your own dictionary files. The built-in reader
ships in the server binary. Node.js is only needed to rebuild the
[Fluent reader](#develop-the-fluent-reader) or build the
[alternate interface](#alternate-interface).

Run these Bash commands from the repository root. The `PATH` change applies
to the current shell. In a new terminal, repeat the `export` line or use
`./target/release/mdict_svr` directly.

```bash
cargo build --release --locked
export PATH="$PWD/target/release:$PATH"
mdict_svr --version
```

`--version` (or `-V`) prints the package version and the full Git commit ID
recorded at build time. Builds without Git metadata show `unknown` for the ID.

**If you already have `.qmd` files in `./data`, skip the import.** Otherwise,
put your `.mdx` files and any companion `.mdd` files in `./dictionaries` and run
the following command once.

```bash
mdict_svr import --mdx ./dictionaries --out ./data
```

Generate a token for your device and save it. The CLI displays the token
only once.

```bash
mdict_svr token generate --name laptop
```

Start the server from the same directory. You can reuse the token on
subsequent starts.

```bash
mdict_svr serve --db ./data --addr 127.0.0.1:8080
```

Open [http://127.0.0.1:8080/](http://127.0.0.1:8080/) and paste the token.
For the native client, enter `http://127.0.0.1:8080` as the endpoint, paste the
token, and select **Connect**.

## Use the web reader

Fluent keeps the selected word and dictionary in the URL, for example
`/?word=apple&dict=OALD9`. Bookmark or share that URL to open the same
entry after sign-in. Browser Back and Forward move between lookups without
reloading the page. Leave out `dict` to search all dictionaries.

- Select a dictionary or **All** and type a word. Use the arrow keys to browse
  suggestions or press **Enter** to look up exactly what you typed.
- Click a word in a definition to follow it. The blue return arrow takes you
  back to your search. **Esc** clears the search and shows recent entries.
- Open **Options** (the sliders icon) and turn on **Hover lookup** to preview
  a word without leaving the entry. The same menu lets you copy a definition,
  view the publisher's **Original entry**, or sign out.
- Click an illustration to enlarge it. Click the phonetic spelling to hear the
  first available recording, or choose a speaker button for a specific
  pronunciation, such as **UK** or **US**.

## Import dictionaries

Directory import scans subdirectories and preserves their layout under the
output directory. A typical import produces two files per dictionary.

| Source | Output | Contents |
| --- | --- | --- |
| `English.mdx` | `English.qmd` | Headwords and definitions |
| `English.mdd` | `English.res.qmd` | Images, audio, stylesheets, and other assets |

For a single dictionary, supply the companion file explicitly. Omit `--mdd`
for a text-only dictionary. Use `--res-out` to override the resource filename.

```bash
mkdir -p ./data
mdict_svr import --mdx ./dictionaries/English.mdx \
  --mdd ./dictionaries/English.mdd --out ./data/English.qmd
```

Inspect the metadata or look up an entry offline without a token or a running
server. Offline lookup supports HTML (the default) and Markdown.

```bash
mdict_svr info --db ./data/English.qmd
mdict_svr lookup apple --db ./data/English.qmd --format md
```

The index is immutable. To update a dictionary, import it into a separate
directory and restart the server with the new files. Avoid overwriting files
while the server has them memory-mapped.

### Images and audio

With `--db ./data`, the server scans recursively and pairs `English.qmd`
with `English.res.qmd` by name. If you pass a single file to `--db`, attach
its resources with `--res`. Repeat the two flags to load selected dictionaries
under your own names.

```bash
mdict_svr serve --db english=./data/English.qmd \
  --res english=./data/English.res.qmd
```

If the filenames differ, map the resource file to the dictionary name. For
example, to serve everything in `./data` and attach `Sound_us_uk.res.qmd` to
`Sound.qmd`, run the following command.

```bash
mdict_svr serve --db ./data --res Sound=./data/Sound_us_uk.res.qmd
```

**Missing media?** Check the startup output for `attached resources` or look
for `"has_resources": true` on the dictionary in `GET /dicts`. The reader
shows media when the entry references files present in its resource store.

**Speex recordings won't play?** Dictionaries such as CALD4 use Ogg-Speex
(`.spx`). Install FFmpeg on the server and restart it. The server checks
`--ffmpeg /path/to/ffmpeg`, then `MDICT_FFMPEG`, then `PATH`. When
`GET /dicts` reports `"transcode": true`, the server can convert Speex to WAV
on demand. MP3 playback works without FFmpeg.

## Manage access

Only the CLI can issue or revoke tokens. Give each device a separate name so
you can revoke one device's access independently.

```bash
mdict_svr token generate --name phone
mdict_svr token list
```

Run `mdict_svr token revoke <ID>` with the ID from `token list`. Revocation
also ends that token's browser sessions. Signing out ends only the current
browser session. Sessions expire after 12 hours.

The CLI and server use an embedded Turso database at `./mdict-auth.db` in the
working directory. Keep the database and its sidecar files in a private local
directory. No cloud account is required. If the server reports **no access
tokens**, check that both commands use the same database. You can give them
an absolute path so the working directory no longer matters.

```bash
mkdir -p -m 700 "$HOME/.mdict"
mdict_svr token generate --auth-db "$HOME/.mdict/auth.db" --name desktop
mdict_svr serve --auth-db "$HOME/.mdict/auth.db" --db ./data
```

### Connect from another device

The default address, `127.0.0.1:8080`, accepts local connections only. To
listen on all IPv4 interfaces, start the server with a different bind address.

```bash
mdict_svr serve --db ./data --addr 0.0.0.0:8080
```

Use the server's actual address, for example `http://192.168.1.20:8080`,
in the browser or desktop client. Remote HTTP works directly. **HTTP sends
tokens and session cookies without encryption.** Use an HTTPS reverse proxy
on untrusted networks and preserve the browser's `Origin` header.

## HTTP API

API clients send `Authorization: Bearer <token>` on every request, including
health checks and media downloads. Tokens in URLs are ignored. In a second
Bash terminal, enter your saved token at the prompt. The `no_proxy` setting
keeps these local requests out of any configured HTTP proxy.

```bash
BASE=http://127.0.0.1:8080
export no_proxy="127.0.0.1,localhost,${no_proxy:-${NO_PROXY:-}}"
read -rs -p 'Access token: ' TOKEN
echo
curl -fsS -H "Authorization: Bearer $TOKEN" "$BASE/dicts"
curl -fsS -H "Authorization: Bearer $TOKEN" "$BASE/suggest?q=app&limit=10"
curl -fsS -H "Authorization: Bearer $TOKEN" "$BASE/lookup?word=apple&format=reader"
```

Omit `dict` to search all dictionaries. To search just one, use its `name`
from `/dicts`. For names or words containing spaces, let curl encode the query.

```bash
curl -fsS -G -H "Authorization: Bearer $TOKEN" "$BASE/lookup" \
  --data-urlencode 'dict=English' \
  --data-urlencode 'word=ice cream' \
  --data-urlencode 'format=md'
```

| GET endpoint | Returns |
| --- | --- |
| `/health` | Server status |
| `/dicts` or `/info` | Dictionary names, metadata, resource availability, and decoder status |
| `/lookup?word=apple` or `/word/apple` | Definitions in the requested format |
| `/suggest?q=app` | Prefix matches, with wildcard and optional fuzzy search support |
| `/nearby?word=apple` | Headwords before and after a word in the index |
| `/res/{dict}/{path}` | A dictionary image, recording, or other resource |
| `/transcode/{path}?dict={dict}` | WAV audio when FFmpeg is configured |

For lookups, `format=html` is the default. Use `md` for Markdown, `json` for
HTML wrapped in JSON, or `reader` for structured JSON with styled text runs,
illustrations, and recordings. Each reader section has a dictionary `name`
and arrays of `images` and `audio`. Fetch an item's `path` under
`/res/{name}/{path}`, URL-encoding the name and each path component separately.

A missing or invalid token returns `401` on the API. A missing word or unknown
dictionary returns `404` on lookup. See the [API reference](docs/API.md) for
response examples, content negotiation, and multi-dictionary queries.

## Alternate interface

The [alternate Svelte app](web/src/App.svelte) adds light and dark themes, a command palette,
find-in-entry, pronunciation speed controls, and starred words with Anki,
CSV, and JSON export. To serve it at `/`, install Node.js and npm, then run
these commands from the repository root.

```bash
(cd web && npm ci --replace-registry-host=always && npm run build)
mdict_svr serve --db ./data --web web/dist
```

Both interfaces use the same token database and API. Omit `--web` to return
to the embedded reader.

## Development

### Develop the Fluent reader

The [Fluent components](web/src/fluent/) share the Svelte and Vite toolchain
with the alternate app. Run the Rust server on port 8080, then start Vite
from another terminal.

```bash
cd web
npm ci --replace-registry-host=always
npm run dev:fluent
```

Open [http://localhost:5173/](http://localhost:5173/). Both development
servers use `MDICT_API` to override the default backend URL
`http://127.0.0.1:8080`. Use `npm run dev` for the alternate interface.

After editing Fluent, regenerate the two JavaScript modules in
`src/web/dist/` and include them with the source changes. Cargo embeds
these files, the HTML shell, icon, and stylesheet in the binary. Run the
following commands from the repository root.

```bash
(cd web && npm run build:fluent)
cargo build --release --locked
```

`npm run build` in `web/` builds both interfaces. Only the alternate app
needs the `--web web/dist` flag at runtime.

### Tests

```bash
cargo test --locked
# After installing the optional web dependencies
(cd web && npm test && npm run check)
```

Run the [Fluent browser test](web/scripts/verify-fluent.mjs) against the
default server with CALD4, OALD9, and their resource files. It checks
sign-in, shared links, history, media controls and sign-out on desktop
and mobile. In a second terminal, run the following commands.

```bash
cd web
npx playwright install chromium
export BASE=http://127.0.0.1:8080
read -rs -p 'Test token: ' MDICT_TOKEN
echo
export MDICT_TOKEN
npm run test:fluent
```

For the [alternate browser suite](web/scripts/verify-browser.mjs), start
`just serve-verify` from the repository root with the required dictionaries
and `web/dist` in place. Run `npm run test:browser` or `npm run perf` from
`web/` with the same environment variables.

## Format support

The importer supports MDict v1.x and v2.0, stored, zlib, and LZO1X blocks,
and UTF-8, UTF-16LE, and GB18030 keys. Passcode-protected keyword headers
are unsupported. The server follows `@@@LINK` redirects and preserves multiple
records for a headword. Markdown conversion runs at lookup time and omits
publisher-specific fonts, colours, and layout.

The [packed index](docs/API.md#appendix-a-the-qmd-container) uses a sorted
key table and 64-bit offsets into memory-mapped record data. Binary search
locates a headword before reading its definitions. See the
[MDict support matrix](docs/API.md#appendix-b-mdict-support-matrix) for
encoding and compression details.
