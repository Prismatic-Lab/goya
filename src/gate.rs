//! The editable-target gate (since 0.1.2): Goya only sends keystrokes when the focused thing is a text field.
//! Typing into the desktop, the taskbar, Start/search or an Explorer item view does type-to-select and can launch
//! programs, so those are always blocked, and anything that does not look like an editable text control is blocked
//! too (the text is copied to the clipboard instead). Pure decision logic here (unit-tested on any host); the
//! Windows side (crate::win::target) fills a `Probe` from the foreground window, GetGUIThreadInfo and UI Automation.

/// UI Automation control type ids (UIA_*ControlTypeId).
#[allow(dead_code)]
pub mod ct {
    pub const BUTTON: i32 = 50000;
    pub const CALENDAR: i32 = 50001;
    pub const CHECKBOX: i32 = 50002;
    pub const COMBOBOX: i32 = 50003;
    pub const EDIT: i32 = 50004;
    pub const HYPERLINK: i32 = 50005;
    pub const IMAGE: i32 = 50006;
    pub const LISTITEM: i32 = 50007;
    pub const LIST: i32 = 50008;
    pub const MENU: i32 = 50009;
    pub const MENUBAR: i32 = 50010;
    pub const MENUITEM: i32 = 50011;
    pub const PROGRESSBAR: i32 = 50012;
    pub const RADIOBUTTON: i32 = 50013;
    pub const SCROLLBAR: i32 = 50014;
    pub const SLIDER: i32 = 50015;
    pub const SPINNER: i32 = 50016;
    pub const STATUSBAR: i32 = 50017;
    pub const TAB: i32 = 50018;
    pub const TABITEM: i32 = 50019;
    pub const TEXT: i32 = 50020;
    pub const TOOLBAR: i32 = 50021;
    pub const TOOLTIP: i32 = 50022;
    pub const TREE: i32 = 50023;
    pub const TREEITEM: i32 = 50024;
    pub const CUSTOM: i32 = 50025;
    pub const GROUP: i32 = 50026;
    pub const THUMB: i32 = 50027;
    pub const DATAGRID: i32 = 50028;
    pub const DATAITEM: i32 = 50029;
    pub const DOCUMENT: i32 = 50030;
    pub const SPLITBUTTON: i32 = 50031;
    pub const WINDOW: i32 = 50032;
    pub const PANE: i32 = 50033;
    pub const HEADER: i32 = 50034;
    pub const HEADERITEM: i32 = 50035;
    pub const TABLE: i32 = 50036;
    pub const TITLEBAR: i32 = 50037;
    pub const SEPARATOR: i32 = 50038;
    pub const SEMANTICZOOM: i32 = 50039;
    pub const APPBAR: i32 = 50040;

    pub fn name(id: i32) -> &'static str {
        const N: [&str; 41] = [
            "Button", "Calendar", "CheckBox", "ComboBox", "Edit", "Hyperlink", "Image", "ListItem", "List", "Menu",
            "MenuBar", "MenuItem", "ProgressBar", "RadioButton", "ScrollBar", "Slider", "Spinner", "StatusBar", "Tab",
            "TabItem", "Text", "ToolBar", "ToolTip", "Tree", "TreeItem", "Custom", "Group", "Thumb", "DataGrid",
            "DataItem", "Document", "SplitButton", "Window", "Pane", "Header", "HeaderItem", "Table", "TitleBar",
            "Separator", "SemanticZoom", "AppBar",
        ];
        if (BUTTON..=APPBAR).contains(&id) {
            N[(id - BUTTON) as usize]
        } else {
            "?"
        }
    }
}

/// What UI Automation says about the focused element.
#[derive(Debug, Clone, Default)]
pub struct Uia {
    pub control_type: i32,
    pub class: String,
    pub framework: String,
    pub enabled: bool,
    pub focusable: bool,
    pub has_focus: bool,
    /// ValuePattern: None = not supported, Some(read-only?)
    pub value_readonly: Option<bool>,
    /// TextPattern supported
    pub text_pattern: bool,
}

