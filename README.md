# mdict_svr

Import [MDict](https://en.wikipedia.org/wiki/MDict) dictionaries (`.mdx` words,
`.mdd` resources) into a packed, memory-mapped, binary-searchable index, then
serve a **token-protected dictionary page** and an HTTP API with HTML, Markdown and JSON output.

Written in Rust, async with **tokio** + **axum**. The MDX/MDD reader is
implemented from scratch (MDict v1.x and v2.0: UTF-16LE/UTF-8/GB18030 keys,
zlib **and LZO1X** blocks, RIPEMD128 keyword-index obfuscation).

Full request/response reference: **[docs/API.md](docs/API.md)**.

## The packed index (`qmd`)

Modeled on qingjian's `Dictionary`: two byte arenas (keys, record payloads) plus
a key-sorted index table (binary search) and a parallel slot table, all in one
file that is `mmap`'d read-only. Unlike qingjian's `u16`/`u32` fields, offsets and
lengths here are **64-bit**, so a single record can be an arbitrarily large HTML
page and the arena can exceed 4 GiB.

```
[0..128)  header: magic "QMD1", counts, section offsets/lengths
TEXT      record payloads (streamed to disk during import)
KEYS      normalized keys, sorted ascending
INDX      KeyIndex[24] { key_start:u64, first_slot:u64, key_len:u32, slot_count:u32 }
SLOT      Slot[24]     { text_start:u64, text_len:u64, kind:u32, _pad:u32 }
META      JSON metadata (title, description, counts, ...)
```

Lookup = binary search `INDX` by normalized key, then read the slot run and slice
`TEXT`. Search cost is independent of record size; big payloads are touched only
on a hit. Duplicate headwords are supported via `slot_count`.

## Build

```bash
cargo build --release
./target/release/mdict_svr --version
```

`--version` and `-V` print the package version and the full Git commit ID
recorded at build time. Builds without Git metadata show `unknown` for the ID.

## Import

```bash
# a single dictionary (words only); -o is optional (defaults to <source>.qmd)
mdict_svr import --mdx oxfordPrimary.mdx -o dict.qmd

# words + resources (images/css/js referenced by the HTML)
mdict_svr import --mdx oxfordPrimary.mdx --mdd oxfordPrimary.mdd \
    -o dict.qmd --res-out res.qmd

# a whole directory: recursively import every .mdx/.mdd under it.
# X.mdx -> X.qmd, sibling X.mdd -> X.res.qmd, mirroring subpaths.
# -o is the output directory (defaults to the input directory).
mdict_svr import --mdx /path/to/dicts -o /var/lib/mdict
```

`import` streams records, so a multi-hundred-MB `.mdd` imports without loading it
all into RAM. In single-file mode the resource output defaults to
`<out stem>.res.qmd`; `--mdd`/`--res-out` are single-file only (directory mode
pairs `.mdx`/`.mdd` by name automatically). The output naming matches what
`serve --db <dir>` discovers, so you can import a directory and serve it directly.

## Look up offline

```bash
mdict_svr lookup apple --db dict.qmd --format html
mdict_svr lookup apple --db dict.qmd --format md
```

## Grant access

Generate a token before starting the server. Only the CLI can issue tokens.
There is no registration or HTTP token management endpoint.

```bash
mdict_svr token generate --name laptop
mdict_svr token list
```

Save the token when it appears. The optional name and token ID let you identify
it later. To revoke access, run `mdict_svr token revoke <ID>` with the ID from
`token list`. Revoking a token invalidates its browser sessions too.

The CLI and server share an embedded Turso database, `mdict-auth.db` in the
working directory. Use the same `--auth-db /absolute/path/auth.db` for both if
you run them from different directories. Keep the database and its sidecar files
in a private directory on local storage. No cloud credentials are needed.
Dictionary data stays in the read-only `.qmd` files. Offline commands are unchanged.

## Serve

