//! The Windows app: a tray icon, a global hotkey, a floating bar that never takes the focus, and a settings window.
//! Everything UI runs on one thread; the recognizer, the microphone and downloads run on their own threads and
//! post messages back.
pub mod audio;
pub mod bar;
pub mod gfx;
pub mod http;
pub mod input;
pub mod settings_ui;
pub mod sys;
pub mod target;

use crate::engine::{Cmd, Engine, Out};
use crate::settings::Settings;
use crate::store::Store;
use crate::text::{self, Act, Typer};
use crate::{catalog, engine};
use std::collections::VecDeque;
use std::time::{Duration, Instant};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;

pub const WM_ENGINE: u32 = WM_APP + 1;
pub const WM_TRAY: u32 = WM_APP + 2;
pub const WM_DL: u32 = WM_APP + 3;
pub const WM_SHOWBAR: u32 = WM_APP + 4;
pub const WM_MICERR: u32 = WM_APP + 5;
const HOTKEY_ID: i32 = 1;
/// msg-window timer: typing waits for held modifier keys
const T_FLUSH: usize = 7;
/// give up waiting for modifiers after this long (the text is copied instead)
const MOD_WAIT: Duration = Duration::from_secs(4);
pub const NOTICE_NO_TARGET: &str = "جایی برای تایپ نیست — متن کپی شد";
const NOTICE_KEYS: &str = "کلیدهای Ctrl/Alt/Win رها نشد — متن کپی شد";

/// Recognizer output waiting to be typed (each one goes through the gate on its own).
enum Batch {
    Commit { text: String, join: bool },
    Partial { text: String, join: bool },
}
const MSG_CLASS: PCWSTR = w!("GoyaMsgWindow");

#[derive(Default, Clone)]
pub struct DlState {
    pub id: String,
    /// which file: "vad" or the model id
    pub file: String,
    pub done: u64,
    pub total: u64,
    /// Some when finished: Ok or the error
    pub result: Option<Result<(), String>>,
}

pub struct Download {
    pub cancel: Arc<AtomicBool>,
    pub state: Arc<Mutex<DlState>>,
}

pub struct App {
    pub hinst: HINSTANCE,
    pub msg_hwnd: HWND,
    pub bar: bar::Bar,
    pub settings_hwnd: HWND,
    pub cfg: Settings,
    pub cfg_path: PathBuf,
    pub store: Store,
    pub engine: Engine,
    out_q: Arc<Mutex<VecDeque<Out>>>,
    pub model_langs: Vec<String>,
    pub loaded: Option<String>,
    pub loading: bool,
    start_after_load: bool,
    pub listening: bool,
    audio: Option<audio::Capture>,
    pub level: Arc<AtomicU32>,
    mic_err: Arc<Mutex<Option<String>>>,
    pub mic_denied: bool,
    pub partial: String,
    recog_script: Option<bool>,
    lang_event: Option<String>,
    last_lang: String,
    typer: Typer,
    pending: VecDeque<Batch>,
    pending_since: Option<Instant>,
    /// text that could not be typed in this session (on the clipboard and on the bar)
    pub held: String,
    /// short notice on the bar (why the text was not typed)
    pub notice: String,
    pub dl: Option<Download>,
    pub status: String,
    pub hotkey_ok: bool,
    tray_added: bool,
    taskbar_created: u32,
    hide_tip_shown: bool,
}

static mut APP: *mut App = std::ptr::null_mut();

/// The app (UI thread only).
pub fn app() -> &'static mut App {
    unsafe { &mut *APP }
}
pub fn has_app() -> bool {
    unsafe { !APP.is_null() }
}

pub fn fa_digits(s: &str) -> String {
    s.chars().map(|c| if c.is_ascii_digit() { char::from_u32(0x06F0 + (c as u32 - 48)).unwrap() } else { c }).collect()
}

pub fn mb(bytes: u64) -> String {
    fa_digits(&format!("{:.1}", bytes as f64 / 1048576.0)).replace('.', "٫")
}

/// Short run log in %LOCALAPPDATA%\Goya\goya.log (started fresh each run): clicks, listening state, bar
/// geometry. The click smoke test on GitHub Actions reads it.
pub fn log(line: &str) {
    use std::io::Write;
    static START: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
    let t = START.get_or_init(std::time::Instant::now).elapsed().as_millis();
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(data_dir().join("goya.log")) {
        let _ = writeln!(f, "[{t:>7} ms] {line}");
    }
}

fn data_dir() -> PathBuf {
    let base = std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_else(std::env::temp_dir);
    base.join("Goya")
}

