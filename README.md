# mdict_svr

Search your MDict dictionaries in a browser, from the command line, or through
an HTTP API. This Rust server imports `.mdx` entries and `.mdd` resources into
read-only `.qmd` files. One server can search several dictionaries and serve
their illustrations and pronunciation recordings.

The built-in Fluent reader is a Svelte 5 single-page app for desktop and
mobile. The [Windows and macOS client](mdict_client/README.md)
and the [native Android app](android/README.md) use the same API. All clients
require a token issued on the server. There is no registration page.

[Quick start](#quick-start) · [Desktop app](#desktop-app) ·
[Import dictionaries](#import-dictionaries) ·
[Images and audio](#images-and-audio) · [HTTP API](#http-api) ·
[Full reference](docs/API.md)

## Quick start

You need Rust with Cargo and your own dictionary files. The built-in reader
ships in the server binary. Node.js is only needed to rebuild the
[Fluent reader](#develop-the-fluent-reader).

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
By default, **Keep me signed in for 30 days** lets you reopen the reader
without pasting the token again. Clear the checkbox on a shared device.
For the desktop client, enter `http://127.0.0.1:8080` as the endpoint, paste the
token, and select **Connect**.

On Android 8.0 or newer, [make the server reachable from the phone](#connect-from-another-device)
and [connect the Android app](android/README.md#connect-a-phone). You can
also send selected text from other apps to MDict for a lookup.

## Desktop app

The native Rust and GPUI reader now lives in [`mdict_client/`](mdict_client/).
The standalone `litao91/mdict_client` repository is deprecated. Use this
checkout for desktop development, issues and releases. Existing preferences,
saved words and credentials keep their original storage locations.

Install the [desktop build prerequisites](mdict_client/README.md#build-and-start-the-client)
for your platform. With the server running, start the reader from the repository
root in a second terminal.

```sh
cargo run --locked -p mdict_client
```

Use `cargo build --locked --release -p mdict_client` for the Windows executable
or `./mdict_client/packaging/macos.sh` for the macOS app bundle. Both put
their outputs in `target/release/`. See the [desktop guide](mdict_client/README.md)
for hover lookup, keyboard shortcuts, media and saved words.

## Use the web reader

Fluent keeps the selected word and dictionary in the URL, for example
`/?word=apple&dict=OALD9`. Bookmark or share that URL to open the same
entry after sign-in. Browser Back and Forward move between lookups without
reloading the page. Leave out `dict` to use your **All** selection.
Use `/?word=apple&dict=OALD9&dict=CALD4` to share an ordered pair of
dictionaries without changing the recipient's saved selection.

- Select a dictionary or **All** and type a word. Use the arrow keys to browse
  suggestions or press **Enter** to look up exactly what you typed.
- On mobile, suggestions show a short meaning from the first selected
  dictionary with a definition. In **All**, the source appears beside each
  word. Tap a result to open the entry and collapse the preview list.
- Open **» → Customize All** or **Options → Customize All**. Check the
  dictionaries to search, move them up or down, and choose **Apply**. You
  can also focus a checkbox and use **Alt+↑** or **Alt+↓** to move it. The
  current word reopens in **All**. The headword stays visible as you scroll.
  This works in the regular reader and in **Original entry**.
- Click a word in a definition to follow it. The blue return arrow takes you
  back to your search. **Esc** clears the search and shows recent entries.
- Select **Save** beside a word, then **Saved** in the toolbar to review
  saved entries. Each entry reopens in its original dictionary. Select
  **×** on a row to remove it. Saved words and text size stay in this
  browser for this server, including after sign-out. Anyone who signs in
  with the same browser profile can see those words.
- If a lookup fails temporarily, **Retry** requests the same entry and
  keeps your search text. If a word is missing from one dictionary,
  **Look up in All** searches the other dictionaries too.
- Open **Options** (the sliders icon) and turn on **Hover lookup** to preview
  a word without leaving the entry. The same menu lets you copy a definition,
  view the publisher's **Original entry**, or sign out.
- Click an illustration to open the gallery. Use the arrows to browse pictures
  for this word across dictionaries in **All**. Zoom with the mouse wheel, a
  pinch, or **+** and **−**, then drag to inspect details. Press **0** to fit
  the picture or **Esc** to return to the entry.
- Click the phonetic spelling to hear the first recording, or choose a speaker
  button such as **UK** or **US**. **+N more** reveals additional recordings.
  Click the same recording again or press **Esc** to stop it. If a recording
  fails, **Retry** plays the same clip again. **Esc** dismisses the error
  and keeps the current word open.

## Keyboard shortcuts

Open **Options → Keyboard shortcuts** or press **Ctrl+/** to see the list.
On macOS, use **⌘** in place of **Ctrl**. These shortcuts apply while the
reader is open.

| Shortcut | Action |
| --- | --- |
| Ctrl+F or Ctrl+K | Focus the search field and select its text |
| ↑ / ↓ | Browse suggestions |
| Enter | Look up the exact search text |
| Ctrl+↑ / Ctrl+↓ | Switch to the previous or next dictionary, including **All** |
| Ctrl+[ / Ctrl+] | Move back or forward in history |
| Ctrl+Enter | Copy the definition |
| Ctrl+D | Save or remove the current entry |
| Ctrl+B | Show or hide saved words |
| F8 / Shift+F8 | Play or stop the first / second recording in the reader |
| Ctrl+Shift+H | Toggle hover lookup |
| Ctrl++ / Ctrl+− | Increase or decrease the definition text size |
| Ctrl+0 | Reset the definition text size |
| Esc | Close a panel, stop audio, collapse recordings or clear the search |

## Customize All across clients

The web reader, desktop app and Android app each remember their own selection
for each server. On Android, open the dictionary picker or **Settings**.
On desktop, use the double chevron or the sliders menu. Choose **Customize
All** in either menu.

**All** starts with every dictionary in server order. You can reorder the
whole list or choose a subset. A count such as **2/12** means that two
dictionaries participate in **All**. The selection applies to suggestions,
definitions and hover previews where available. You can still open any
dictionary on its own. Saved words in **All** use your current selection.

On Android and mobile web, changing the order also changes which meaning
appears as you type. For example, moving **OALD9** above **CALD4** puts the
Oxford definition first when both dictionaries have the word.

Use **Select all** to include every dictionary without changing the order.
**Reset** restores the server order and checks every dictionary. Choose
**Apply** to save or **Cancel** to discard the draft. Newly added dictionaries
join a full selection automatically and stay unchecked in a custom subset.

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

The server fills in the WAV lengths before returning the recording so players
can read its duration. The resource and transcode routes share an in-memory
cache of up to 512 recently played WAVs or 32 MiB, whichever comes first.

## Manage access

Only the CLI can issue or revoke tokens. Give each device a separate name so
you can revoke one device's access independently.

```bash
mdict_svr token generate --name phone
mdict_svr token list
```

Run `mdict_svr token revoke <ID>` with the ID from `token list`. Revocation
also ends that token's browser sessions. Signing out ends only the current
browser session.

The web reader remembers your sign-in using an `HttpOnly` session cookie.
It never saves the CLI token in browser storage. A remembered session lasts
30 days from sign-in. With the checkbox cleared, the cookie lasts for the
browser session and the server expires it after 12 hours at most.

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
in the browser, desktop client or Android app. Remote HTTP works directly. **HTTP sends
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

## Development

The root Cargo package is the server. Plain `cargo build`, `cargo run` and
`cargo test` at the repository root use that package and do not require
desktop libraries. The server, desktop reader and its `mdict-hover` helper
share one `Cargo.lock`. Both executables report the same repository revision
with `--version`.

### Develop the Fluent reader

The server embeds the [Fluent Svelte components](fluent/src/) as compiled
JavaScript. Start the Rust server on port 8080 and run Vite in another
terminal for live updates.

```bash
cd fluent
npm ci
npm run dev
```

Open [http://localhost:5173/](http://localhost:5173/). Set `MDICT_API`
to change the backend from `http://127.0.0.1:8080`.

After editing Fluent, regenerate the modules in `fluent/dist/` and include
them with the source changes. From the repository root, rebuild the server
to embed the latest assets.

```bash
(cd fluent && npm run build)
cargo build --release --locked
```

### Tests

```bash
cargo test --locked
(cd fluent && npm test && npm run check)
```

With the desktop prerequisites installed, run `cargo test --workspace --locked`
to include the desktop and hover tests. The client test starts a local server
with a temporary dictionary and token. It does not read your `./data` or
authentication database.

The [browser tests](fluent/scripts/verify-fluent.mjs) use a running server
with CALD4, OALD9 and their resource files. They exercise sign-in, shared
links, navigation, shortcuts, media controls and sign-out on desktop and
mobile. Run them in a second terminal.

```bash
cd fluent
npx playwright install chromium
export BASE=http://127.0.0.1:8080
read -rs -p 'Test token: ' MDICT_TOKEN
echo
export MDICT_TOKEN
npm run test:browser
```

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
