//! Installed models: <root>/<id>/<file> + manifest.json {id, file, sha256, size, gz_size, commit, tinyasr}.
//! A model is ready when its manifest's sha256 (of the .gz) equals the catalog's pin and the unpacked file has the
//! recorded size. Download: HTTP Range resume from download.part (survives restarts), sha256 check, gunzip, atomic
//! rename. An app update keeps %LOCALAPPDATA%\Goya, so it never downloads a model again unless the pin changes.
use crate::catalog::{self, Entry};
use sha2::{Digest, Sha256};
use std::fs::{self, File, OpenOptions};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

/// What an HTTP fetch reports: first the status (and the total length if known), then the body in pieces.
pub enum Ev<'a> {
    Status(u16),
    Data(&'a [u8]),
}

pub trait Fetcher {
    /// GET `url` from byte `offset` (a Range request when > 0). The handler returns false to cancel.
    fn get(&self, url: &str, offset: u64, h: &mut dyn FnMut(Ev) -> bool) -> Result<(), String>;
}

pub struct Store {
    pub root: PathBuf,
}

pub const CANCELLED: &str = "cancelled";

fn json_str(s: &str, key: &str) -> Option<String> {
    let k = format!("\"{key}\"");
    let i = s.find(&k)? + k.len();
    let rest = s[i..].trim_start().strip_prefix(':')?.trim_start();
    if let Some(r) = rest.strip_prefix('"') {
        Some(r[..r.find('"')?].to_string())
    } else {
        let end = rest.find(|c: char| !(c.is_ascii_digit() || c == '-')).unwrap_or(rest.len());
        Some(rest[..end].to_string())
    }
}

impl Store {
    pub fn new(root: PathBuf) -> Store {
        Store { root }
    }
    pub fn dir(&self, e: &Entry) -> PathBuf {
        self.root.join(e.id)
    }
    pub fn model_path(&self, e: &Entry) -> PathBuf {
        self.dir(e).join(e.file())
    }
    fn manifest_path(&self, e: &Entry) -> PathBuf {
        self.dir(e).join("manifest.json")
    }
    fn part_path(&self, e: &Entry) -> PathBuf {
        self.dir(e).join("download.part")
    }

    pub fn is_ready(&self, e: &Entry) -> bool {
        let Ok(m) = fs::read_to_string(self.manifest_path(e)) else { return false };
        if json_str(&m, "sha256").as_deref() != Some(e.sha256) {
            return false;
        }
        let size: u64 = json_str(&m, "size").and_then(|s| s.parse().ok()).unwrap_or(0);
        fs::metadata(self.model_path(e)).map(|md| md.len() == size && size > 0).unwrap_or(false)
    }

    /// Bytes of an unfinished download (resumable).
    pub fn partial_bytes(&self, e: &Entry) -> u64 {
        fs::metadata(self.part_path(e)).map(|m| m.len()).unwrap_or(0)
    }

    /// The engine refused the file: forget it so it is downloaded again.
    pub fn invalidate(&self, e: &Entry) {
        let _ = fs::remove_file(self.manifest_path(e));
        let _ = fs::remove_file(self.model_path(e));
    }

    pub fn delete(&self, e: &Entry) {
        let _ = fs::remove_dir_all(self.dir(e));
    }

    /// Downloads (resuming) and installs `e`. progress(done, total) is called as bytes arrive.
    pub fn download(&self, e: &Entry, f: &dyn Fetcher, progress: &mut dyn FnMut(u64, u64), cancel: &AtomicBool) -> Result<(), String> {
        if self.is_ready(e) {
            return Ok(());
        }
        let dir = self.dir(e);
        fs::create_dir_all(&dir).map_err(|x| format!("{}: {x}", dir.display()))?;
        let part = self.part_path(e);
        let mut last_err = String::from("no source");
        for base in catalog::mirrors() {
            let url = format!("{base}{}", e.gz_name());
            for _attempt in 0..3 {
                if cancel.load(Ordering::Relaxed) {
                    return Err(CANCELLED.into());
                }
                let mut have = self.partial_bytes(e);
                if have > e.gz_size {
                    let _ = fs::remove_file(&part);
                    have = 0;
                }
                if have < e.gz_size {
                    match self.fetch_into(&url, &part, have, e.gz_size, f, progress, cancel) {
                        Ok(()) => {}
                        Err(x) if x == CANCELLED => return Err(x),
                        Err(x) => {
                            last_err = x;
                            continue;
                        }
                    }
                }
                // verify
                let got = self.partial_bytes(e);
                if got != e.gz_size {
                    last_err = format!("size {got} != {}", e.gz_size);
                    if got > e.gz_size {
                        let _ = fs::remove_file(&part);
                    }
                    continue;
                }
                let sha = sha256_file(&part)?;
                if sha != e.sha256 {
                    let _ = fs::remove_file(&part);
                    last_err = format!("sha256 mismatch from {base}");
                    break; // this mirror serves another file: next mirror
                }
                return self.install(e, &part);
            }
        }
        Err(last_err)
    }