pub fn main() {
    let args: Vec<String> = std::env::args().collect();
    let root = data_dir().join("models");
    if args.len() > 1 && args[1] != "--autostart" && args[1] != "--show-settings" {
        unsafe {
            let _ = windows::Win32::System::Console::AttachConsole(windows::Win32::System::Console::ATTACH_PARENT_PROCESS);
        }
        if args[1] == "--test-type" {
            std::process::exit(test_type(&args));
        }
        let code = crate::cli::run(&args, root, &http::WinHttp).unwrap_or_else(|| {
            println!("Goya {}: unknown option. Options: --version, --selftest, --download, --selftest-installed", env!("CARGO_PKG_VERSION"));
            2
        });
        std::process::exit(code);
    }
    unsafe { run_app(root) }
}

unsafe fn run_app(root: PathBuf) {
    // one instance: a second launch shows the bar of the first
    let _mutex = windows::Win32::System::Threading::CreateMutexW(None, true, w!("Local\\GoyaVoiceTyping.SingleInstance"));
    if GetLastError() == ERROR_ALREADY_EXISTS {
        if let Ok(h) = FindWindowW(MSG_CLASS, PCWSTR::null()) {
            let _ = PostMessageW(h, WM_SHOWBAR, WPARAM(0), LPARAM(0));
        }
        return;
    }
    let _ = std::fs::create_dir_all(data_dir());
    let _ = std::fs::write(data_dir().join("goya.log"), "");
    log(&format!("Goya {} started", env!("CARGO_PKG_VERSION")));
    let _ = windows::Win32::UI::HiDpi::SetProcessDpiAwarenessContext(windows::Win32::UI::HiDpi::DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_APARTMENTTHREADED);
    sys::init_common_controls();
    gfx::startup();
    gfx::load_fonts();
    let hinst: HINSTANCE = GetModuleHandleW(PCWSTR::null()).unwrap_or_default().into();

    let wc = WNDCLASSEXW {
        cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
        lpfnWndProc: Some(msg_proc),
        hInstance: hinst,
        lpszClassName: MSG_CLASS,
        hIcon: sys::app_icon(hinst, 32),
        ..Default::default()
    };
    RegisterClassExW(&wc);
    let msg_hwnd = CreateWindowExW(WINDOW_EX_STYLE(0), MSG_CLASS, w!("Goya"), WS_OVERLAPPED, 0, 0, 0, 0, HWND::default(), HMENU::default(), hinst, None).unwrap_or_default();

    let cfg_path = data_dir().join("settings.ini");
    let cfg = Settings::load(&cfg_path);
    let out_q: Arc<Mutex<VecDeque<Out>>> = Arc::new(Mutex::new(VecDeque::new()));
    let q2 = out_q.clone();
    let mh = msg_hwnd.0 as isize;
    let engine = Engine::spawn(Box::new(move |o| {
        q2.lock().unwrap().push_back(o);
        let _ = PostMessageW(HWND(mh as *mut _), WM_ENGINE, WPARAM(0), LPARAM(0));
    }));
    let taskbar_created = RegisterWindowMessageW(w!("TaskbarCreated"));

    let boxed = Box::new(App {
        hinst,
        msg_hwnd,
        bar: bar::Bar::default(),
        settings_hwnd: HWND::default(),
        cfg,
        cfg_path,
        store: Store::new(root),
        engine,
        out_q,
        model_langs: Vec::new(),
        loaded: None,
        loading: false,
        start_after_load: false,
        listening: false,
        audio: None,
        level: Arc::new(AtomicU32::new(0)),
        mic_err: Arc::new(Mutex::new(None)),
        mic_denied: false,
        partial: String::new(),
        recog_script: None,
        lang_event: None,
        last_lang: String::new(),
        typer: Typer::default(),
        pending: VecDeque::new(),
        pending_since: None,
        held: String::new(),
        notice: String::new(),
        dl: None,
        status: String::new(),
        hotkey_ok: false,
        tray_added: false,
        taskbar_created,
        hide_tip_shown: false,
    });
    APP = Box::into_raw(boxed);
    let a = app();
    a.model_langs = catalog::find(&a.cfg.model).map(|e| e.lang_list().iter().map(|s| s.to_string()).collect()).unwrap_or_default();
    a.add_tray();
    a.register_hotkey();
    bar::create(hinst);
    let autostart = std::env::args().any(|x| x == "--autostart");
    if !autostart || a.cfg.bar_visible {
        a.show_bar(true);
    }
    if a.model_ready(&a.cfg.model.clone()) {
        a.load_model();
        if std::env::args().any(|x| x == "--show-settings") {
            settings_ui::open();
        }
    } else {
        // first run (or the model is missing / was pinned to a new version): get it
        settings_ui::open();
        let id = a.cfg.model.clone();
        a.start_download(&id, true);
    }

    let mut msg = MSG::default();
    while GetMessageW(&mut msg, HWND::default(), 0, 0).as_bool() {
        let sh = app().settings_hwnd;
        if !sh.is_invalid() && IsDialogMessageW(sh, &msg).as_bool() {
            continue;
        }
        let _ = TranslateMessage(&msg);
        DispatchMessageW(&msg);
    }
    let a = app();
    a.stop_listening();
    a.cfg.save(&a.cfg_path);
    if let Some(d) = &a.dl {
        d.cancel.store(true, Ordering::Relaxed);
    }
    a.remove_tray();
    drop(Box::from_raw(APP));
    APP = std::ptr::null_mut();
}