/// Everything the gate looks at, gathered right before a batch of keystrokes.
#[derive(Debug, Clone, Default)]
pub struct Probe {
    /// there is a foreground window at all
    pub has_fg: bool,
    pub fg_class: String,
    /// executable file name of the foreground window's process, lowercase ("explorer.exe")
    pub fg_exe: String,
    /// the foreground window is one of Goya's own
    pub own: bool,
    /// Goya's own window and the keyboard focus is in its (writable) test box
    pub own_test_box: bool,
    /// class of the window with the keyboard focus in the foreground thread (GetGUIThreadInfo.hwndFocus)
    pub focus_class: String,
    /// the foreground thread has a system caret (GetGUIThreadInfo.hwndCaret / caret rect)
    pub caret: bool,
    /// None: UI Automation gave no answer (failed / timed out)
    pub uia: Option<Uia>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    Allow(&'static str),
    Block(&'static str),
}

impl Verdict {
    pub fn allowed(self) -> bool {
        matches!(self, Verdict::Allow(_))
    }
    pub fn reason(self) -> &'static str {
        match self {
            Verdict::Allow(r) | Verdict::Block(r) => r,
        }
    }
}

/// Foreground window classes of the Windows shell where typed letters select icons / open things.
const SHELL_CLASSES: &[&str] = &[
    "Progman",                              // desktop
    "WorkerW",                              // desktop (with wallpaper slideshow / after Win+D)
    "Shell_TrayWnd",                        // taskbar
    "Shell_SecondaryTrayWnd",               // taskbar on other monitors
    "NotifyIconOverflowWindow",             // tray overflow (Win10)
    "TopLevelWindowForOverflowXamlIsland",  // tray overflow (Win11)
    "Xaml_WindowedPopupClass",              // shell flyouts
    "MultitaskingViewFrame",                // Alt+Tab / Task view
    "XamlExplorerHostIslandWindow",         // Alt+Tab / Task view (Win11)
    "ForegroundStaging",                    // transient shell window
    "TaskListThumbnailWnd",                 // taskbar thumbnails
    "DV2ControlHost",                       // Start (Win7-10)
    "#32768",                               // a popup menu
    "Button",                               // Start button (old)
];

/// Processes that are Start, search, Action Center and other shell surfaces: never typed into.
const SHELL_EXES: &[&str] = &[
    "startmenuexperiencehost.exe",
    "searchhost.exe",
    "searchapp.exe",
    "searchui.exe",
    "shellexperiencehost.exe",
    "lockapp.exe",
];

/// Win32 classes that are list/tree views (type-to-select; Enter/space open things).
const ITEM_VIEW_CLASSES: &[&str] = &["SysListView32", "SysTreeView32", "DirectUIHWND", "SHELLDLL_DefView"];

/// Win32 classes of real text editors (used only when UI Automation gives no answer).
const EDIT_CLASSES: &[&str] = &["Edit", "RichEdit20W", "RichEdit20A", "RICHEDIT50W", "RichEditD2DPT", "Scintilla", "_WwG", "TMemo", "TEdit"];

fn eq_any(s: &str, list: &[&str]) -> bool {
    list.iter().any(|c| c.eq_ignore_ascii_case(s))
}

/// Control types that are never a place to type text into.
fn non_text(t: i32) -> bool {
    use ct::*;
    matches!(
        t,
        BUTTON | CALENDAR | CHECKBOX | HYPERLINK | IMAGE | LIST | LISTITEM | MENU | MENUBAR | MENUITEM | PROGRESSBAR
            | RADIOBUTTON | SCROLLBAR | SLIDER | SPINNER | STATUSBAR | TAB | TABITEM | TOOLBAR | TOOLTIP | TREE
            | TREEITEM | THUMB | DATAGRID | SPLITBUTTON | TITLEBAR | SEPARATOR | HEADER | HEADERITEM | TABLE
            | SEMANTICZOOM | APPBAR
    )
}

/// The decision. Errs on the side of blocking: a blocked sentence is copied to the clipboard and shown on the
/// bar, while a wrong "allow" can launch programs.
pub fn decide(p: &Probe) -> Verdict {
    use Verdict::*;
    if !p.has_fg {
        return Block("no foreground window");
    }
    if p.own {
        // Goya's own windows: only its settings test box (a plain Edit) takes text; never UIA (own UI thread).
        return if p.own_test_box { Allow("goya test box") } else { Block("goya window") };
    }
    if eq_any(&p.fg_class, SHELL_CLASSES) {
        return Block("shell window (desktop/taskbar/start)");
    }
    if eq_any(&p.fg_exe, SHELL_EXES) {
        return Block("start/search");
    }
    if p.fg_class == "Windows.UI.Core.CoreWindow" && p.fg_exe == "explorer.exe" {
        return Block("shell window (desktop/taskbar/start)");
    }
    let explorer = p.fg_exe == "explorer.exe";
    match &p.uia {
        Some(u) => {
            if !u.enabled {
                return Block("focused control disabled");
            }
            if !u.focusable && !u.has_focus {
                return Block("focused element not keyboard-focusable");
            }
            if explorer {
                // File Explorer: only its real text boxes (address bar, search box, rename box)
                return if u.control_type == ct::EDIT && u.value_readonly != Some(true) {
                    Allow("explorer text box")
                } else {
                    Block("explorer item view")
                };
            }
            let ro = u.value_readonly;
            match u.control_type {
                ct::EDIT => {
                    if ro == Some(true) {
                        Block("read-only edit")
                    } else {
                        Allow("edit")
                    }
                }
                ct::DOCUMENT => match ro {
                    Some(false) => Allow("editable document"),
                    Some(true) => Block("read-only document"),
                    None if u.text_pattern && p.caret => Allow("document with caret"),
                    None => Block("document without caret"),
                },
                ct::COMBOBOX => {
                    if ro == Some(false) {
                        Allow("editable combo box")
                    } else {
                        Block("combo box")
                    }
                }
                ct::DATAITEM => {
                    // a spreadsheet cell types; a list view row only selects
                    if ro == Some(false) && !eq_any(&p.focus_class, ITEM_VIEW_CLASSES) {
                        Allow("editable cell")
                    } else {
                        Block("list item")
                    }
                }
                t if non_text(t) => Block("not a text control"),
                _ => {
                    if eq_any(&p.focus_class, ITEM_VIEW_CLASSES) {
                        Block("item view")
                    } else if ro == Some(false) {
                        Allow("editable value")
                    } else if u.text_pattern && p.caret {
                        Allow("text with caret")
                    } else {
                        Block("not a text control")
                    }
                }
            }
        }
        None => {
            // no UI Automation answer: trust only a real caret in a non-list window
            if explorer || eq_any(&p.focus_class, ITEM_VIEW_CLASSES) {
                Block("item view (no UIA)")
            } else if p.caret && eq_any(&p.focus_class, EDIT_CLASSES) {
                Allow("edit class with caret (no UIA)")
            } else if p.caret {
                Allow("caret (no UIA)")
            } else {
                Block("no UIA and no caret")
            }
        }
    }
}

/// True when the answer may just be a browser that has not built its accessibility tree yet (first UIA query):
/// worth asking once more after a short pause.
pub fn worth_retry(p: &Probe, v: Verdict) -> bool {
    if v.allowed() {
        return false;
    }
    let browserish = p.fg_class.starts_with("Chrome_WidgetWin") || p.fg_class == "MozillaWindowClass";
    browserish && p.uia.as_ref().map(|u| matches!(u.control_type, ct::PANE | ct::DOCUMENT | ct::WINDOW | ct::CUSTOM | ct::GROUP)).unwrap_or(true)
}

/// One log line for goya.log.
pub fn describe(p: &Probe, v: Verdict) -> String {
    let u = match &p.uia {
        Some(u) => format!(
            "uia={}({}) class={:?} fw={:?} value={} text={} enabled={} focusable={} focus={}",
            ct::name(u.control_type),
            u.control_type,
            u.class,
            u.framework,
            match u.value_readonly {
                None => "none",
                Some(true) => "readonly",
                Some(false) => "editable",
            },
            u.text_pattern,
            u.enabled,
            u.focusable,
            u.has_focus
        ),
        None => "uia=none".into(),
    };
    format!(
        "gate: {} ({}) fg={:?} exe={:?} focus={:?} caret={} {}",
        if v.allowed() { "ALLOWED" } else { "BLOCKED" },
        v.reason(),
        p.fg_class,
        p.fg_exe,
        p.focus_class,
        p.caret,
        u
    )
}

/// Keys that must be up before Goya types (a held Ctrl/Alt/Win turns typed characters into shortcuts):
/// Shift, Ctrl, Alt (left/right) and both Win keys, as virtual-key codes.
pub const MODIFIER_VKS: [(u16, &str); 8] = [
    (0xA0, "LShift"),
    (0xA1, "RShift"),
    (0xA2, "LCtrl"),
    (0xA3, "RCtrl"),
    (0xA4, "LAlt"),
    (0xA5, "RAlt"),
    (0x5B, "LWin"),
    (0x5C, "RWin"),
];

#[cfg(test)]
mod tests {
    use super::*;