    #[allow(clippy::too_many_arguments)]
    fn fetch_into(&self, url: &str, part: &Path, have: u64, total: u64, f: &dyn Fetcher, progress: &mut dyn FnMut(u64, u64), cancel: &AtomicBool) -> Result<(), String> {
        let mut file: Option<File> = None;
        let mut done = have;
        let mut err: Option<String> = None;
        progress(done, total);
        let r = f.get(url, have, &mut |ev| {
            if cancel.load(Ordering::Relaxed) {
                err = Some(CANCELLED.into());
                return false;
            }
            match ev {
                Ev::Status(s) => {
                    let o = match s {
                        206 if have > 0 => OpenOptions::new().append(true).open(part),
                        200 => {
                            done = 0;
                            File::create(part)
                        }
                        416 => {
                            err = Some("416".into());
                            let _ = fs::remove_file(part);
                            return false;
                        }
                        _ => {
                            err = Some(format!("HTTP {s}"));
                            return false;
                        }
                    };
                    match o {
                        Ok(fl) => file = Some(fl),
                        Err(x) => {
                            err = Some(x.to_string());
                            return false;
                        }
                    }
                    true
                }
                Ev::Data(d) => {
                    let Some(fl) = file.as_mut() else { return false };
                    if let Err(x) = fl.write_all(d) {
                        err = Some(x.to_string());
                        return false;
                    }
                    done += d.len() as u64;
                    progress(done, total);
                    true
                }
            }
        });
        if let Some(fl) = file.as_mut() {
            let _ = fl.flush();
        }
        if let Some(e) = err {
            return Err(e);
        }
        r
    }

    fn install(&self, e: &Entry, part: &Path) -> Result<(), String> {
        let out = self.model_path(e);
        let tmp = out.with_extension("tmp");
        let mut gz = flate2::read::GzDecoder::new(std::io::BufReader::new(File::open(part).map_err(|x| x.to_string())?));
        let mut w = std::io::BufWriter::new(File::create(&tmp).map_err(|x| x.to_string())?);
        let mut buf = vec![0u8; 1 << 16];
        let mut size = 0u64;
        loop {
            let n = gz.read(&mut buf).map_err(|x| format!("gunzip: {x}"))?;
            if n == 0 {
                break;
            }
            w.write_all(&buf[..n]).map_err(|x| x.to_string())?;
            size += n as u64;
        }
        w.flush().map_err(|x| x.to_string())?;
        drop(w);
        let _ = fs::remove_file(&out);
        fs::rename(&tmp, &out).map_err(|x| x.to_string())?;
        let manifest = format!(
            "{{\"id\":\"{}\",\"file\":\"{}\",\"sha256\":\"{}\",\"size\":{},\"gz_size\":{},\"commit\":\"{}\",\"tinyasr\":{}}}\n",
            e.id, e.file(), e.sha256, size, e.gz_size, catalog::COMMIT, tinyasr::version()
        );
        let mp = self.manifest_path(e);
        let mt = mp.with_extension("tmp");
        fs::write(&mt, manifest).map_err(|x| x.to_string())?;
        let _ = fs::remove_file(&mp);
        fs::rename(&mt, &mp).map_err(|x| x.to_string())?;
        let _ = fs::remove_file(part);
        Ok(())
    }
}

pub fn sha256_file(p: &Path) -> Result<String, String> {
    let mut f = File::open(p).map_err(|x| x.to_string())?;
    let mut h = Sha256::new();
    let mut buf = vec![0u8; 1 << 16];
    loop {
        let n = f.read(&mut buf).map_err(|x| x.to_string())?;
        if n == 0 {
            break;
        }
        h.update(&buf[..n]);
    }
    Ok(h.finalize().iter().map(|b| format!("{b:02x}")).collect())
}
