//! Microphone capture with WASAPI (shared mode, event driven). First asks Windows to convert to 16 kHz mono PCM16
//! (AUTOCONVERTPCM); if the driver refuses, captures the mix format and converts here (resample.rs).
//! 100 ms chunks go to the recognizer thread; the level (0..1) is published for the mic animation.
use crate::engine::Cmd;
use crate::resample::Resampler;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::mpsc::Sender;
use std::sync::Arc;
use windows::core::GUID;
use windows::Win32::Foundation::{CloseHandle, WAIT_OBJECT_0};
use windows::Win32::Media::Audio::*;
use windows::Win32::Media::KernelStreaming::{KSDATAFORMAT_SUBTYPE_PCM, WAVE_FORMAT_EXTENSIBLE};
use windows::Win32::Media::Multimedia::{KSDATAFORMAT_SUBTYPE_IEEE_FLOAT, WAVE_FORMAT_IEEE_FLOAT};
use windows::Win32::System::Com::*;
use windows::Win32::System::Threading::{CreateEventW, WaitForSingleObject};

pub struct Capture {
    stop: Arc<AtomicBool>,
    th: Option<std::thread::JoinHandle<()>>,
}

impl Drop for Capture {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(t) = self.th.take() {
            let _ = t.join();
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    I16,
    I24,
    I32,
    F32,
}

/// E_ACCESSDENIED: Windows privacy settings block microphone access for desktop apps.
pub const DENIED: &str = "denied";

pub fn start(tx: Sender<Cmd>, level: Arc<AtomicU32>, on_error: Box<dyn Fn(String) + Send>) -> Result<Capture, String> {
    let stop = Arc::new(AtomicBool::new(false));
    let st = stop.clone();
    let (rtx, rrx) = std::sync::mpsc::channel::<Result<(), String>>();
    let th = std::thread::Builder::new()
        .name("goya-mic".into())
        .spawn(move || unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            match open() {
                Err(e) => {
                    let _ = rtx.send(Err(e));
                }
                Ok(s) => {
                    let _ = rtx.send(Ok(()));
                    if let Err(e) = run(s, &tx, &level, &st) {
                        on_error(e);
                    }
                }
            }
            level.store(0f32.to_bits(), Ordering::Relaxed);
            CoUninitialize();
        })
        .map_err(|e| e.to_string())?;
    match rrx.recv_timeout(std::time::Duration::from_secs(5)) {
        Ok(Ok(())) => Ok(Capture { stop, th: Some(th) }),
        Ok(Err(e)) => {
            let _ = th.join();
            Err(e)
        }
        Err(_) => {
            stop.store(true, Ordering::Relaxed);
            Err("میکروفون پاسخ نداد".into())
        }
    }
}

struct Stream {
    client: IAudioClient,
    cap: IAudioCaptureClient,
    event: windows::Win32::Foundation::HANDLE,
    kind: Kind,
    ch: usize,
    rate: u32,
    converted: bool,
}

fn herr(e: windows::core::Error) -> String {
    if e.code().0 as u32 == 0x80070005 {
        DENIED.into()
    } else {
        format!("{} (0x{:08X})", e.message(), e.code().0 as u32)
    }
}

unsafe fn open() -> Result<Stream, String> {
    let en: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).map_err(herr)?;
    let dev = en.GetDefaultAudioEndpoint(eCapture, eConsole).map_err(|e| {
        if e.code().0 as u32 == 0x80070490 { "میکروفونی پیدا نشد".to_string() } else { herr(e) }
    })?;
    let event = CreateEventW(None, false, false, None).map_err(herr)?;
    // 1) Windows converts to 16 kHz mono PCM16
    let want = WAVEFORMATEX {
        wFormatTag: WAVE_FORMAT_PCM as u16,
        nChannels: 1,
        nSamplesPerSec: 16000,
        nAvgBytesPerSec: 32000,
        nBlockAlign: 2,
        wBitsPerSample: 16,
        cbSize: 0,
    };
    let client: IAudioClient = dev.Activate(CLSCTX_ALL, None).map_err(herr)?;
    let flags = AUDCLNT_STREAMFLAGS_EVENTCALLBACK | AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM | AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY;
    let s = match client.Initialize(AUDCLNT_SHAREMODE_SHARED, flags, 1_000_000, 0, &want, None) {
        Ok(()) => Some((client, Kind::I16, 1usize, 16000u32, true)),
        Err(e) if e.code().0 as u32 == 0x80070005 => return Err(DENIED.into()),
        Err(_) => None,
    };
    let (client, kind, ch, rate, converted) = match s {
        Some(s) => s,
        None => {
            // 2) the device's own mix format
            let client: IAudioClient = dev.Activate(CLSCTX_ALL, None).map_err(herr)?;
            let mix = client.GetMixFormat().map_err(herr)?;
            let f = &*mix;
            let mut tag = f.wFormatTag as u32;
            if tag == WAVE_FORMAT_EXTENSIBLE {
                let ext = &*(mix as *const WAVEFORMATEXTENSIBLE);
                let sub: GUID = ext.SubFormat;
                tag = if sub == KSDATAFORMAT_SUBTYPE_IEEE_FLOAT {
                    WAVE_FORMAT_IEEE_FLOAT
                } else if sub == KSDATAFORMAT_SUBTYPE_PCM {
                    WAVE_FORMAT_PCM
                } else {
                    0
                };
            }
            let kind = match (tag, f.wBitsPerSample) {
                (t, 32) if t == WAVE_FORMAT_IEEE_FLOAT => Kind::F32,
                (t, 16) if t == WAVE_FORMAT_PCM => Kind::I16,
                (t, 24) if t == WAVE_FORMAT_PCM => Kind::I24,
                (t, 32) if t == WAVE_FORMAT_PCM => Kind::I32,
                _ => {
                    CoTaskMemFree(Some(mix as *const _));
                    return Err("قالب صدای میکروفون پشتیبانی نمی‌شود".into());
                }
            };
            let (ch, rate) = (f.nChannels as usize, f.nSamplesPerSec);
            let r = client.Initialize(AUDCLNT_SHAREMODE_SHARED, AUDCLNT_STREAMFLAGS_EVENTCALLBACK, 1_000_000, 0, mix, None);
            CoTaskMemFree(Some(mix as *const _));
            r.map_err(herr)?;
            (client, kind, ch, rate, false)
        }
    };
    client.SetEventHandle(event).map_err(herr)?;
    let cap: IAudioCaptureClient = client.GetService().map_err(herr)?;
    Ok(Stream { client, cap, event, kind, ch, rate, converted })
}

