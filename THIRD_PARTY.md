# Third-party components

- **tinyasr** (https://github.com/dkaraush/tinyasr, commit 5144cc9dc6251fc6f451d59f3431e1664ab07fc3) — GPL-3.0-or-later.
  Vendored in `third/tinyasr` (src, include, LICENSE, README). Only change: its Cargo.toml builds an rlib only and
  drops its own `[profile.release]` (profiles are set by this workspace). The speech models are downloaded at run
  time from the same commit and are GPL-3.0.
- **Silero VAD** (silero_vad.onnx, downloaded at run time) — MIT.
- **Vazirmatn** font (res/Vazirmatn-*.ttf, embedded) — SIL Open Font License 1.1, © The Vazirmatn Project Authors.
- Rust crates: `windows` (MIT/Apache-2.0), `sha2` (MIT/Apache-2.0), `flate2` + `miniz_oxide` (MIT/Apache-2.0).
- Test audio: `tests/jfk.wav` (J. F. Kennedy inaugural address excerpt, public domain, as used by whisper.cpp);
  `tests/fa.wav` (synthesized with Piper TTS).
