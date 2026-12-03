//! Settings in %LOCALAPPDATA%\Goya\settings.ini (key=value, UTF-8).
use std::path::PathBuf;

#[derive(Clone, Debug)]
pub struct Settings {
    pub model: String,
    /// "auto" or a language code of the model
    pub lang: String,
    /// "collapsed" | "expanded"
    pub mode: String,
    pub bar_x: i32,
    pub bar_y: i32,
    pub bar_visible: bool,
    /// MOD_* flags of RegisterHotKey (without MOD_NOREPEAT) and the virtual key
    pub hotkey_mods: u32,
    pub hotkey_vk: u32,
    /// type the not-yet-final text too and correct it with backspaces (experimental)
    pub live_typing: bool,
    pub low_cpu: bool,
    pub punctuation: bool,
}

pub const UNSET: i32 = i32::MIN;

impl Default for Settings {
    fn default() -> Self {
        Settings {
            model: crate::catalog::DEFAULT_MODEL.into(),
            lang: "auto".into(),
            mode: "collapsed".into(),
            bar_x: UNSET,
            bar_y: UNSET,
            bar_visible: true,
            hotkey_mods: 0x0002 | 0x0001, // MOD_CONTROL | MOD_ALT
            hotkey_vk: 0x20,              // VK_SPACE
            live_typing: false,
            low_cpu: false,
            punctuation: true,
        }
    }
}

impl Settings {
    pub fn load(path: &PathBuf) -> Settings {
        let mut s = Settings::default();
        let Ok(t) = std::fs::read_to_string(path) else { return s };
        for line in t.lines() {
            let Some((k, v)) = line.split_once('=') else { continue };
            let (k, v) = (k.trim(), v.trim());
            let b = v == "1" || v == "true";
            match k {
                "model" if crate::catalog::find(v).is_some() && v != "vad" => s.model = v.into(),
                "lang" => s.lang = v.into(),
                "mode" if v == "collapsed" || v == "expanded" => s.mode = v.into(),
                "bar_x" => s.bar_x = v.parse().unwrap_or(UNSET),
                "bar_y" => s.bar_y = v.parse().unwrap_or(UNSET),
                "bar_visible" => s.bar_visible = b,
                "hotkey_mods" => s.hotkey_mods = v.parse().unwrap_or(s.hotkey_mods),
                "hotkey_vk" => s.hotkey_vk = v.parse().unwrap_or(s.hotkey_vk),
                "live_typing" => s.live_typing = b,
                "low_cpu" => s.low_cpu = b,
                "punctuation" => s.punctuation = b,
                _ => {}
            }
        }
        s
    }

    pub fn save(&self, path: &PathBuf) {
        let t = format!(
            "model={}\nlang={}\nmode={}\nbar_x={}\nbar_y={}\nbar_visible={}\nhotkey_mods={}\nhotkey_vk={}\nlive_typing={}\nlow_cpu={}\npunctuation={}\n",
            self.model, self.lang, self.mode, self.bar_x, self.bar_y, self.bar_visible as u8, self.hotkey_mods,
            self.hotkey_vk, self.live_typing as u8, self.low_cpu as u8, self.punctuation as u8
        );
        if let Some(d) = path.parent() {
            let _ = std::fs::create_dir_all(d);
        }
        let tmp = path.with_extension("tmp");
        if std::fs::write(&tmp, t).is_ok() {
            let _ = std::fs::remove_file(path);
            let _ = std::fs::rename(&tmp, path);
        }
    }
}
