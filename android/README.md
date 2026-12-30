# گویا (Goya) — offline Persian voice keyboard for Android — v0.4.0

An Android input method (IME) that types what you say, fully on-device, using Telegram's open-source speech engine
[tinyasr](https://github.com/dkaraush/tinyasr) (Zipformer2 transducer, int4, streaming with live re-decodes, Silero VAD,
punctuation and capitalization). Package `com.sivr.goya`, minSdk 24, arm64-v8a only.

## Screenshots (v0.3.2, Android 14 emulator)
Punctuation row, right to left: `؟ ! ، [touchpad] . : ؛` (English: `? ! , [touchpad] . : ;` in the same places);
space alone on the bottom row.

| Keyboard · فارسی · light | Keyboard · English · light | Keyboard · فارسی · dark | Keyboard · English · dark |
|---|---|---|---|
| <img src="docs/screenshots/keyboard_fa_light.webp" width="200"> | <img src="docs/screenshots/keyboard_en_light.webp" width="200"> | <img src="docs/screenshots/keyboard_fa_dark.webp" width="200"> | <img src="docs/screenshots/keyboard_en_dark.webp" width="200"> |

| Touchpad in use · فارسی | Touchpad in use · English · dark | Compact bar | |
|---|---|---|---|
| <img src="docs/screenshots/touchpad_fa_light.webp" width="200"> | <img src="docs/screenshots/touchpad_en_dark.webp" width="200"> | <img src="docs/screenshots/compact_fa_light.webp" width="200"> | |

| Settings · فارسی · light | Settings · English · light | Settings · فارسی · dark | Settings · English · dark |
|---|---|---|---|
| <img src="docs/screenshots/settings_fa_light.webp" width="200"> | <img src="docs/screenshots/settings_en_light.webp" width="200"> | <img src="docs/screenshots/settings_fa_dark.webp" width="200"> | <img src="docs/screenshots/settings_en_dark.webp" width="200"> |

## How it works
- **Engine in the APK, model downloaded once.** `libgoya.so` (~0.8 MB: tinyasr compiled for `aarch64-linux-android`
  + a JNI bridge) is bundled. The speech model is not: on first run the app downloads it (default `en-fa`,
  Persian + English, 28.7 MiB gzip → 33 MiB) plus `silero_vad.onnx` (1.8 MiB) into
  `getFilesDir()/models/<id>/`. App data survives app updates, so **an update never downloads the model again**.
- **Manifest / versioning.** Each installed model has `manifest.json` `{id, file, sha256, size, commit, tinyasr}`.
  A model is "ready" when the manifest's `sha256` (of the .gz) equals the one pinned in `ModelCatalog` and the unpacked
  file has the recorded size. It is downloaded again only if it is missing, if tinyasr refuses to load it (corrupt →
  manifest removed), or if a future app version pins a different sha256 in `ModelCatalog`.
- **Download.** `ModelStore`: HTTP Range resume from `download.part` (survives app restarts), progress, sha256 check,
  gunzip, atomic rename. Sources (pinned to tinyasr commit `5144cc9d…`, the commit the .so is built from):
  1. `https://raw.githubusercontent.com/dkaraush/tinyasr/5144cc9dc6251fc6f451d59f3431e1664ab07fc3/models/<model>.tzf.gz`
  2. fallback `https://dkaraush.github.io/tinyasr/models/<model>.tzf.gz` (the web demo's own source, `../models/`;
     follows main, guarded by the sha256 check).
  Other models (ar, tr-az, en-ru-uk, en-es-it-pt, fr-de, hi-mr-ur, id-ms, uz, en-km, zh) are optional in Settings.
- **Look (since 0.3.0): Material Design 3 / Material You.** Material Components 1.12 (Views). `Theme.Material3`
  light + dark (follows the system), **DynamicColors** (wallpaper colors on Android 12+); below 12 a tonal-spot
  fallback scheme generated from the brand seed `#5B3FD6` (`res/values*/themes.xml`). Material Symbols (rounded)
  vector icons (`res/drawable/ms_*.xml`), Vazirmatn font on every text.