unsafe extern "system" fn msg_proc(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if !has_app() {
        return DefWindowProcW(h, m, wp, lp);
    }
    let a = app();
    match m {
        WM_ENGINE => {
            a.drain_engine();
            LRESULT(0)
        }
        WM_HOTKEY => {
            if wp.0 as i32 == HOTKEY_ID {
                log("hotkey -> toggle listening");
                a.toggle_listening();
            }
            LRESULT(0)
        }
        WM_TRAY => {
            match (lp.0 as u32) & 0xFFFF {
                WM_LBUTTONUP => a.show_bar(!a.bar.visible()),
                WM_RBUTTONUP | WM_CONTEXTMENU => a.show_menu(),
                _ => {}
            }
            LRESULT(0)
        }
        WM_TIMER if wp.0 == T_FLUSH => {
            a.flush();
            LRESULT(0)
        }
        WM_DL => {
            a.on_download();
            LRESULT(0)
        }
        WM_MICERR => {
            let e = a.mic_err.lock().unwrap().take();
            if let Some(e) = e {
                a.stop_listening();
                a.status = format!("خطای میکروفون: {e}");
                a.bar.redraw();
            }
            LRESULT(0)
        }
        WM_SHOWBAR => {
            a.show_bar(true);
            LRESULT(0)
        }
        WM_COMMAND => {
            a.menu_command((wp.0 & 0xFFFF) as u32);
            LRESULT(0)
        }
        WM_ENDSESSION | WM_QUERYENDSESSION => {
            a.cfg.save(&a.cfg_path);
            LRESULT(1)
        }
        _ if m == a.taskbar_created && m != 0 => {
            a.tray_added = false;
            a.add_tray();
            LRESULT(0)
        }
        _ => DefWindowProcW(h, m, wp, lp),
    }
}

// menu ids
const ID_BAR: u32 = 100;
const ID_LISTEN: u32 = 101;
const ID_LANG0: u32 = 110;
const ID_MODELS: u32 = 130;
const ID_SETTINGS: u32 = 131;
const ID_AUTOSTART: u32 = 132;
const ID_EXIT: u32 = 199;

impl App {
    pub fn save(&self) {
        self.cfg.save(&self.cfg_path);
    }

    pub fn model_ready(&self, id: &str) -> bool {
        catalog::find(id).map(|e| self.store.is_ready(&e)).unwrap_or(false) && self.store.is_ready(&catalog::VAD)
    }

    pub fn hotkey_label(&self) -> String {
        sys::hotkey_label(self.cfg.hotkey_mods, self.cfg.hotkey_vk)
    }

    // ---------- tray ----------
    fn tray_data(&self) -> NOTIFYICONDATAW {
        let mut d = NOTIFYICONDATAW {
            cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: self.msg_hwnd,
            uID: 1,
            uFlags: NIF_MESSAGE | NIF_ICON | NIF_TIP,
            uCallbackMessage: WM_TRAY,
            hIcon: if self.listening { sys::rec_icon(self.hinst, 16) } else { sys::app_icon(self.hinst, 16) },
            ..Default::default()
        };
        let tip = if self.listening { "گویا — در حال شنیدن".to_string() } else { format!("گویا — {}", self.hotkey_label()) };
        for (i, c) in tip.encode_utf16().take(127).enumerate() {
            d.szTip[i] = c;
        }
        d
    }

    fn add_tray(&mut self) {
        let d = self.tray_data();
        unsafe {
            self.tray_added = Shell_NotifyIconW(if self.tray_added { NIM_MODIFY } else { NIM_ADD }, &d).as_bool() || self.tray_added;
        }
    }