    fn app(fg: &str, exe: &str, focus: &str, caret: bool, uia: Option<Uia>) -> Probe {
        Probe { has_fg: true, fg_class: fg.into(), fg_exe: exe.into(), focus_class: focus.into(), caret, uia, ..Default::default() }
    }
    fn u(t: i32, ro: Option<bool>, tp: bool) -> Option<Uia> {
        Some(Uia { control_type: t, enabled: true, focusable: true, has_focus: true, value_readonly: ro, text_pattern: tp, ..Default::default() })
    }

    #[test]
    fn shell_is_blocked() {
        for fg in ["Progman", "WorkerW", "Shell_TrayWnd", "Shell_SecondaryTrayWnd", "MultitaskingViewFrame", "#32768"] {
            // even if UIA claims an edit (e.g. a desktop icon being renamed) or there is a caret
            assert!(!decide(&app(fg, "explorer.exe", "SysListView32", true, u(ct::EDIT, Some(false), true))).allowed(), "{fg}");
            assert!(!decide(&app(fg, "explorer.exe", "", false, None)).allowed(), "{fg}");
        }
        for exe in ["startmenuexperiencehost.exe", "searchhost.exe", "searchapp.exe", "shellexperiencehost.exe"] {
            assert!(!decide(&app("Windows.UI.Core.CoreWindow", exe, "Windows.UI.Core.CoreWindow", true, u(ct::EDIT, Some(false), true))).allowed(), "{exe}");
        }
        assert!(!decide(&Probe::default()).allowed());
    }