Serve one or more dictionaries. Each `--db` is `NAME=PATH`, a bare `PATH` to a
`.qmd` (name defaults to the file stem), **or a directory** — a directory is
scanned recursively and every `*.qmd` under it is served: `X.qmd` becomes a
dictionary named `X`, and `X.res.qmd` is attached as its resource store. Attach
resources explicitly with `--res NAME=PATH` (or a directory).

```bash
# a single dictionary
mdict_svr serve --db dict.qmd --addr 127.0.0.1:8080

# every dictionary under a directory (words + their *.res.qmd resources)
mdict_svr serve --db /var/lib/mdict --addr 127.0.0.1:8080

# several dictionaries, each with its own resources
mdict_svr serve \
    --db oxford=dict.qmd     --res oxford=res.qmd \
    --db collins=collins.qmd --res collins=collins.res.qmd \
    --addr 127.0.0.1:8080
```

Open [the dictionary page](http://127.0.0.1:8080/) and paste the token.
Choose a dictionary tab or **All**, then type a word to see matches. Use the
arrow keys to browse matches and Enter for an exact lookup. Click any word
in the definition to follow it, or use the blue return arrow to go back.
Escape clears the search and shows recent entries from this page.

Click an illustration to enlarge it. When recordings are available, click
the phonetic spelling to hear the first recording or use the speaker buttons
to choose a pronunciation. The reader loads media from the entry's own
`.res.qmd` file. For Speex recordings such as CALD4, install FFmpeg on the
server or pass `--ffmpeg /path/to/ffmpeg`.

The sliders menu lets you enable **Hover lookup** in the reading pane, copy a
definition, switch to the publisher's **Original entry**, or sign out.
Your dictionary and hover preferences stay in this browser. Sign out to end
the browser session.
Sessions expire after 12 hours. To serve the dictionary on your network, run
`mdict_svr serve --db ./data --addr 0.0.0.0:8080` and open
`http://<server-ip>:8080/` from another device. HTTP sends the token and
session cookie without encryption. Use an HTTPS reverse proxy on untrusted
networks. Both modes require a token to sign in.

### HTTP API

Send `Authorization: Bearer <token>` on every API request, including health
checks and resources. The examples use the shell variable `TOKEN`. To enter a
saved token in Bash, run `read -rs -p 'Access token: ' TOKEN`. Tokens in URLs
are ignored.

| Method & path                             | Description                                                       |
| ----------------------------------------- | ----------------------------------------------------------------- |
| `GET /lookup?word=<w>&dict=<name>&format=html\|md\|json\|reader` | Definition of `<w>`. `dict` optional; `format` defaults to `html`. |
| `GET /word/<w>?dict=<name>&format=html\|md\|json\|reader`        | Same, word in the path.                                    |
| `GET /suggest?q=<partial>&dict=<name>&limit=<n>` | Headwords that start with `<partial>` (as-you-type autocomplete); JSON. |
| `GET /res/<dict>/<path>`                  | A resource from that dictionary's `.mdd` (correct `Content-Type`)  |
| `GET /<path>`                             | Asset fallback: serves a root-relative resource referenced by a definition |
| `GET /dicts`                              | JSON list of loaded dictionaries and their metadata                |
| `GET /info`                               | Alias for `/dicts`                                                 |
| `GET /health`                             | Liveness                                                           |

Definitions are rewritten on the fly so their assets and links work in a browser:
`sound://X` and `file://X` → `/res/<dict>/X`, `entry://W` → `/lookup?word=W`, and
a `<base href="/">` is injected so scheme-less refs (`src="txbapple.jpg"`,
`/media/…/fruit.jpg`) resolve at the origin root and are served by the asset
fallback from the `.mdd`.

When `dict` is omitted, **all** dictionaries are searched in the order they were
given:

* one match → that dictionary's definition is returned as-is;
* several matches → they are concatenated, labeled per dictionary (`<section
  data-dict="name">` in HTML, `# name` in Markdown).

`except=<name>` leaves a dictionary out of an all-dictionary search, and may be
repeated. The web UI uses it to ask for the dictionary it wants to paint first on
its own, and everything else in a single follow-up request, instead of one
request per dictionary; a response to a request carrying `except` is always
wrapped per dictionary, so one match is still attributable.

Either way the responding dictionary name(s) are in the `X-Dictionary` response
header. `format` may also be implied by `Accept: text/markdown` or
`Accept: application/json`. Markdown is produced by converting the stored HTML at
query time (in a blocking task), so the database keeps a single source of truth.
`format=reader` returns [styled text sections](docs/API.md#reader-formatreader) for the web reader.
`format=json` wraps the same HTML in a JSON envelope
(`{"word","format","dictionaries","html"}`) for programmatic clients. A missing
word returns `404` JSON; an unknown `dict` returns `404` JSON.

```bash
curl -H "Authorization: Bearer $TOKEN" 'http://127.0.0.1:8080/dicts'
curl -H "Authorization: Bearer $TOKEN" 'http://127.0.0.1:8080/lookup?word=apple&format=md'          # search all
curl -H "Authorization: Bearer $TOKEN" 'http://127.0.0.1:8080/lookup?word=apple&format=json'        # JSON envelope
curl -H "Authorization: Bearer $TOKEN" 'http://127.0.0.1:8080/lookup?word=apple&dict=oxford'        # one dict, HTML
curl -H "Authorization: Bearer $TOKEN" 'http://127.0.0.1:8080/suggest?q=app&limit=10'               # autocomplete
curl -H "Authorization: Bearer $TOKEN" -i 'http://127.0.0.1:8080/lookup?word=zzz'                   # 404 JSON
curl -H "Authorization: Bearer $TOKEN" 'http://127.0.0.1:8080/res/oxford/xiaoxuesheng.css'          # a resource
```

`/suggest` returns JSON `{ "query", "count", "suggestions": [headword, …] }`,
scanning the byte-sorted key index (binary search to the prefix range, then a
short walk) so cost is independent of record size. It searches all dictionaries
by default, or one with `dict=`. The result also includes the same list under
`words` for the desktop and Fluent readers. The default limit is 20 for `q`
and 40 for `prefix`, with a maximum of 100. An empty `q` returns the alphabetically first headwords.

## Optional Svelte web UI

By default the server serves the embedded Fluent reader at `/`. Pass
`--web web/dist` to use the Svelte interface instead. Both modes use the
same token login and protected API.

`web/` is a Svelte 5 + Vite frontend for the API above: per-dictionary tabs,
pronunciation audio that plays in place, cross-references that navigate without a
reload, hover previews, an image lightbox, a command palette, find-in-entry, and
light/dark themes. It sanitizes the stored publisher markup before injecting it
(their `<base>`, `<link>` and 55k inline `onclick` handlers never reach the DOM)
and remaps the publishers' inline colours so every dictionary stays legible on a
dark background.

Reading behaves the way the desktop dictionary programs do: double-click any word
in an entry to get a popover with a preview and a look-up action; a strip of the
alphabetically neighbouring headwords sits under every headword (`/nearby` reads
the sorted index directly); a miss offers "did you mean" candidates from a
bounded Levenshtein pass; `*` and `?` wildcards search the whole index; and words
can be starred into a persisted list exported as Anki, CSV or JSON. The player
does 0.75×/1.25× and repeat for pronunciation practice.

Audio that no browser can decode is converted before serving: CALD4 and the
Sound libraries store Ogg-Speex `.spx`, which a naive server reports as
`200 audio/ogg` for `<audio>` to fail at *decode* time. When the server can find
an ffmpeg (`--ffmpeg`, `$MDICT_FFMPEG`, or `PATH`) those resources are re-encoded
to WAV on first request and served immutable from cache — at the original URL,
so nothing client-side has to know. Without a decoder the player explains the
codec and offers the file as a download instead of failing silently.

Boot is one request. The shell carries the dictionary list and the definition the
URL named, so a shared link paints without waiting on a socket, and the remaining
dictionaries arrive in a single combined response (`except=`) instead of one
request each. Lookups are remembered for the life of the page and the two
alphabetical neighbours are fetched behind the entry already on screen, which is
what makes Next and Back feel instant. The overlays — settings, palette, lightbox
— are separate chunks, warmed once the browser goes idle so they sit off the
critical path without opening on a wait.

```bash
cd web
npm ci --replace-registry-host=always
npm run dev          # http://127.0.0.1:5173, proxies everything else to :8080
npm run build        # → web/dist
npm test             # vitest + jsdom unit tests
npm run check        # svelte-check
# Run the browser and performance suites with a token from the test server.
read -rs -p 'Test token: ' MDICT_TOKEN
export MDICT_TOKEN
export BASE=http://127.0.0.1:8080
npm run test:browser # headless-Chromium pass; needs a running `serve --web`
npm run perf         # the same, over an emulated connection, as a waterfall
```

Serve the build from the Rust binary so one command gives one origin:

```bash
mdict_svr serve --db ./data --web web/dist --addr 127.0.0.1:8080
```

(`just serve-web` passes the bundled `ffmpeg-static` binary; a system ffmpeg on
`PATH` is picked up automatically and enables Speex conversion.)

With `--web`, the server returns the Svelte shell at `/` and `/index.html`
and serves its build output at `/assets/*`. Missing files fall through to
dictionary resources. Authenticated responses use `Cache-Control: no-store`. The app keeps its
state in the query string (`/?word=apple&dict=OALD9`) precisely so it cannot
collide with dictionary asset paths. With `--web` set, opening `/word/apple` or
`/lookup?word=apple` in a real browser (`Sec-Fetch-Dest: document`) redirects
into the app; `curl` and `fetch()` are unaffected. See `docs/API.md`.

## Tests

```bash
cargo test          # Rust: container, decoding, lookup, HTML→MD, web serving
cd web && npm test  # frontend: sanitizer, URL rewriting, colours, API outcomes
```

The Rust suite covers RIPEMD128 known-answer vectors, the index cipher
round-trip, zlib/stored block decoding, `qmd` round-trip (including duplicate keys
and a >64 KiB record that would overflow qingjian's `u16` length), key
normalization, `@@@LINK` redirect resolution, HTML→MD, authentication,
sign-out and revocation. The Markdown tests are
regression tests built from real snippets of each dictionary in `./data`; see
`src/md/tests.rs`. The frontend tests do the same for the sanitizer: real records
from all five markup vocabularies, asserting the publisher stylesheet, scripts,
`<base>` and inline handlers are gone while layout styles and readable text
survive.

## Notes / limitations

- Supports MDX **v1.x and v2.0**. Record HTML is decoded by sniffing the bytes,
  so both UTF-8 (modern v2.0) and UTF-16LE (many v1.x, e.g. Collins COBUILD)
  dictionaries render correctly.
- Block compression: stored, **zlib**, and **LZO1X** are all supported.
- Passcode-encrypted keyword headers (`Encrypted` bit `0x01`, Salsa20 + a
  registration code) are not supported; the common `Encrypted="2"`
  (RIPEMD128 index obfuscation) is.
- The `qmd` database is immutable; re-run `import` to rebuild.
- Entries stored as `@@@LINK=<target>` redirect stubs (29% of OALD9) are followed
  to their target, so inflected forms return the headword's definition.
- Markdown is derived at query time and is a faithful *reading* of the record,
  not a lossless one: colour, font and size have no Markdown equivalent and are
  dropped, as is the web-app chrome the dictionary's own stylesheet hides. Two
  source-data defects are visible in the output and are not conversion bugs — the
  新牛津英汉双解大词典 writes phonetics in a proprietary `Kingsoft Phonetic Plain`
  font (so `/rQn/` only looks like /rʌn/ in that font), and some `col` records are
  double-encoded UTF-8.