    fn remove_tray(&mut self) {
        let d = self.tray_data();
        unsafe {
            let _ = Shell_NotifyIconW(NIM_DELETE, &d);
        }
    }

    fn balloon(&self, title: &str, text: &str) {
        let mut d = self.tray_data();
        d.uFlags |= NIF_INFO;
        for (i, c) in title.encode_utf16().take(63).enumerate() {
            d.szInfoTitle[i] = c;
        }
        for (i, c) in text.encode_utf16().take(255).enumerate() {
            d.szInfo[i] = c;
        }
        d.dwInfoFlags = NIIF_INFO;
        unsafe {
            let _ = Shell_NotifyIconW(NIM_MODIFY, &d);
        }
    }

    pub fn lang_options(&self) -> Vec<String> {
        let mut v = vec!["auto".to_string()];
        v.extend(self.model_langs.iter().cloned());
        v
    }

    pub fn show_menu(&mut self) {
        unsafe {
            let m = CreatePopupMenu().unwrap_or_default();
            let rtl = MENU_ITEM_FLAGS((MFT_RIGHTORDER | MFT_RIGHTJUSTIFY).0);
            let add = |id: u32, text: &str, checked: bool, grayed: bool| {
                let mut f = MF_STRING | rtl;
                if checked {
                    f |= MF_CHECKED;
                }
                if grayed {
                    f |= MF_GRAYED;
                }
                let _ = AppendMenuW(m, f, id as usize, &gfx::hstr(text));
            };
            add(ID_LISTEN, &if self.listening { format!("توقف شنیدن\t{}", self.hotkey_label()) } else { format!("شروع شنیدن\t{}", self.hotkey_label()) }, false, false);
            add(ID_BAR, if self.bar.visible() { "پنهان کردن نوار" } else { "نمایش نوار" }, false, false);
            let _ = AppendMenuW(m, MF_SEPARATOR, 0, PCWSTR::null());
            let sub = CreatePopupMenu().unwrap_or_default();
            for (i, l) in self.lang_options().iter().enumerate() {
                let mut f = MF_STRING | rtl;
                if *l == self.cfg.lang {
                    f |= MF_CHECKED;
                }
                let _ = AppendMenuW(sub, f, (ID_LANG0 + i as u32) as usize, &gfx::hstr(&catalog::lang_name(l)));
            }
            let _ = AppendMenuW(m, MF_POPUP | MF_STRING | rtl, sub.0 as usize, w!("زبان"));
            add(ID_MODELS, "مدیریت مدل‌ها…", false, false);
            add(ID_SETTINGS, "تنظیمات…", false, false);
            add(ID_AUTOSTART, "اجرا با شروع ویندوز", sys::autostart_enabled(), false);
            let _ = AppendMenuW(m, MF_SEPARATOR, 0, PCWSTR::null());
            add(ID_EXIT, "خروج", false, false);
            let mut pt = POINT::default();
            let _ = GetCursorPos(&mut pt);
            // the menu needs the foreground; give it back afterwards so typing goes where the user was
            let prev = GetForegroundWindow();
            let _ = SetForegroundWindow(self.msg_hwnd);
            let cmd = TrackPopupMenuEx(m, (TPM_RETURNCMD | TPM_RIGHTBUTTON | TPM_LAYOUTRTL).0, pt.x, pt.y, self.msg_hwnd, None);
            let _ = PostMessageW(self.msg_hwnd, WM_NULL, WPARAM(0), LPARAM(0));
            let _ = DestroyMenu(m);
            if !prev.is_invalid() && prev != self.msg_hwnd {
                let _ = SetForegroundWindow(prev);
            }
            if cmd.0 != 0 {
                self.menu_command(cmd.0 as u32);
            }
        }
    }

    fn menu_command(&mut self, id: u32) {
        match id {
            ID_LISTEN => self.toggle_listening(),
            ID_BAR => self.show_bar(!self.bar.visible()),
            ID_MODELS | ID_SETTINGS => settings_ui::open(),
            ID_AUTOSTART => {
                sys::set_autostart(!sys::autostart_enabled());
                settings_ui::refresh();
            }
            ID_EXIT => unsafe {
                if let Some(d) = &self.dl {
                    d.cancel.store(true, Ordering::Relaxed);
                }
                let _ = DestroyWindow(self.bar.hwnd);
                if !self.settings_hwnd.is_invalid() {
                    let _ = DestroyWindow(self.settings_hwnd);
                }
                PostQuitMessage(0);
            },
            x if (ID_LANG0..ID_LANG0 + 20).contains(&x) => {
                if let Some(l) = self.lang_options().get((x - ID_LANG0) as usize).cloned() {
                    self.set_lang(&l);
                }
            }
            _ => {}
        }
    }