    #[test]
    fn explorer() {
        // item view (Win10/11 DirectUI list) — blocked
        assert_eq!(decide(&app("CabinetWClass", "explorer.exe", "DirectUIHWND", false, u(ct::LISTITEM, Some(false), false))), Verdict::Block("explorer item view"));
        assert!(!decide(&app("CabinetWClass", "explorer.exe", "DirectUIHWND", false, u(ct::LIST, None, false))).allowed());
        assert!(!decide(&app("CabinetWClass", "explorer.exe", "DirectUIHWND", true, None)).allowed());
        // address bar / search / rename box — a real edit
        assert!(decide(&app("CabinetWClass", "explorer.exe", "Edit", true, u(ct::EDIT, Some(false), true))).allowed());
    }

    #[test]
    fn own_windows() {
        let mut p = app("GoyaSettings", "goya.exe", "Edit", true, None);
        p.own = true;
        assert!(!decide(&p).allowed());
        p.own_test_box = true;
        assert!(decide(&p).allowed());
    }

    #[test]
    fn editors_and_browsers_allowed() {
        // classic Notepad / any Win32 edit
        assert!(decide(&app("Notepad", "notepad.exe", "Edit", true, u(ct::EDIT, Some(false), true))).allowed());
        // Windows 11 Notepad (RichEditD2DPT, document with ValuePattern)
        assert!(decide(&app("Notepad", "notepad.exe", "RichEditD2DPT", true, u(ct::DOCUMENT, Some(false), true))).allowed());
        // Word: document + TextPattern + caret, no ValuePattern
        assert!(decide(&app("OpusApp", "winword.exe", "_WwG", true, u(ct::DOCUMENT, None, true))).allowed());
        // Chrome / Edge textarea and contenteditable (Telegram Web): Edit, or a Group with an editable value
        let ch = "Chrome_WidgetWin_1";
        assert!(decide(&app(ch, "chrome.exe", "Chrome_RenderWidgetHostHWND", false, u(ct::EDIT, Some(false), true))).allowed());
        assert!(decide(&app(ch, "msedge.exe", "Chrome_RenderWidgetHostHWND", false, u(ct::GROUP, Some(false), true))).allowed());
        // Electron (VS Code's hidden textarea, Discord) and Qt (Telegram Desktop)
        assert!(decide(&app(ch, "code.exe", "Chrome_RenderWidgetHostHWND", false, u(ct::EDIT, Some(false), true))).allowed());
        assert!(decide(&app("Qt51517QWindowIcon", "telegram.exe", "Qt51517QWindowIcon", false, u(ct::EDIT, Some(false), true))).allowed());
        // Firefox
        assert!(decide(&app("MozillaWindowClass", "firefox.exe", "MozillaWindowClass", true, u(ct::EDIT, Some(false), true))).allowed());
        // Excel-like cell
        assert!(decide(&app("XLMAIN", "excel.exe", "EXCEL7", false, u(ct::DATAITEM, Some(false), false))).allowed());
    }

