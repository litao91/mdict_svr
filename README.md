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
```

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

The sliders menu lets you enable **Hover lookup** in the reading pane, copy a
definition, switch to **Original entry** for images and audio, or sign out.
Your dictionary and hover preferences stay in this browser. Sign out to end
the browser session.
Sessions expire after 12 hours. Before allowing remote access, put the server
behind an HTTPS reverse proxy. The browser uses a `Secure` cookie.

### HTTP API

Send `Authorization: Bearer <token>` on every API request, including health
checks and resources. The examples use the shell variable `TOKEN`. To enter a
saved token in Bash, run `read -rs -p 'Access token: ' TOKEN`. Tokens in URLs
are ignored.

| Method & path                             | Description                                                       |
| ----------------------------------------- | ----------------------------------------------------------------- |
| `GET /lookup?word=<w>&dict=<name>&format=html\|md\|json\|reader` | Definition of `<w>`. `dict` optional; `format` defaults to `html`. |
| `GET /word/<w>?dict=<name>&format=html\|md\|json\|reader`        | Same, word in the path.                                    |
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
  data-dict="name">` in HTML, `## name` in Markdown).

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
curl -H "Authorization: Bearer $TOKEN" -i 'http://127.0.0.1:8080/lookup?word=zzz'                   # 404 JSON
curl -H "Authorization: Bearer $TOKEN" 'http://127.0.0.1:8080/res/oxford/xiaoxuesheng.css'          # a resource
```

## Tests

```bash
cargo test
```

Covers RIPEMD128 known-answer vectors, the index cipher round-trip, zlib/stored
block decoding, `qmd` round-trip (including duplicate keys and a >64 KiB record
that would overflow qingjian's `u16` length), key normalization, HTML→MD, token persistence, route protection, sign-out and revocation.

## Notes / limitations

- Supports MDX **v1.x and v2.0**. Record HTML is decoded by sniffing the bytes,
  so both UTF-8 (modern v2.0) and UTF-16LE (many v1.x, e.g. Collins COBUILD)
  dictionaries render correctly.
- Block compression: stored, **zlib**, and **LZO1X** are all supported.
- Passcode-encrypted keyword headers (`Encrypted` bit `0x01`, Salsa20 + a
  registration code) are not supported; the common `Encrypted="2"`
  (RIPEMD128 index obfuscation) is.
- The `qmd` database is immutable; re-run `import` to rebuild.