    // ---------- bar ----------
    pub fn show_bar(&mut self, show: bool) {
        self.bar.show(show);
        self.cfg.bar_visible = show;
        self.save();
        if !show && !self.hide_tip_shown {
            self.hide_tip_shown = true;
            self.balloon("گویا در نوار وظیفه است", &format!("برای نمایش دوباره روی نماد گویا بزنید. میانبر شنیدن: {}", self.hotkey_label()));
        }
    }

    pub fn set_lang(&mut self, l: &str) {
        self.cfg.lang = l.to_string();
        self.save();
        if self.listening {
            // restart the session in the new language (the old one's text is finalized first)
            self.engine.send(Cmd::Start { langs: self.session_langs(), start_lang: self.last_lang.clone(), low_cpu: self.cfg.low_cpu });
        }
        self.bar.redraw();
        settings_ui::refresh();
    }

    fn session_langs(&self) -> String {
        if self.cfg.lang != "auto" && self.model_langs.contains(&self.cfg.lang) {
            self.cfg.lang.clone()
        } else {
            String::new()
        }
    }

    // ---------- hotkey ----------
    pub fn register_hotkey(&mut self) -> bool {
        unsafe {
            let _ = UnregisterHotKey(self.msg_hwnd, HOTKEY_ID);
            self.hotkey_ok = RegisterHotKey(self.msg_hwnd, HOTKEY_ID, HOT_KEY_MODIFIERS(self.cfg.hotkey_mods) | MOD_NOREPEAT, self.cfg.hotkey_vk).is_ok();
        }
        if !self.hotkey_ok {
            self.status = format!("میانبر {} آزاد نیست؛ در تنظیمات میانبر دیگری انتخاب کنید", self.hotkey_label());
        }
        self.add_tray();
        self.hotkey_ok
    }

    // ---------- model ----------
    pub fn load_model(&mut self) {
        let Some(e) = catalog::find(&self.cfg.model) else { return };
        self.stop_listening();
        self.loading = true;
        self.loaded = None;
        self.model_langs = e.lang_list().iter().map(|s| s.to_string()).collect();
        if self.cfg.lang != "auto" && !self.model_langs.contains(&self.cfg.lang) {
            self.cfg.lang = "auto".into();
            self.save();
        }
        self.engine.send(Cmd::Load { asr: self.store.model_path(&e), vad: self.store.model_path(&catalog::VAD), threads: engine::default_threads() });
        self.bar.redraw();
    }

    /// Download `id` (and the VAD if missing); `use_after`: switch to it when done.
    pub fn start_download(&mut self, id: &str, use_after: bool) {
        if self.dl.is_some() {
            return;
        }
        let Some(e) = catalog::find(id) else { return };
        let cancel = Arc::new(AtomicBool::new(false));
        let state = Arc::new(Mutex::new(DlState { id: id.to_string(), file: String::new(), done: 0, total: e.gz_size, result: None }));
        if use_after {
            self.cfg.model = id.to_string();
            self.save();
        }
        let (c2, s2) = (cancel.clone(), state.clone());
        let root = self.store.root.clone();
        let mh = self.msg_hwnd.0 as isize;
        std::thread::Builder::new()
            .name("goya-download".into())
            .spawn(move || {
                let st = Store::new(root);
                let post = || unsafe {
                    let _ = PostMessageW(HWND(mh as *mut _), WM_DL, WPARAM(0), LPARAM(0));
                };
                let mut res = Ok(());
                for ent in [catalog::VAD, e] {
                    s2.lock().unwrap().file = ent.id.to_string();
                    let mut last = 0u64;
                    let r = st.download(&ent, &http::WinHttp, &mut |d, t| {
                        if d.saturating_sub(last) >= 256 * 1024 || d == t {
                            last = d;
                            let mut g = s2.lock().unwrap();
                            g.done = d;
                            g.total = t;
                            drop(g);
                            post();
                        }
                    }, &c2);
                    if r.is_err() {
                        res = r;
                        break;
                    }
                }
                s2.lock().unwrap().result = Some(res);
                post();
            })
            .ok();
        self.dl = Some(Download { cancel, state });
        self.bar.redraw();
        settings_ui::refresh();
    }

    pub fn cancel_download(&mut self) {
        if let Some(d) = &self.dl {
            d.cancel.store(true, Ordering::Relaxed);
        }
    }

