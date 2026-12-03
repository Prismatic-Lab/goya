# گویا (Goya) for Windows — offline system-wide voice typing — v0.1.0

Types what you say into whichever window has the focus, fully offline, with Telegram's open-source speech engine
[tinyasr](https://github.com/dkaraush/tinyasr) (pinned at `5144cc9dc6251fc6f451d59f3431e1664ab07fc3`). Windows
companion of the Android keyboard (same models, same download/versioning scheme, same punctuation rules).
Persian quick start for users: `packaging/README.txt` (shipped in the zip as README.txt).

## How it works
- **One program, no installer, no DLLs of its own** (`Goya.exe`, Rust + `windows` crate, raw Win32 + GDI/GDI+;
  imports only system DLLs). Windows 10/11, x64 (an arm64 build is produced by `build.sh` too).
- **Floating bar** (`src/win/bar.rs`): `WS_EX_NOACTIVATE | WS_EX_TOPMOST | WS_EX_TOOLWINDOW` popup that answers
  `WM_MOUSEACTIVATE` with `MA_NOACTIVATE`, so clicking it never takes the focus from the app you type in. Drag it by
  the grip (or the mic pill / space bar); position and mode are saved. Rounded corners via DWM on Windows 11.
  - *Collapsed*: grip, ⌃ expand, mic pill (purple ready, red with a level-scaled pulse while listening and the live
    text inside it, amber when the model or mic permission is missing, grey while busy), ⏎, ⌫ (hold to repeat),
    — hide to tray.
  - *Expanded*: language chip (auto / each language of the model, e.g. خودکار / فا / EN), status line with the live
    text, ⚙ settings, ⌄ collapse, —; a punctuation row that follows the language (Persian `؟ ، . ! « » ؛`, laid out
    RTL, or English `? , . ! " ' ;`), space, big mic, ⌫, ⏎. Row choice = Android's: fixed chip, else the script of
    the latest recognized text, then tinyasr's language event, then the text Goya typed before in that window, then
    the model (en-fa → Persian). Closing marks remove the space before them and add one after; `«` adds a space
    before; `"` `'` as is. A key pressed while a sentence is still open finalizes it first.
- **Typing** (`src/win/input.rs`, `src/text.rs`): `SendInput` with `KEYEVENTF_UNICODE` (UTF-16 units: Persian,
  ZWNJ, emoji work under any keyboard layout); held Ctrl/Alt/Shift/Win are released first. **Default: only final
  text is typed** — tinyasr `commit` events (words that never change) plus whatever is open when you stop; the
  not-final text is shown live on the bar. Reason: Windows gives no reliable way to read or replace text in another
  app, so correcting a typed tail with backspaces breaks when the user clicks elsewhere, an app autocompletes, or
  the focus changes. An optional **live typing** mode (setting, experimental) types the partial text too and fixes it
  with a common-prefix diff + backspaces; it resets when the focused window changes.
  Spacing uses Goya's own history in the focused window (no access to text around the caret).
- **Hotkey**: `RegisterHotKey`, default **Ctrl+Alt+Space** (configurable in settings; shows if taken).
- **Tray**: click = show/hide bar; right-click menu: start/stop, show/hide bar, language, model manager, settings,
  start with Windows (HKCU `…\Run`), exit. The tray menu gives the focus back to the previous window.
- **Audio** (`src/win/audio.rs`): WASAPI shared, event-driven; asks Windows to convert to 16 kHz mono PCM16
  (`AUTOCONVERTPCM | SRC_DEFAULT_QUALITY`), falls back to the mix format (float/PCM 16/24/32, any channels) with
  Goya's own resampler. 100 ms chunks → recognizer thread; `E_ACCESSDENIED` → explains the Windows privacy switch and
  opens `ms-settings:privacy-microphone`.
- **Recognizer** (`src/engine.rs`): one thread owns the tinyasr `Models` and live `Session`; queued chunks are pushed
  together so slow re-decodes never drop audio; threads = physical cores (≤ 4).
- **Models** (`src/store.rs`, `src/catalog.rs`): same 11 models and sha256 pins as Android. First run downloads
  `en-fa` (28.7 MiB gz) + Silero VAD into `%LOCALAPPDATA%\Goya\models\<id>\` with `manifest.json`
  `{id,file,sha256,size,gz_size,commit,tinyasr}`; WinHTTP with `Range` resume from `download.part`, sha256 check,
  gunzip, atomic rename. Sources: raw.githubusercontent.com at the pinned commit, fallback dkaraush.github.io.
  App updates never re-download (only a new sha pin does); a model tinyasr refuses is deleted and fetched again.
- **Settings window** (`src/win/settings_ui.rs`): Persian RTL (`WS_EX_LAYOUTRTL`), Vazirmatn (embedded, loaded
  with `AddFontMemResourceEx`); model list (download/use/delete/stop), progress, hotkey, live typing, punctuation,
  low-CPU, start with Windows, mic privacy link, a test box. Settings: `%LOCALAPPDATA%\Goya\settings.ini`.

## Command line (self-tests, no UI)
```
Goya.exe --version
Goya.exe --download en-fa [--models-dir DIR] [--stop-after BYTES]   # exit 10 = stopped on purpose (resume test)
Goya.exe --selftest-installed en-fa tests\fa.wav [--models-dir DIR] [--out result.txt]
Goya.exe --selftest model.tzf silero_vad.onnx audio.wav [--langs fa]
Goya.exe --show-settings                                            # GUI, opening the settings window
```

## Build
- **Windows** (official, GitHub Actions `.github/workflows/windows.yml`): `cargo build --release`
  (x86_64-pc-windows-msvc; links `res/goya.res`). The workflow also runs the unit tests, the WinHTTP
  download/resume test, transcribes `tests/*.wav`, starts the GUI and packages `goya-windows-<ver>.zip`.
- **Linux cross-compile**: `./build.sh` (rustup targets `*-pc-windows-gnullvm` + [llvm-mingw](https://github.com/mstorsjo/llvm-mingw);
  links `res/goya-<arch>.o`). `res/build-res.sh` regenerates the resource files from `res/goya.rc`.
- Host (Linux/macOS) build = self-tests only: `cargo test --release && cargo run --release -- --selftest …`.

## License
GPL-3.0-or-later (tinyasr and its models are GPL-3.0). See LICENSE and THIRD_PARTY.md.
