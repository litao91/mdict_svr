# MDict desktop client

A native Rust and GPUI reader for [`mdict_svr`](../README.md). The dictionaries stay on the server.
You can search a selected dictionary, switch dictionaries without retyping the word,
copy an entry, or revisit recent searches. Recent searches stay in memory.

## Moving from the standalone repository

The standalone `litao91/mdict_client` repository is deprecated. Use the
[`mdict_svr` repository](https://github.com/litao91/mdict_svr) for updates,
issues and pull requests. If you only have the old checkout, clone this one
alongside it so that any local work stays safe.

```sh
git clone https://github.com/litao91/mdict_svr.git
cd mdict_svr
```

The executable name, macOS bundle identifier, settings path and keychain
account are unchanged. Use the same server address to keep using your saved
words and remembered token. A separate client checkout is no longer required.

## Run the server

From the directory containing your server binary, generate a token once and start
the server with a dictionary directory or a single `.qmd` file.

```sh
mdict_svr token generate --name desktop
mdict_svr serve --db /path/to/dictionaries --addr 127.0.0.1:8080
```

Save the printed token. The two commands must use the same auth database.
Remote HTTP and HTTPS endpoints are supported. HTTP sends the token without
encryption, so prefer HTTPS on untrusted networks. The client sends the bearer
token on each request and does not follow redirects.

## Build and start the client

Install current stable Rust with rustup. Run the commands below from the
`mdict_svr` repository root. Cargo shares the lockfile and `target/` directory
across the Rust workspace. Building the reader does not build or start the server.

Run `mdict_client --version` or `mdict_client -V` to print the package version
and full Git commit ID without opening a window. Builds without Git metadata
show `unknown` for the ID.

### Windows (x64)

Use the MSVC toolchain with Visual Studio C++ Build Tools and a Windows SDK
including the Direct3D shader compiler (`fxc.exe`) and resource compiler (`rc.exe`).
The executable embeds the MDict book icon for Explorer and the taskbar.

```powershell
cargo build --locked --release -p mdict_client
.\target\release\mdict_client.exe
```

### macOS

Install Xcode and the command line tools. Build the local app bundle and launch it.

```sh
./mdict_client/packaging/macos.sh
open target/release/MDict.app
```

The script bundles the book icon with the app, signs it with an ad hoc identity,
verifies the signature and creates `target/release/MDict-macOS.zip`. If you set
`CARGO_TARGET_DIR`, both outputs go under its `release` directory. For distribution,
use your own signing and notarization process. Keep the app in a stable location
when granting Accessibility permission.

### Development

```sh
cargo run --locked -p mdict_client
cargo test --locked -p mdict_client -p mdict-hover
```

The tests include a lookup against a local `mdict_svr` instance with a temporary
dictionary and token. Use `cargo test --workspace --locked` to also run the
server suite. The [desktop workflow](../.github/workflows/desktop.yml) builds
and tests on Windows and macOS. Linux can
run the GPUI reader with X11 or Wayland, Vulkan, OpenSSL and ALSA. Linux builds
need the ALSA development headers (`libasound2-dev` on Debian and Ubuntu).
Desktop hover is implemented for Windows and macOS only.

## Connect and search

1. Enter the base endpoint, for example `http://127.0.0.1:8080`, and paste the CLI token.
   Leave **Remember token** off to keep it in this session only. With it on,
   the client saves the token in Windows Credential Manager or macOS Keychain
   after a successful connection. The saved token is tied to the exact endpoint.
2. Select **Connect**. Choose **All** or a dictionary in the source bar. The
   double chevron opens a menu with every source and its entry count.
3. Type in the upper-right search field. The sidebar shows matching headwords.
   Select one with the mouse or the arrow keys. Enter looks up the exact text.
   Escape clears the field and reveals recent searches.
4. Click a word in the definition to look it up. The blue return arrow takes
   you back to the starting word. Use the toolbar arrows for history and the
   two **A** buttons for text size.
5. Open the sliders menu beside the search field for **Copy definition** and
   **Server settings**. Enter a token again to reconnect. **Disconnect and
   forget** removes the local credential.
   Revoke API access on the server with `mdict_svr token revoke <ID>`.

### Customize All

Open the double chevron or sliders menu and choose **Customize All**. Check
the dictionaries to include and use the arrow buttons to arrange their results.
You can also use **↑** and **↓** to move through the list, **Space** to toggle
a dictionary, and **Alt+↑** or **Alt+↓** to reorder it. **Enter** applies the
draft and **Esc** cancels it.

**Apply** switches to **All** and refreshes the current word. Suggestions
and hover previews follow the selection. The headword and bookmark stay at
the top while definitions scroll. Unchecked dictionaries remain available
individually. **Reset** followed by **Apply** restores the server order.
Preferences are stored locally for each server address.

### Saved words and history

Select **Save** beside a headword or press **Ctrl+D** to keep it. **Saved**
in the toolbar opens the collection. Click an item or use **↑** and **↓**
to review words in their original dictionaries. Press **Esc** to return to
suggestions. The **×** on a row removes that item.

The same word can be saved from several dictionaries, including **All**.
Saved words are local to the configured endpoint. Only the word and
dictionary name are kept for each entry. Reopening it loads the current
definition from the server. Changing servers hides the previous collection.

Back and Forward restore the dictionary, the selected word and the text
you typed. Clear the search to see recent lookups from this session.
The reader remembers the text size across restarts.

If a lookup fails temporarily, **Retry** requests the selected headword
and keeps your search text. If a word is missing from one dictionary,
**Look up in All** searches the other dictionaries too.

### Pictures and pronunciation

Click a thumbnail to enlarge it. Use **←** and **→** to browse the pictures
for this word across dictionaries in **All**. Zoom with the mouse wheel,
a pinch, or **+** and **−**. Drag to inspect a detail. Select the percentage
or press **0** to fit the picture, then **Esc** to return to the definition.
Pictures move above the text when there is little space beside it.

Click the phonetic transcription to hear the first recording, or choose a
speaker button such as **UK** or **US**. Select **+N more** for extra clips.
Click the same recording again or press **Esc** to stop it. If playback
fails, **Retry** plays the same clip again. Recordings load on demand.
The last two stay in memory for quick comparison until you leave the entry.
Hover previews stay text-only.

For entries with only recordings, **Look up in All** opens the same word
across your other dictionaries.

### Server compatibility

The client uses `GET /dicts`, `GET /suggest?prefix=…&dict=…` and
`GET /lookup?word=…&dict=…&format=reader`. **All** omits `dict`. The client
loads pictures and recordings from `GET /res/{dictionary}/{path}` on the configured server.
The dictionary needs a matching resource store. Text appears while images load.
MP3 and WAV clips play directly. To play Speex (`.spx`), install FFmpeg on
the server and restart `mdict_svr`. The client needs no external player.
Hover previews and older servers use `format=md` for text lookups.
Full reader lookups in **All** allow up to 30 seconds for large collections.
Connection attempts and other requests have a 10-second limit.

Typing sends the search prefix to your configured server after a short pause.
On servers without `/suggest`, the client falls back to exact lookup.
Click a dictionary reference to look up the linked word in the selected
dictionary. The desktop reader does not run publisher scripts.

## Keyboard shortcuts

Open **Options → Keyboard shortcuts** or press **Ctrl+/** to see the list.
On macOS, use **⌘** in place of **Ctrl**. These shortcuts apply while the
reader is open.

| Shortcut | Action |
| --- | --- |
| Ctrl+F or Ctrl+K or Ctrl+L | Focus the search field and select its text |
| ↑ / ↓ | Browse suggestions |
| Enter | Look up the exact search text |
| Ctrl+↑ / Ctrl+↓ | Switch to the previous or next dictionary, including **All** |
| Ctrl+[ / Ctrl+] | Move back or forward in history |
| Ctrl+D | Save or remove the current entry |
| Ctrl+B | Show or hide saved words |
| Ctrl+Enter | Copy the definition |
| F8 / Shift+F8 | Play or stop the first / second recording, just like in the web reader |
| Ctrl+P / Ctrl+Shift+P | Alternate keys for the same recordings |
| Ctrl+Shift+H | Toggle hover lookup |
| Ctrl++ / Ctrl+− | Increase or decrease the definition text size |
| Ctrl+0 | Reset the definition text size |
| Ctrl+, | Open server settings |
| ← / → in the image viewer | Previous / next picture |
| + / − / 0 in the image viewer | Zoom in / zoom out / fit |
| Esc | Close a panel, stop audio, collapse recordings or clear the search |

## Hover lookup

Open the sliders menu beside the search field. Both modes start off. **Hover lookup** previews a word in an open definition
without replacing your search. Enable **Other apps** as well to look up words
under the pointer in other applications. That second switch is session-only
and turns off when you open server settings or disable hover lookup.

With desktop hover on, pausing for about half a second sends the detected word
to the configured server in a lookup URL. Those words can appear in server
or proxy logs. Turn this off when viewing sensitive text. Text detection uses
accessibility APIs, with no screenshots, OCR or clipboard polling.

- On Windows the source app must expose a UI Automation text range. Password
  and edit controls are skipped.
- On macOS allow MDict under **System Settings → Privacy & Security →
  Accessibility**, then enable **Other apps** again. The source app must
  expose text ranges through Accessibility.
- Scans, images, custom-drawn content and some browser or system controls
  do not expose the required text. The preview closes when the pointer moves.

The selected dictionary, endpoint, preferences and saved words are stored in
`mdict_client/settings.json` under the OS configuration directory. The token
is never stored in this JSON file. Disconnecting and forgetting the token
keeps your saved words on the device.