    fn on_download(&mut self) {
        let Some(d) = &self.dl else { return };
        let st = d.state.lock().unwrap().clone();
        if let Some(r) = st.result {
            self.dl = None;
            match r {
                Ok(()) => {
                    self.status = format!("مدل «{}» آماده است", catalog::find(&st.id).map(|e| e.title).unwrap_or(""));
                    if st.id == self.cfg.model {
                        self.load_model();
                    }
                }
                Err(e) if e == crate::store::CANCELLED => self.status = "دانلود متوقف شد؛ دفعهٔ بعد از همان‌جا ادامه می‌یابد".into(),
                Err(e) => self.status = format!("دانلود نشد: {e} — اتصال اینترنت را بررسی و دوباره امتحان کنید"),
            }
        }
        self.bar.redraw();
        settings_ui::refresh();
    }

    pub fn use_model(&mut self, id: &str) {
        if self.model_ready(id) {
            self.cfg.model = id.to_string();
            self.save();
            self.load_model();
            settings_ui::refresh();
        } else {
            self.start_download(id, true);
        }
    }

    // ---------- listening ----------
    pub fn toggle_listening(&mut self) {
        if self.listening {
            self.stop_listening();
        } else {
            self.start_listening();
        }
    }

    pub fn start_listening(&mut self) {
        if self.listening {
            return;
        }
        if !self.model_ready(&self.cfg.model.clone()) {
            log("listening: model missing -> download");
            settings_ui::open();
            let id = self.cfg.model.clone();
            self.start_download(&id, true);
            return;
        }
        if self.loaded.as_deref() != Some(self.cfg.model.as_str()) {
            log("listening: waiting for the model to load");
            self.start_after_load = true;
            if !self.loading {
                self.load_model();
            }
            return;
        }
        self.engine.send(Cmd::Start { langs: self.session_langs(), start_lang: self.last_lang.clone(), low_cpu: self.cfg.low_cpu });
        let me = self.mic_err.clone();
        let mh = self.msg_hwnd.0 as isize;
        match audio::start(self.engine.sender(), self.level.clone(), Box::new(move |e| {
            *me.lock().unwrap() = Some(e);
            unsafe {
                let _ = PostMessageW(HWND(mh as *mut _), WM_MICERR, WPARAM(0), LPARAM(0));
            }
        })) {
            Ok(c) => {
                self.audio = Some(c);
                self.listening = true;
                self.mic_denied = false;
                self.status.clear();
                self.partial.clear();
                self.held.clear();
                self.notice.clear();
                self.bar.set_anim(true);
                self.add_tray();
                log("listening: started (mic open)");
            }
            Err(e) => {
                log(&format!("listening: mic could not start: {e}"));
                self.engine.send(Cmd::Stop);
                if e == audio::DENIED {
                    self.mic_denied = true;
                    self.status = "ویندوز اجازهٔ میکروفون را نداده است".into();
                    self.bar.redraw();
                    let r = unsafe {
                        MessageBoxW(
                            HWND::default(),
                            w!("ویندوز به برنامه‌های دسکتاپ اجازهٔ استفاده از میکروفون را نداده است.\n\nدر صفحه‌ای که باز می‌شود «Microphone access» و «Let desktop apps access your microphone» را روشن کنید، بعد دوباره میکروفون گویا را بزنید.\n\nصفحهٔ تنظیمات میکروفون باز شود؟"),
                            w!("گویا — اجازهٔ میکروفون"),
                            MB_YESNO | MB_ICONINFORMATION | MB_RTLREADING | MB_RIGHT | MB_TOPMOST,
                        )
                    };
                    if r == IDYES {
                        sys::open_url("ms-settings:privacy-microphone");
                    }
                } else {
                    self.status = format!("میکروفون باز نشد: {e}");
                    self.bar.redraw();
                }
            }
        }
    }

    pub fn stop_listening(&mut self) {
        if !self.listening {
            return;
        }
        self.audio = None; // stops and joins the mic thread
        self.listening = false;
        self.engine.send(Cmd::Stop);
        self.level.store(0, Ordering::Relaxed);
        self.bar.set_anim(false);
        self.add_tray();
        log("listening: stopped");
    }

    // ---------- typing (gated) ----------
    fn queue(&mut self, b: Batch) {
        // live mode: only the newest not-final text matters
        if matches!(b, Batch::Partial { .. }) && matches!(self.pending.back(), Some(Batch::Partial { .. })) {
            self.pending.pop_back();
        }
        self.pending.push_back(b);
        self.flush();
    }

