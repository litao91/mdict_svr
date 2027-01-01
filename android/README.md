# MDict for Android

MDict is a native Kotlin and Jetpack Compose client for
[mdict_svr](https://github.com/litao91/mdict_svr).
It uses the server's reader API for definitions, pictures and pronunciations.
The dictionaries stay on the server.

## Connect a phone

1. Install the signed APK on Android 8.0 or newer. Connect the phone to a
   network that can reach the server.
2. Use a CLI token issued from the same auth database as the server.
   To give a phone its own token, run `mdict_svr token generate --name android`
   in the server's working directory. There is no registration screen.
3. Open MDict. The address defaults to `http://192.168.31.3:5900/`. Replace it
   if your server is elsewhere. Paste the token and tap **Connect**.

If you are starting a server for the first time on a trusted LAN, you can
use `mdict_svr serve --db ./data --addr 0.0.0.0:5900`. This listens on all
IPv4 interfaces. Enter the computer's LAN address on the phone.
`127.0.0.1` on a phone points to the phone itself.

HTTP sends credentials and dictionary requests without encryption. Use an
HTTPS endpoint when the network is untrusted. The app accepts a base path,
such as `https://example.org/dictionary/`, and does not follow redirects.

**Remember token on this device** saves the credential after a successful
connection. The app encrypts it with an Android Keystore key and binds it to
the exact server URL. Clear the checkbox for a session that ends when the app
process exits. **Settings → Disconnect and forget** clears the local credential.
To stop all use of the token, run `mdict_svr token revoke <ID>` on the server.

## Look up a word

- Search all dictionaries or tap a dictionary name to narrow the search.
  Suggestions and exact matches show a short meaning as you type. In
  **All**, the app shows the first selected dictionary with a definition
  and names it beside the word. Tap the suggestion to read the entry or
  use the keyboard's search key for an exact lookup. Older servers that
  omit previews still show the word list.
- Open the dictionary picker and tap **Customize All**. Check the dictionaries
  to include, use the arrow buttons to order them, and tap **Apply**. This
  switches the search or open definition to **All**. The same editor in
  **Settings** lets you change the list without opening a word.
  **Reset** restores every dictionary in server order. The app saves your
  choices on this device for each server. Unchecked dictionaries remain
  available individually.
- Tap a word in a definition to follow it. **Back** restores the previous word
  and source. Change the dictionary above an entry to look up the same word
  elsewhere. The word and bookmark stay visible while definitions scroll.
- Tap a recording to play it. Tap again to stop. Open illustrations for
  pinch zoom, double-tap zoom and panning. The server needs ffmpeg for Speex
  recordings used by some dictionaries.
- Bookmark an entry to save the word and its dictionary on this device.
  Saved lists are separate for each server. Opening a saved word fetches its
  current definition. Recent searches stay in memory.
- Use the reading menu for text size and **Copy definition**. On a physical
  keyboard, Ctrl+K opens search, Ctrl+D toggles a bookmark and Ctrl+B opens
  saved words.
- In another app, select a word and choose **MDict** in the text selection
  menu, or share a short line of plain text to MDict.

## Build and test

Open this directory in Android Studio or use the included Gradle wrapper
with JDK 17 or 21, Android SDK platform 34 and build tools 34.0.0.
Set `ANDROID_HOME` or put `sdk.dir` in an untracked `local.properties`.

```sh
./gradlew --max-workers=1 :app:assembleDebug :app:testDebugUnitTest
adb install -r app/build/outputs/apk/debug/app-debug.apk
```

Use `gradlew.bat` on Windows. To point an emulator at an mdict_svr running
on the development machine, use `http://10.0.2.2:8080/` for the default port,
or run `adb reverse tcp:8080 tcp:8080` and use `http://127.0.0.1:8080/`.

Run `./gradlew --max-workers=1 :app:connectedDebugAndroidTest` with an emulator or test
device for the Compose and Keystore tests. They use a local test server.
The JVM suite also has an optional integration test. Set
`MDICT_TEST_ENDPOINT` to a test server with CALD4 and another dictionary,
and `MDICT_TEST_TOKEN_FILE` to a private file containing a temporary token.
Run `./gradlew :app:testDebugUnitTest --rerun-tasks` to include it.

## Sign an APK

Set `MDICT_SIGNING_PROPERTIES` to an absolute path outside the checkout
containing Java properties named `storeFile`, `storePassword`, `keyAlias`
and `keyPassword`. Use an absolute keystore path for `storeFile`. Keep
the keystore and its passwords private and backed up. Android requires
the same signing identity for updates.

```sh
./gradlew --max-workers=1 :app:assembleRelease
```

With the signing properties configured the APK is
`app/build/outputs/apk/release/app-release.apk`. Without them Gradle
produces an unsigned release for signing separately.
