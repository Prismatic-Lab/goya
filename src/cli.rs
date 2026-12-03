//! Command-line self-tests (also inside Goya.exe, for checking a Windows machine without the UI):
//!   Goya --selftest <model.tzf> <silero_vad.onnx> <audio.wav> [--langs fa] [--out result.txt]
//!   Goya --download <model-id> [--models-dir DIR] [--stop-after BYTES] [--out result.txt]
//!   Goya --selftest-installed <model-id> <audio.wav> [--models-dir DIR] [--out result.txt]
use crate::{catalog, engine, store};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::channel;
use std::time::Instant;

fn opt(args: &[String], name: &str) -> Option<String> {
    args.iter().position(|a| a == name).and_then(|i| args.get(i + 1)).cloned()
}

pub struct Report {
    text: String,
    out: Option<String>,
}
impl Report {
    fn line(&mut self, s: &str) {
        println!("{s}");
        self.text.push_str(s);
        self.text.push('\n');
        if let Some(p) = &self.out {
            let _ = std::fs::write(p, &self.text);
        }
    }
}

/// Runs a command-line mode; None when the arguments ask for the normal app.
pub fn run(args: &[String], models_root: std::path::PathBuf, fetcher: &dyn store::Fetcher) -> Option<i32> {
    let cmd = args.get(1)?.as_str();
    let mut r = Report { text: String::new(), out: opt(args, "--out") };
    let root = opt(args, "--models-dir").map(Into::into).unwrap_or(models_root);
    let st = store::Store::new(root);
    match cmd {
        "--version" => {
            r.line(&format!("Goya {} (tinyasr {} @ {})", env!("CARGO_PKG_VERSION"), tinyasr::version(), catalog::COMMIT));
            Some(0)
        }
        "--selftest" if args.len() >= 5 => Some(selftest(&mut r, &args[2], &args[3], &args[4], opt(args, "--langs").unwrap_or_default())),
        "--selftest-installed" if args.len() >= 4 => {
            let Some(e) = catalog::find(&args[2]) else {
                r.line("unknown model");
                return Some(2);
            };
            if !st.is_ready(&e) || !st.is_ready(&catalog::VAD) {
                r.line("model not installed");
                return Some(3);
            }
            let (a, v) = (st.model_path(&e), st.model_path(&catalog::VAD));
            Some(selftest(&mut r, &a.to_string_lossy(), &v.to_string_lossy(), &args[3], opt(args, "--langs").unwrap_or_default()))
        }
        "--download" if args.len() >= 3 => {
            let Some(e) = catalog::find(&args[2]) else {
                r.line("unknown model");
                return Some(2);
            };
            let stop_after: u64 = opt(args, "--stop-after").and_then(|s| s.parse().ok()).unwrap_or(0);
            for ent in [catalog::VAD, e] {
                let cancel = AtomicBool::new(false);
                let before = st.partial_bytes(&ent);
                let t = Instant::now();
                let mut last_pct = -1i64;
                let res = st.download(&ent, fetcher, &mut |d, tot| {
                    let pct = (d * 100 / tot.max(1)) as i64;
                    if pct / 10 != last_pct / 10 {
                        last_pct = pct;
                        println!("{} {pct}% ({d}/{tot})", ent.id);
                    }
                    if stop_after > 0 && d >= before + stop_after && ent.id != "vad" {
                        cancel.store(true, Ordering::Relaxed);
                    }
                }, &cancel);
                r.line(&format!(
                    "{}: {:?} resumed_from={} part_now={} ready={} {:.1}s",
                    ent.id,
                    res,
                    before,
                    st.partial_bytes(&ent),
                    st.is_ready(&ent),
                    t.elapsed().as_secs_f64()
                ));
                if res.is_err() {
                    return Some(if res.as_ref().err().map(|s| s.as_str()) == Some(store::CANCELLED) { 10 } else { 1 });
                }
                if ent.id != "vad" {
                    let sha = store::sha256_file(&st.model_path(&ent)).unwrap_or_default();
                    r.line(&format!("{}: unpacked {} bytes, sha256(unpacked)={}", ent.id, std::fs::metadata(st.model_path(&ent)).map(|m| m.len()).unwrap_or(0), sha));
                }
            }
            Some(0)
        }
        _ => None,
    }
}