    /// Text that will not be typed: kept on the bar and copied to the clipboard.
    fn hold(&mut self, text: &str, notice: &str) {
        let t = text.trim();
        if t.is_empty() {
            return;
        }
        if !self.held.is_empty() {
            self.held.push(' ');
        }
        self.held.push_str(t);
        let ok = target::copy_to_clipboard(self.msg_hwnd, &self.held);
        self.notice = notice.to_string();
        log(&format!("held {} chars (clipboard {})", t.chars().count(), if ok { "ok" } else { "FAILED" }));
    }

    /// Types what is waiting: first waits until no modifier key is held (never injecting key-ups), then asks the
    /// gate before every batch, so focus moving to a non-text place mid-dictation pauses typing.
    pub fn flush(&mut self) {
        if self.pending.is_empty() {
            self.pending_since = None;
            unsafe {
                let _ = KillTimer(self.msg_hwnd, T_FLUSH);
            }
            return;
        }
        let mods = input::modifiers_down(self.cfg.hotkey_vk);
        if !mods.is_empty() {
            let since = *self.pending_since.get_or_insert_with(|| {
                log(&format!("typing waits: {} held", mods.join("+")));
                Instant::now()
            });
            if since.elapsed() > MOD_WAIT {
                log(&format!("typing gave up waiting for {}", mods.join("+")));
                self.typer.forget();
                while let Some(b) = self.pending.pop_front() {
                    if let Batch::Commit { text, .. } = b {
                        self.hold(&text, NOTICE_KEYS);
                    }
                }
                self.pending_since = None;
                unsafe {
                    let _ = KillTimer(self.msg_hwnd, T_FLUSH);
                }
                self.bar.redraw();
            } else {
                unsafe {
                    SetTimer(self.msg_hwnd, T_FLUSH, 40, None);
                }
            }
            return;
        }
        self.pending_since = None;
        unsafe {
            let _ = KillTimer(self.msg_hwnd, T_FLUSH);
        }
        while let Some(b) = self.pending.pop_front() {
            let t = target::check();
            log(&format!("{} [{} ms]", crate::gate::describe(&t.probe, t.verdict), t.ms));
            if !t.verdict.allowed() {
                self.typer.forget();
                if let Batch::Commit { text, .. } = b {
                    self.hold(&text, NOTICE_NO_TARGET);
                }
                continue;
            }
            self.typer.focus(t.key());
            let (acts, commit) = match &b {
                Batch::Commit { text, join } => (self.typer.commit(text, *join), true),
                Batch::Partial { text, join } => {
                    (if text.is_empty() { self.typer.clear_partial() } else { self.typer.partial(text, *join) }, false)
                }
            };
            let sent = input::type_acts(&acts, t.fg, self.cfg.hotkey_vk);
            if sent.complete {
                if commit {
                    self.notice.clear();
                }
            } else {
                log(&format!("typing interrupted after {} chars: {}", sent.chars, sent.why));
                self.typer.forget();
                if commit {
                    let all: String = acts.iter().filter_map(|a| if let Act::Text(s) = a { Some(s.as_str()) } else { None }).collect();
                    let rest: String = all.chars().skip(sent.chars).collect();
                    self.hold(&rest, NOTICE_NO_TARGET);
                }
            }
        }
        self.bar.redraw();
    }

    // ---------- recognizer output ----------
    fn drain_engine(&mut self) {
        loop {
            let o = self.out_q.lock().unwrap().pop_front();
            let Some(o) = o else { break };
            match o {
                Out::Loaded(Ok(langs)) => {
                    self.loading = false;
                    self.loaded = Some(self.cfg.model.clone());
                    log(&format!("model loaded: {}", self.cfg.model));
                    self.model_langs = langs;
                    self.status.clear();
                    if std::mem::take(&mut self.start_after_load) {
                        self.start_listening();
                    }
                    settings_ui::refresh();
                }
                Out::Loaded(Err(e)) => {
                    self.loading = false;
                    self.start_after_load = false;
                    if let Some(ent) = catalog::find(&self.cfg.model) {
                        self.store.invalidate(&ent);
                    }
                    self.status = format!("مدل باز نشد ({e})؛ دوباره دانلود می‌شود");
                    settings_ui::open();
                    let id = self.cfg.model.clone();
                    self.start_download(&id, true);
                }
                Out::Commit { text, join } => {
                    let t = if self.cfg.punctuation { text } else { text::strip_punct(&text) };
                    if let Some(s) = text::latest_script(&t) {
                        self.recog_script = Some(s);
                    }
                    self.queue(Batch::Commit { text: t, join });
                }
                Out::Partial { text, join } => {
                    if let Some(s) = text::latest_script(&text) {
                        self.recog_script = Some(s);
                    }
                    let t = if self.cfg.punctuation { text.clone() } else { text::strip_punct(&text) };
                    if self.cfg.live_typing {
                        self.queue(Batch::Partial { text: t, join });
                    }
                    self.partial = text;
                }
                Out::Lang(l) => {
                    self.last_lang = l.clone();
                    self.lang_event = Some(l);
                }
                Out::Stopped => {
                    self.partial.clear();
                }
                Out::Stats { .. } => {}
            }
        }
        self.bar.redraw();
    }