- **Cursor touchpad (since 0.3.1, `ime/CursorTouchpad`, `ime/CursorBidi`).** A small trackpad key, the size of the
  other keys (expanded: since 0.3.2 in the middle of the punctuation row, same size as the punctuation keys; compact
  bar: between 🌐 and the mic, 48dp), styled as a quiet M3
  surface (surfaceContainerHighest, hairline outline, trackpad glyph; while in use it stays pressed with a 2dp primary
  outline). Works like a laptop trackpad: RELATIVE movement, the cursor moves in proportion to finger travel, about
  one character per 9dp sideways and one line per 20dp up/down, with mild acceleration for fast swipes (up to 2x);
  no spring-back, no knob. Once touched it tracks the finger anywhere (over the keys or the screen) until it lifts.
  Space works the same when dragged sideways or held 350 ms (a tap still types a space). A haptic tick
  (TEXT_HANDLE_MOVE) per step; at a text edge extra travel is dropped. Left/right are **visual**: the strong
  character the cursor would cross decides the logical direction (in Persian, moving right goes toward the start of
  the sentence), neutrals/digits are skipped, an RTL|LTR boundary falls back to the line's direction. Characters move
  by `setSelection` over whole graphemes (letter + harakat, ZWNJ, emoji); position from `getSurroundingText` (API 31+)
  or `getExtractedText`; if an editor reports neither, DPAD left/right (the editor's own visual movement). Lines use
  DPAD up/down, only in multi-line fields and never at the first/last character (so focus can't jump to another
  field). A selection collapses toward the movement on the first step. Using it while listening finalizes the text.
- **App language (since 0.3.1, `Lang`).** Settings → App language: System / فارسی / English. Applied by hand with
  `createConfigurationContext` (activity `attachBaseContext`, keyboard's themed context), so it works inside the IME
  on every Android version; the keyboard rebuilds its view when the choice changes. System = Persian on a Persian
  device, otherwise English. English UI is LTR, Persian RTL. Strings: `res/values` (English) and `res/values-fa`.
- **Keyboard (`ime/GoyaIme`, `res/layout/kb_root.xml`), two layouts.** Live text is shown with `setComposingText`
  (tinyasr `partial` events) and finalized with `commitText` (`commit` events; `finish` on stop). Pressing a key while
  listening first finalizes the text (except expand/collapse, which keep listening). Key positions stay LTR
  (backspace/enter at the right edge, as on every keyboard); texts follow their own direction.
  - **Expanded (کامل):** top row: language assist chip (auto / fa / en), a **live preview pill** (latest words while
    listening with a 5-bar level meter; otherwise status / call to action in tertiary or error container colors; tap
    opens the app when something is missing), settings icon button. Middle: tonal keys 🌐 (long-press: picker) and ⌄
    collapse; a **large mic FAB** (primary; while listening it turns error-red, morphs from rounded square to circle,
    and two halo rings breathe with the mic level); tonal backspace (hold to repeat) and enter (primary container;
    shows the IME action label برو/جستجو/ارسال/بعدی/تمام). Punctuation row (since 0.3.2): 7 equal keys in Persian
    reading order, right edge to left edge: `؟ ! ، [touchpad] . : ؛`. The glyphs **follow the language**; English
    uses `? ! , [touchpad] . : ;` in the same places (the row is never mirrored, so the touchpad and every mark keep
    their position). Below it, the **space bar alone, full width** (tap = space; hold or drag = touchpad).
    Language rule: a fixed language on the chip decides; on auto it is the script of the latest recognized text
    (Arabic script vs Latin, latest letter wins), then tinyasr's `language` event, then the text before the cursor,
    then the model (en-fa → Persian). Marks remove the space before them and add one after.
  - **Collapsed (جمع):** one 56 dp bar (48 dp targets): ⌃ expand, 🌐, a wide mic pill (primary; error-red with a level
    meter and the latest live words while listening; tertiary «دانلود مدل» / «اجازه میکروفون» when it can't start),
    enter, backspace.
  - The last layout is remembered (`Prefs.kbMode`); Settings → «حالت کیبورد هنگام باز شدن»: آخرین حالت (default) /
    کامل / جمع (`Prefs.kbDefault`). The gesture-nav strip under the keyboard takes the keyboard's surface color.
- **Audio (`engine/Engine`).** `AudioRecord` VOICE_RECOGNITION, 16 kHz mono PCM16, 100 ms chunks on a mic thread; all
  tinyasr calls on one persistent `goya-asr` thread pinned to the big cores (`tinyasr_set_threads(min(big,4))`);
  queued chunks are pushed together, so slow re-decodes never drop audio. `low_cpu` mode is a setting.
- **CPU features.** tinyasr is built with `std`, so it picks i8mm / dotprod / plain NEON kernels at run time
  (`is_aarch64_feature_detected!`); the build targets baseline armv8-a and is safe on older phones.
- **App screen (`MainActivity`, `res/layout/activity_main.xml`).** Material 3, Persian RTL: top app bar, a hero card
  with setup progress, outlined step cards (download model with a linear progress indicator, microphone, enable
  keyboard, choose keyboard; a done step shows a check avatar), an outlined test text field, model list (radio list
  items; long-press deletes via a Material dialog), keyboard settings (segmented default-layout button group,
  Material switches for auto-punctuation, haptics, low-CPU).

## Build (no Gradle; aarch64 Linux host)
```
third/fetch.sh               # tinyasr @ 5144cc9dc6251fc6f451d59f3431e1664ab07fc3
native/build-android.sh      # rustup target aarch64-linux-android; cargo staticlib + clang 18/lld with NDK r27c sysroot
                             #   -> app/lib/arm64-v8a/libgoya.so (16 KB page aligned, --no-undefined)
./build.sh                   # aapt2 + javac + R8 + align.py + apksigner -> dist/goya-<version>.apk
                             #   (first run fetches Material Components 1.12 + AndroidX deps from Google Maven /
                             #    Maven Central: deps/fetch.py -> deps/m2, deps/prepare.sh -> deps/ex, deps/flat)
hosttest/build.sh            # optional host checks (see below)
```
Tools expected: `/workspace/work/android` (JDK 17, arm64 aapt2, android-34 android.jar, d8.jar (with R8), apksigner.jar),
`/workspace/work/tc/env` (conda-forge clang 18, lld), NDK r27c at `/workspace/work/tc/ndk` (sysroot only), Rust in
`/workspace/work/tc/{rustup,cargo}`.

**Signing:** `build.sh` signs with the master key **by path** — `/workspace/work/signing/sivr-release.jks`
(alias `sivr`, password file `.pass`); override with `SIGN_KS`, `SIGN_PASS`, `SIGN_ALIAS`. The key is never copied
into this project. Every future version must be signed with the same key (and a higher `VERSION_CODE` in build.sh)
to install over the previous one.

## Host tests (`hosttest/`)
- `hosttest.c`: streams `fa.wav` (Piper TTS, "سلام، امروز هوا خیلی خوب است و من می‌خواهم به کوه بروم.") in 100 ms
  chunks → exact transcript, RTF ≈ 0.5 on the 2-core sandbox.
- `jni/JniTest.java`: the real JNI bridge from a JVM (load, langs, corrupt-file rejection, push/finish UTF-8).
- `store/StoreTest.java`: ModelStore download → cancel mid-way → resume with Range → sha256 → gunzip → manifest, then a
  fresh process sees the model as ready without downloading (what happens after an app update).

- `virastar/run.sh`: Persian editor rules + idempotence + commit-boundary joints (plain JDK).

## Versions
- **0.4.0** (code 6): **Persian editor** (`ime/Virastar.java`, Settings → ویراستار فارسی, on by default): rule-based
  cleanup of recognized Persian text in the spirit of Virastar: ZWNJ for می/نمی + verb and ها/های/تر/ترین suffixes
  (also when split across two commits), Arabic ك ي → ک ی, Latin , ; ? → ، ؛ ؟, no space before closing marks,
  Persian digits (not inside Latin words like mp3), repeated spaces. Idempotent, no model, ~0 KB.
  **Touchpad selection mode**: double-tap the touchpad key (either layout) to turn it on (key turns primary); dragging
  then extends a selection from where the cursor was (anchor fixed, focus moves with the same bidi rule; vertical =
  shift+up/down). A single tap on the touchpad leaves selection mode (the selection stays). A double-tap whose second
  touch keeps dragging selects in one gesture. Build: `AJAR`/`LIB` env overrides for other SDK/build-tools versions.
- **0.3.2** (code 5): touchpad key moved into the middle of the punctuation row (`؟ ! ، [touchpad] . : ؛`; `«` `»`
  and English `"` `'` removed, `:` added); space bar alone on the bottom row, full width.
- **0.3.1** (code 4): cursor touchpad (trackpad-like, expanded + compact, space drag/hold), app language setting (System / فارسی /
  English) with full English translation.
- **0.3.0** (code 3): Material Design 3 redesign (keyboard + app screen), dynamic color, dark mode, live preview,
  level meter; behavior unchanged. v2+v3 signature only (minSdk 24). APK ~2.8 MB (Material Components; was 1.1 MB).
- **0.2.0** (code 2): expanded / collapsed layouts, language-aware punctuation row, default-layout setting.
- **0.1.0** (code 1): first release.

## License
GPL-3.0-or-later (tinyasr and its models are GPL-3.0; see LICENSE). Vazirmatn: OFL-1.1. Silero VAD: MIT.