fn selftest(r: &mut Report, asr: &str, vad: &str, wav: &str, langs: String) -> i32 {
    let audio = match crate::wav::read_16k_mono(wav) {
        Ok(a) => a,
        Err(e) => {
            r.line(&format!("wav: {e}"));
            return 2;
        }
    };
    let (tx, rx) = channel();
    let eng = engine::Engine::spawn(Box::new(move |o| {
        let _ = tx.send(o);
    }));
    let threads = engine::default_threads();
    let t = Instant::now();
    eng.send(engine::Cmd::Load { asr: asr.into(), vad: vad.into(), threads });
    match rx.recv() {
        Ok(engine::Out::Loaded(Ok(l))) => r.line(&format!("loaded in {:.2}s, langs {:?}, threads {threads}", t.elapsed().as_secs_f64(), l)),
        Ok(engine::Out::Loaded(Err(e))) => {
            r.line(&format!("load failed: {e}"));
            return 1;
        }
        _ => return 1,
    }
    eng.send(engine::Cmd::Start { langs, start_lang: String::new(), low_cpu: false });
    for c in audio.chunks(1600) {
        eng.send(engine::Cmd::Audio(c.to_vec()));
    }
    eng.send(engine::Cmd::Stop);
    let mut typer = crate::text::Typer::default();
    typer.focus(1);
    let mut final_text = String::new();
    let mut partials = 0;
    loop {
        match rx.recv() {
            Ok(engine::Out::Commit { text, join }) => {
                for a in typer.commit(&text, join) {
                    if let crate::text::Act::Text(s) = a {
                        final_text.push_str(&s);
                    }
                }
                r.line(&format!("commit: {text}"));
            }
            Ok(engine::Out::Partial { text, .. }) => {
                if !text.is_empty() {
                    partials += 1;
                }
            }
            Ok(engine::Out::Lang(l)) => r.line(&format!("language: {l}")),
            Ok(engine::Out::Stats { audio, cpu }) => r.line(&format!("audio {audio:.2}s, cpu {cpu:.2}s, RTF {:.2}", cpu / audio.max(1e-9))),
            Ok(engine::Out::Stopped) | Err(_) => break,
            _ => {}
        }
    }
    r.line(&format!("partials: {partials}"));
    r.line(&format!("TEXT: {final_text}"));
    if final_text.trim().is_empty() { 1 } else { 0 }
}

/// Fetcher for Linux / macOS host tests: curl with a header dump.
#[cfg(not(windows))]
pub struct Curl;

#[cfg(not(windows))]
impl store::Fetcher for Curl {
    fn get(&self, url: &str, offset: u64, h: &mut dyn FnMut(store::Ev) -> bool) -> Result<(), String> {
        use std::io::Read;
        let hdr = std::env::temp_dir().join(format!("goya-curl-{}.h", std::process::id()));
        let mut c = std::process::Command::new("curl");
        c.args(["-sSL", "--fail-with-body", "-D"]).arg(&hdr).arg("-A").arg("Goya/0.1");
        if offset > 0 {
            c.arg("-r").arg(format!("{offset}-"));
        }
        let mut ch = c.arg(url).stdout(std::process::Stdio::piped()).spawn().map_err(|e| e.to_string())?;
        let mut so = ch.stdout.take().unwrap();
        let mut buf = vec![0u8; 1 << 16];
        let mut sent = false;
        let status = |hdr: &std::path::Path| -> u16 {
            let t = std::fs::read_to_string(hdr).unwrap_or_default();
            t.lines().filter(|l| l.starts_with("HTTP/")).last().and_then(|l| l.split_whitespace().nth(1)).and_then(|s| s.parse().ok()).unwrap_or(0)
        };
        loop {
            let n = so.read(&mut buf).map_err(|e| e.to_string())?;
            if !sent && n > 0 {
                sent = true;
                if !h(store::Ev::Status(status(&hdr))) {
                    let _ = ch.kill();
                    return Ok(());
                }
            }
            if n == 0 {
                break;
            }
            if !h(store::Ev::Data(&buf[..n])) {
                let _ = ch.kill();
                let _ = ch.wait();
                return Ok(());
            }
        }
        let _ = ch.wait();
        if !sent {
            h(store::Ev::Status(status(&hdr)));
        }
        let _ = std::fs::remove_file(&hdr);
        Ok(())
    }
}