    fn notice_line(&self) -> String {
        if self.held.is_empty() {
            self.notice.clone()
        } else {
            format!("{}: {}", self.notice, self.held)
        }
    }

    /// Text shown on the bar's status / mic pill.
    pub fn bar_status(&self) -> (String, u32) {
        // (text, kind: 0 normal, 1 listening, 2 needs action, 3 busy, 4 notice: text not typed)
        if let Some(d) = &self.dl {
            let s = d.state.lock().unwrap();
            let pct = if s.total > 0 { s.done * 100 / s.total } else { 0 };
            let what = if s.file == "vad" { "آماده‌سازی" } else { "دانلود مدل" };
            return (fa_digits(&format!("{what} {pct}٪")), 3);
        }
        if self.loading {
            return ("در حال بارگذاری مدل…".into(), 3);
        }
        if self.listening {
            if !self.partial.is_empty() {
                return (self.partial.clone(), 1);
            }
            if !self.notice.is_empty() {
                return (self.notice_line(), 4);
            }
            return ("در حال شنیدن…".into(), 1);
        }
        if !self.notice.is_empty() {
            return (self.notice_line(), 4);
        }
        if !self.model_ready(&self.cfg.model) {
            return ("دانلود مدل".into(), 2);
        }
        if self.mic_denied {
            return ("اجازهٔ میکروفون".into(), 2);
        }
        if !self.status.is_empty() {
            return (self.status.clone(), 0);
        }
        ("بزنید و بگویید".into(), 0)
    }
}

/// `Goya.exe --test-type TEXT [--delay MS] [--out FILE]`: runs the real typing path once (wait for modifiers,
/// gate, SendInput or clipboard) against whatever has the focus after the delay, without the UI. Exit codes:
/// 0 typed, 3 blocked (copied to the clipboard), 4 typing interrupted, 5 modifiers never released. Used by the
/// GitHub Actions smoke tests.
fn test_type(args: &[String]) -> i32 {
    let opt = |n: &str| args.iter().position(|a| a == n).and_then(|i| args.get(i + 1)).cloned();
    let text = args.get(2).cloned().unwrap_or_default();
    let out = opt("--out");
    let delay: u64 = opt("--delay").and_then(|s| s.parse().ok()).unwrap_or(0);
    let _ = std::fs::create_dir_all(data_dir());
    let mut report = String::new();
    let mut line = |s: &str| {
        println!("{s}");
        log(&format!("test-type: {s}"));
        report.push_str(s);
        report.push('\n');
        if let Some(p) = &out {
            let _ = std::fs::write(p, &report);
        }
    };
    std::thread::sleep(Duration::from_millis(delay));
    let t0 = Instant::now();
    let mut waited = false;
    loop {
        let m = input::modifiers_down(0);
        if m.is_empty() {
            break;
        }
        if !waited {
            line(&format!("waiting for {}", m.join("+")));
            waited = true;
        }
        if t0.elapsed() > MOD_WAIT {
            line("RESULT: modifiers never released");
            return 5;
        }
        std::thread::sleep(Duration::from_millis(40));
    }
    if waited {
        line(&format!("modifiers released after {} ms", t0.elapsed().as_millis()));
    }
    let t = target::check();
    line(&format!("{} [{} ms]", crate::gate::describe(&t.probe, t.verdict), t.ms));
    let code = if t.verdict.allowed() {
        let sent = input::type_acts(&[Act::Text(text.clone())], t.fg, 0);
        if sent.complete {
            line(&format!("RESULT: typed {} chars", sent.chars));
            0
        } else {
            line(&format!("RESULT: interrupted after {} chars ({})", sent.chars, sent.why));
            4
        }
    } else {
        let ok = target::copy_to_clipboard(HWND::default(), &text);
        line(&format!("RESULT: blocked, nothing typed; clipboard {}", if ok { "set" } else { "FAILED" }));
        3
    };
    std::thread::sleep(Duration::from_millis(300));
    let fg_after = unsafe { GetForegroundWindow() };
    line(&format!("foreground before={:?} after={:?} same={}", t.fg.0, fg_after.0, t.fg == fg_after));
    code
}
