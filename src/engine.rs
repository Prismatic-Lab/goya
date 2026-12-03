//! The recognizer thread: owns the tinyasr models and the live session. Audio chunks arrive over a channel (queued
//! chunks are pushed together, so a slow re-decode never drops audio); results go out through a callback.
use std::path::PathBuf;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::time::Instant;
use tinyasr::{Event, Files, Models, Options, Session, Word};

pub enum Cmd {
    Load { asr: PathBuf, vad: PathBuf, threads: usize },
    Start { langs: String, start_lang: String, low_cpu: bool },
    Audio(Vec<f32>),
    /// finish the sentence (final text out), keep listening with a fresh session; Out::Flushed(token) after
    Flush(u32),
    Stop,
    Unload,
    Quit,
}

#[derive(Debug, Clone)]
pub enum Out {
    Loaded(Result<Vec<String>, String>),
    /// final text (`join`: its first word attaches to what came before without a space)
    Commit { text: String, join: bool },
    /// the not-final text, replacing the previous one ("" when nothing is pending)
    Partial { text: String, join: bool },
    Lang(String),
    Flushed(u32),
    Stopped,
    /// seconds of audio processed and seconds spent (for the real-time factor)
    Stats { audio: f64, cpu: f64 },
}

pub struct Engine {
    tx: Sender<Cmd>,
    th: Option<std::thread::JoinHandle<()>>,
}

pub fn join_words(w: &[Word]) -> (String, bool) {
    let mut s = String::new();
    for (i, x) in w.iter().enumerate() {
        if i > 0 && !x.join {
            s.push(' ');
        }
        s.push_str(&x.text);
    }
    (s, w.first().map(|x| x.join).unwrap_or(false))
}

impl Engine {
    pub fn spawn(out: Box<dyn Fn(Out) + Send>) -> Engine {
        let (tx, rx) = channel();
        let th = std::thread::Builder::new()
            .name("goya-asr".into())
            .stack_size(8 << 20)
            .spawn(move || worker(rx, out))
            .expect("thread");
        Engine { tx, th: Some(th) }
    }
    pub fn send(&self, c: Cmd) {
        let _ = self.tx.send(c);
    }
    pub fn sender(&self) -> Sender<Cmd> {
        self.tx.clone()
    }
}

impl Drop for Engine {
    fn drop(&mut self) {
        let _ = self.tx.send(Cmd::Quit);
        if let Some(t) = self.th.take() {
            let _ = t.join();
        }
    }
}

/// Threads for the models: the physical cores, at most 4 (more brings little; see tinyasr.h).
pub fn default_threads() -> usize {
    let n = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(2);
    (if n >= 4 { n / 2 } else { n }).clamp(1, 4)
}

fn emit(out: &dyn Fn(Out), evs: Vec<Event>) {
    for e in evs {
        match e {
            Event::Commit(w) => {
                let (text, join) = join_words(&w);
                if !text.is_empty() {
                    out(Out::Commit { text, join });
                }
            }
            Event::Partial { open, tail } => {
                let mut all = open;
                all.extend(tail);
                let (text, join) = join_words(&all);
                out(Out::Partial { text, join });
            }
            Event::Language(l) => out(Out::Lang(l)),
            Event::Eou { .. } => {}
        }
    }
}

fn worker(rx: Receiver<Cmd>, out: Box<dyn Fn(Out) + Send>) {
    let out: &dyn Fn(Out) = &*out;
    let mut models: Option<Box<Models>> = None;
    // The session borrows the boxed models; it is always dropped before they are.
    let mut session: Option<Session<'static>> = None;
    let mut sess_args: Option<(String, String, bool)> = None;
    let mut pending: Option<Cmd> = None;
    let t0 = Instant::now();
    let (mut audio_s, mut cpu_s) = (0.0f64, 0.0f64);

    let new_session = |m: &Models, langs: &str, start: &str, low: bool| -> Session<'static> {
        // SAFETY: the Box<Models> outlives every session (sessions are dropped before models change).
        let m: &'static Models = unsafe { &*(m as *const Models) };
        let l: Vec<&str> = langs.split(',').map(|s| s.trim()).filter(|s| !s.is_empty()).collect();
        let opt = Options {
            start_lang: start.to_string(),
            clock: Some(Box::new(move || t0.elapsed().as_secs_f64())),
            low_cpu: low,
            ..Options::default()
        };
        Session::new(m, &l, opt)
    };

    loop {
        let cmd = match pending.take() {
            Some(c) => c,
            None => match rx.recv() {
                Ok(c) => c,
                Err(_) => break,
            },
        };
        match cmd {
            Cmd::Load { asr, vad, threads } => {
                session = None;
                sess_args = None;
                models = None;
                let r = (|| -> Result<Box<Models>, String> {
                    let a = std::fs::read(&asr).map_err(|e| format!("{}: {e}", asr.display()))?;
                    let v = std::fs::read(&vad).map_err(|e| format!("{}: {e}", vad.display()))?;
                    let mut m = Models::load(Files { asr: &a, vad: &v }).map_err(|e| e.to_string())?;
                    if threads > 1 {
                        m.set_threads(threads);
                    }
                    Ok(Box::new(m))
                })();
                match r {
                    Ok(m) => {
                        let langs = m.langs().iter().map(|s| s.to_string()).collect();
                        models = Some(m);
                        out(Out::Loaded(Ok(langs)));
                    }
                    Err(e) => out(Out::Loaded(Err(e))),
                }
            }
            Cmd::Unload => {
                session = None;
                sess_args = None;
                models = None;
            }
            Cmd::Start { langs, start_lang, low_cpu } => {
                if let Some(mut s) = session.take() {
                    emit(out, s.finish());
                }
                if let Some(m) = models.as_deref() {
                    session = Some(new_session(m, &langs, &start_lang, low_cpu));
                    sess_args = Some((langs, start_lang, low_cpu));
                }
            }
            Cmd::Audio(mut x) => {
                // take every chunk already queued
                while let Ok(c) = rx.try_recv() {
                    match c {
                        Cmd::Audio(y) => x.extend_from_slice(&y),
                        other => {
                            pending = Some(other);
                            break;
                        }
                    }
                }
                if let Some(s) = session.as_mut() {
                    let t = Instant::now();
                    let evs = s.push(&x);
                    cpu_s += t.elapsed().as_secs_f64();
                    audio_s += x.len() as f64 / 16000.0;
                    emit(out, evs);
                }
            }
            Cmd::Flush(tok) => {
                if let Some(mut s) = session.take() {
                    emit(out, s.finish());
                    let lang = s.lang().to_string();
                    drop(s);
                    if let (Some(m), Some((l, _, low))) = (models.as_deref(), sess_args.as_ref()) {
                        session = Some(new_session(m, l, &lang, *low));
                    }
                }
                out(Out::Partial { text: String::new(), join: false });
                out(Out::Flushed(tok));
            }
            Cmd::Stop => {
                if let Some(mut s) = session.take() {
                    let t = Instant::now();
                    emit(out, s.finish());
                    cpu_s += t.elapsed().as_secs_f64();
                }
                sess_args = None;
                out(Out::Partial { text: String::new(), join: false });
                out(Out::Stats { audio: audio_s, cpu: cpu_s });
                out(Out::Stopped);
            }
            Cmd::Quit => break,
        }
    }
    drop(session);
    drop(models);
}