    #[test]
    fn non_editable_blocked() {
        let ch = "Chrome_WidgetWin_1";
        // a web page with nothing focused: the document, read-only
        assert!(!decide(&app(ch, "chrome.exe", "Chrome_RenderWidgetHostHWND", false, u(ct::DOCUMENT, Some(true), true))).allowed());
        // ... or a document without ValuePattern and without caret
        assert!(!decide(&app(ch, "chrome.exe", "Chrome_RenderWidgetHostHWND", false, u(ct::DOCUMENT, None, true))).allowed());
        // buttons, links, list items, menus, tabs, tree items
        for t in [ct::BUTTON, ct::HYPERLINK, ct::LISTITEM, ct::MENUITEM, ct::TABITEM, ct::TREEITEM, ct::CHECKBOX, ct::SPLITBUTTON] {
            assert!(!decide(&app("SomeApp", "app.exe", "SomeApp", true, u(t, Some(false), true))).allowed(), "{t}");
        }
        // read-only edit, disabled edit, unfocusable thing
        assert!(!decide(&app("SomeApp", "app.exe", "Edit", true, u(ct::EDIT, Some(true), true))).allowed());
        let mut d = u(ct::EDIT, Some(false), true).unwrap();
        d.enabled = false;
        assert!(!decide(&app("SomeApp", "app.exe", "Edit", true, Some(d.clone()))).allowed());
        d.enabled = true;
        d.focusable = false;
        d.has_focus = false;
        assert!(!decide(&app("SomeApp", "app.exe", "Edit", true, Some(d))).allowed());
        // a pane / window with no editable value and no caret
        assert!(!decide(&app("SomeApp", "app.exe", "SomeApp", false, u(ct::PANE, None, false))).allowed());
        assert!(!decide(&app("SomeApp", "app.exe", "SomeApp", false, u(ct::WINDOW, None, true))).allowed());
        // a list view row in another program (file dialogs) is not a spreadsheet cell
        assert!(!decide(&app("#32770", "app.exe", "SysListView32", false, u(ct::DATAITEM, Some(false), false))).allowed());
        // a custom control inside a list view
        assert!(!decide(&app("SomeApp", "app.exe", "SysListView32", true, u(ct::CUSTOM, Some(false), false))).allowed());
    }

    #[test]
    fn fallback_without_uia() {
        assert!(decide(&app("SomeApp", "app.exe", "Edit", true, None)).allowed());
        assert!(decide(&app("SomeApp", "app.exe", "SomeCanvas", true, None)).allowed());
        assert!(!decide(&app("SomeApp", "app.exe", "SomeCanvas", false, None)).allowed());
        assert!(!decide(&app("SomeApp", "app.exe", "SysListView32", true, None)).allowed());
        assert!(!decide(&app("CabinetWClass", "explorer.exe", "Edit", true, None)).allowed());
    }

    #[test]
    fn retry_only_for_unsure_browsers() {
        let p = app("Chrome_WidgetWin_1", "chrome.exe", "Chrome_RenderWidgetHostHWND", false, u(ct::PANE, None, false));
        assert!(worth_retry(&p, decide(&p)));
        let p = app("Chrome_WidgetWin_1", "chrome.exe", "x", false, u(ct::BUTTON, None, false));
        assert!(!worth_retry(&p, decide(&p)));
        let p = app("Notepad", "notepad.exe", "x", false, u(ct::PANE, None, false));
        assert!(!worth_retry(&p, decide(&p)));
    }

    #[test]
    fn log_line() {
        let p = app("Progman", "explorer.exe", "SysListView32", false, None);
        let s = describe(&p, decide(&p));
        assert!(s.contains("BLOCKED") && s.contains("Progman"), "{s}");
        assert_eq!(ct::name(ct::EDIT), "Edit");
        assert_eq!(ct::name(ct::APPBAR), "AppBar");
    }
}