unsafe fn run(s: Stream, tx: &Sender<Cmd>, level: &AtomicU32, stop: &AtomicBool) -> Result<(), String> {
    s.client.Start().map_err(herr)?;
    let mut rs = Resampler::new(s.rate);
    let mut acc: Vec<f32> = Vec::with_capacity(3200);
    let mut frame: Vec<f32> = Vec::new();
    let bps = match s.kind {
        Kind::I16 => 2,
        Kind::I24 => 3,
        Kind::I32 | Kind::F32 => 4,
    };
    let result = loop {
        if stop.load(Ordering::Relaxed) {
            break Ok(());
        }
        if WaitForSingleObject(s.event, 200) != WAIT_OBJECT_0 {
            continue;
        }
        loop {
            let n = match s.cap.GetNextPacketSize() {
                Ok(n) => n,
                Err(e) => return finish(&s, Err(herr(e))),
            };
            if n == 0 {
                break;
            }
            let mut data: *mut u8 = std::ptr::null_mut();
            let mut frames = 0u32;
            let mut flags = 0u32;
            if let Err(e) = s.cap.GetBuffer(&mut data, &mut frames, &mut flags, None, None) {
                return finish(&s, Err(herr(e)));
            }
            let samples = frames as usize * s.ch;
            frame.clear();
            if flags & (AUDCLNT_BUFFERFLAGS_SILENT.0 as u32) != 0 || data.is_null() {
                frame.resize(samples, 0.0);
            } else {
                let b = std::slice::from_raw_parts(data, samples * bps);
                match s.kind {
                    Kind::I16 => frame.extend(b.chunks_exact(2).map(|x| i16::from_le_bytes([x[0], x[1]]) as f32 / 32768.0)),
                    Kind::I24 => frame.extend(b.chunks_exact(3).map(|x| (i32::from_le_bytes([0, x[0], x[1], x[2]]) >> 8) as f32 / 8388608.0)),
                    Kind::I32 => frame.extend(b.chunks_exact(4).map(|x| i32::from_le_bytes([x[0], x[1], x[2], x[3]]) as f32 / 2147483648.0)),
                    Kind::F32 => frame.extend(b.chunks_exact(4).map(|x| f32::from_le_bytes([x[0], x[1], x[2], x[3]]))),
                }
            }
            let _ = s.cap.ReleaseBuffer(frames);
            if s.converted {
                acc.extend_from_slice(&frame);
            } else {
                acc.extend(rs.push(&frame, s.ch));
            }
            while acc.len() >= 1600 {
                let chunk: Vec<f32> = acc.drain(..1600).collect();
                let rms = (chunk.iter().map(|v| v * v).sum::<f32>() / chunk.len() as f32).sqrt();
                let db = 20.0 * rms.max(1e-6).log10();
                level.store((((db + 60.0) / 50.0).clamp(0.0, 1.0)).to_bits(), Ordering::Relaxed);
                if tx.send(Cmd::Audio(chunk)).is_err() {
                    return finish(&s, Ok(()));
                }
            }
        }
    };
    finish(&s, result)
}

unsafe fn finish(s: &Stream, r: Result<(), String>) -> Result<(), String> {
    let _ = s.client.Stop();
    let _ = CloseHandle(s.event);
    r
}
