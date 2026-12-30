# گویا (Goya) for Windows — offline system-wide voice typing — v0.1.3

Types what you say into whichever window has the focus, fully offline, with Telegram's open-source speech engine
[tinyasr](https://github.com/dkaraush/tinyasr) (pinned at `5144cc9dc6251fc6f451d59f3431e1664ab07fc3`). Windows
companion of the Android keyboard (same models, same download/versioning scheme).
Persian quick start for users: `packaging/README.txt` (shipped in the zip as README.txt).

## How it works
- **One program, no installer, no DLLs of its own** (`Goya.exe`, Rust + `windows` crate, raw Win32 + GDI/GDI+;
  imports only system DLLs). Windows 10/11, x64 (an arm64 build is produced by `build.sh` too).
- **Floating bar** (`src/win/bar.rs`, geometry + click logic in `src/barlayout.rs`, unit-tested): a
  `WS_EX_NOACTIVATE | WS_EX_TOPMOST | WS_EX_TOOLWINDOW` popup (not layered/transparent, `WM_NCHITTEST` = client)
  that answers `WM_MOUSEACTIVATE` with `MA_NOACTIVATE`, so clicking it never takes the focus from the app you type
  in. Since 0.1.1 it has a single control: the **mic pill** (purple ready, red with a level-scaled pulse while
  listening and the live text inside it, amber when the model or mic permission is missing, grey while busy).
  Drag the bar by the grip on the left (or by the pill once the pointer moves); right-click = the tray menu.
  Position is saved. Rounded corners via DWM on Windows 11. Hide/show it from the tray icon.
  - 0.1.0 click bug: `WM_LBUTTONUP` called `ReleaseCapture()` before reading the pressed button; ReleaseCapture
    sends `WM_CAPTURECHANGED` synchronously, whose handler cleared the press, so no click ever fired. 0.1.1 decides
    the click (`Press::release`) first, then releases the capture.
  - 0.1.0's expanded mode, Enter/Backspace/punctuation/space keys, language chip and the `mode` setting are gone.
- **Run log**: `%LOCALAPPDATA%\Goya\goya.log` (fresh each start): bar geometry, clicks, listening start/stop.
- **Typing** (`src/win/input.rs`, `src/text.rs`): `SendInput` with `KEYEVENTF_UNICODE` only (UTF-16 units: Persian,
  ZWNJ, emoji work under any keyboard layout); control characters become a space, so Goya never sends Enter/Tab, and
  the only virtual key it can send is Backspace (experimental live-typing correction). **Default: only final
  text is typed** — tinyasr `commit` events (words that never change) plus whatever is open when you stop; the
  not-final text is shown live on the bar. Reason: Windows gives no reliable way to read or replace text in another
  app, so correcting a typed tail with backspaces breaks when the user clicks elsewhere, an app autocompletes, or
  the focus changes. An optional **live typing** mode (setting, experimental) types the partial text too and fixes it
  with a common-prefix diff + backspaces; it forgets its on-screen text whenever the gate blocks or typing is cut
  short, so it never backspaces into another place. Spacing uses Goya's own history per text-field window.
- **Editable-target gate** (since 0.1.2; `src/gate.rs` pure + unit-tested, `src/win/target.rs`): before **every**
  batch Goya checks what would receive the keys and types only into a text field; otherwise nothing is sent, the
  text is kept on the bar and copied to the clipboard («جایی برای تایپ نیست — متن کپی شد»).
  - Always blocked: no foreground window; the desktop (`Progman`/`WorkerW`), taskbar (`Shell_TrayWnd`,
    `Shell_SecondaryTrayWnd`), tray overflow, Alt+Tab/Task view, popup menus, Start/search/Action Center
    (`StartMenuExperienceHost`/`SearchHost`/`SearchApp`/`ShellExperienceHost`), File Explorer except its real
    text boxes (address/search/rename = UIA Edit), and Goya's own windows except the settings test box.
  - Otherwise UI Automation's focused element (`IUIAutomation::GetFocusedElement`, on its own MTA thread with a
    1.5 s timeout and 1 s UIA connection/transaction timeouts): Edit (not read-only), Document with an editable
    ValuePattern (or TextPattern + a system caret, e.g. Word), editable ComboBox, editable DataItem outside list
    views (spreadsheet cell), or any other non-list element with an editable ValuePattern (Chromium contenteditable)
    or TextPattern + caret. Buttons, links, list/tree items, menus, tabs, read-only/disabled/unfocusable controls are
    blocked. Without a UIA answer: allowed only with a system caret (`GetGUIThreadInfo`) outside list views.
    Chromium/Firefox get one retry after 300 ms (their accessibility tree is built on the first query).
  - Modifier keys: typing **waits** until Shift/Ctrl/Alt/Win (and the hotkey's key) are physically released
    (`GetAsyncKeyState`, polled every 40 ms, up to 4 s, then the text is copied instead); Goya never injects
    modifier key-ups (0.1.1 did: a lone injected Alt/Win key-up opens the menu bar / Start). Each 32-key slice
    re-checks that no modifier is down and the foreground window is unchanged, else stops and copies the rest.
  - Every decision is logged in `goya.log` (`gate: ALLOWED/BLOCKED (reason) fg=… exe=… focus=… caret=… uia=…`).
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
- **Settings window** (`src/win/settings_ui.rs`): since 0.1.3 custom drawn in the Android app's Material 3 look —
  purple tonal palette (seed `#6750A4`), light **and dark** (follows Windows "app mode", switches live on
  `WM_SETTINGCHANGE`; dark title bar via `DWMWA_USE_IMMERSIVE_DARK_MODE`, title bar tinted to the window color on
  Windows 11 via `DWMWA_CAPTION_COLOR`), rounded cards, pill buttons with hover/pressed state layers, M3 switches
  instead of checkboxes, an owner-drawn model list (radio mark, state chip: فعال / نصب‌شده / دانلود ٪ / نیمه‌کاره),
  a rounded progress bar, and Vazirmatn (embedded, OFL, loaded with `AddFontMemResourceEx`). Two columns
  (models | shortcut, switches, test box), 884×656 DIP, centered, per-monitor DPI (`WM_DPICHANGED` re-lays it out).
  Persian RTL is laid out by hand (no `WS_EX_LAYOUTRTL`, so GDI+ and double buffering draw in screen coordinates).
  All focusable parts are still real child windows (owner-draw `BUTTON`s, `LISTBOX`, `EDIT`, hotkey control),
  so Tab/Space/arrows and screen readers work. Settings: `%LOCALAPPDATA%\Goya\settings.ini`.

## Changes
- **0.1.3** — new settings window design (Material 3 like the Android app, light/dark, switches, model cards,
  hover states, high-DPI); version resource fixed (it still said 0.1.1); CI takes light/dark screenshots of the
  settings window (artifact `settings-screenshots`), builds an arm64 exe too, and publishes a GitHub release with
  the bare `Goya.exe` (+ `Goya-arm64.exe`, zip) for tags `windows-v*`. Typing, gate, models: unchanged.
- **0.1.2** — editable-target gate (UIA + caret), never injects modifiers/Enter, waits for released keys, copies
  blocked text.
- **0.1.1** — bar click fix, mic-only bar, click smoke test.

## Command line (self-tests, no UI)
```
Goya.exe --version
Goya.exe --download en-fa [--models-dir DIR] [--stop-after BYTES]   # exit 10 = stopped on purpose (resume test)
Goya.exe --selftest-installed en-fa tests\fa.wav [--models-dir DIR] [--out result.txt]
Goya.exe --selftest model.tzf silero_vad.onnx audio.wav [--langs fa]
Goya.exe --show-settings                                            # GUI, opening the settings window
Goya.exe --test-type "متن" [--delay MS] [--out FILE]                # one gated typing into the focused window
                                                                    # exit 0 typed, 3 blocked (copied), 4 cut short, 5 keys held
```

## Build
- **Windows** (official, GitHub Actions `.github/workflows/windows.yml`): `cargo build --release`
  (x86_64-pc-windows-msvc; links `res/goya.res`). The workflow also runs the unit tests, the WinHTTP
  download/resume test, transcribes `tests/*.wav`, starts the GUI (real mouse click on the bar), runs the gate
  smoke tests (`tests/gate/gate-smoke.ps1`: taskbar / desktop / File Explorer must be blocked with nothing launched,
  foreground unchanged and the text on the clipboard; Notepad must receive the exact text, also when Ctrl is held
  first; Chrome/Edge textarea), screenshots the settings window in light and dark mode, builds arm64 too and
  packages `goya-windows-<ver>.zip` + the bare exe. A tag `windows-v<ver>` (must match Cargo.toml) also creates
  the GitHub release from `packaging/RELEASE_NOTES.md`.
- **Linux cross-compile**: `./build.sh` (rustup targets `*-pc-windows-gnullvm` + [llvm-mingw](https://github.com/mstorsjo/llvm-mingw);
  links `res/goya-<arch>.o`). `res/build-res.sh` regenerates the resource files from `res/goya.rc`.
- Host (Linux/macOS) build = self-tests only: `cargo test --release && cargo run --release -- --selftest …`.

## License
GPL-3.0-or-later (tinyasr and its models are GPL-3.0). See LICENSE and THIRD_PARTY.md.

## Android
The Android voice keyboard (Goya for Android, IME `com.sivr.goya`) lives in [`android/`](android/README.md).
Current version: Android v0.3.2. More screenshots (light/dark, فارسی/English, touchpad, settings):
[android/README.md → Screenshots](android/README.md#screenshots-v032-android-14-emulator).

<img src="android/docs/screenshots/keyboard_fa_light.webp" width="200"> <img src="android/docs/screenshots/touchpad_fa_light.webp" width="200"> <img src="android/docs/screenshots/keyboard_en_dark.webp" width="200"> <img src="android/docs/screenshots/settings_fa_light.webp" width="200">
