//! Text rules shared with the Android keyboard: punctuation rows, language choice, spacing, live-text diffs.
//! Pure logic (no Windows calls), so it is unit-tested on any host.

pub const ROW_FA: [&str; 7] = ["؟", "،", ".", "!", "«", "»", "؛"];
pub const ROW_EN: [&str; 7] = ["?", ",", ".", "!", "\"", "'", ";"];

pub fn is_arabic_letter(c: char) -> bool {
    matches!(c as u32, 0x0600..=0x06FF | 0x0750..=0x077F | 0x08A0..=0x08FF | 0xFB50..=0xFDFF | 0xFE70..=0xFEFF)
        && c.is_alphabetic()
}

/// Script of the latest letter in `s`: Some(true) Arabic script, Some(false) another script, None no letters.
pub fn latest_script(s: &str) -> Option<bool> {
    s.chars().rev().find(|c| c.is_alphabetic()).map(is_arabic_letter)
}

pub fn is_arabic_lang(code: &str) -> bool {
    matches!(code, "fa" | "ar" | "ur")
}

/// Which punctuation row to show (true: Persian / Arabic script, laid out RTL). Same order as Android: a fixed
/// language on the chip decides; on auto the script of the latest recognized text, then tinyasr's language event,
/// then the text typed before (our own history in the focused window), then the model (en-fa -> Persian).
pub fn row_is_arabic(chip: &str, recognized: Option<bool>, lang_event: Option<&str>, typed_before: Option<bool>, model_langs: &[&str]) -> bool {
    if chip != "auto" && !chip.is_empty() {
        return is_arabic_lang(chip);
    }
    if let Some(r) = recognized {
        return r;
    }
    if let Some(l) = lang_event {
        return is_arabic_lang(l);
    }
    if let Some(t) = typed_before {
        return t;
    }
    model_langs.iter().any(|l| is_arabic_lang(l))
}

fn is_closing(mark: &str) -> bool {
    matches!(mark, "؟" | "،" | "." | "!" | "»" | "؛" | "?" | "," | ";" | ":")
}

/// Removes sentence punctuation (when auto-punctuation is off).
pub fn strip_punct(s: &str) -> String {
    let t: String = s.chars().filter(|c| !matches!(c, '.' | ',' | '?' | '!' | ';' | ':' | '،' | '؟' | '؛')).collect();
    t.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// One keyboard action the Windows side performs with SendInput.
#[derive(Debug, PartialEq, Clone)]
pub enum Act {
    Back(usize),
    Text(String),
}

/// What Goya has typed into the focused window. Windows gives no access to the text around the caret in another
/// program, so spacing decisions use our own history in that window (reset when the focus moves elsewhere).
#[derive(Default)]
pub struct Typer {
    win: u64,
    /// our recent text in `win` (last ~256 chars)
    typed: Vec<char>,
    /// live mode: not-final text currently typed (after `typed`)
    shown: Vec<char>,
}

impl Typer {
    /// Call before typing with the id of the focused window; a different window starts a fresh history.
    pub fn focus(&mut self, win: u64) {
        if win != self.win {
            self.win = win;
            self.typed.clear();
            self.shown.clear();
        }
    }

    pub fn last(&self) -> Option<char> {
        self.typed.last().copied()
    }

    pub fn typed_script(&self) -> Option<bool> {
        let s: String = self.typed.iter().collect();
        latest_script(&s)
    }

    fn sep(&self, join: bool, text: &str) -> &'static str {
        if join || text.is_empty() {
            return "";
        }
        match self.last() {
            None => "",
            Some(c) if c.is_whitespace() || c == '«' || c == '(' || c == '"' && self.quote_open() => "",
            Some(_) => " ",
        }
    }

    fn quote_open(&self) -> bool {
        self.typed.iter().filter(|&&c| c == '"').count() % 2 == 1
    }

    fn remember(&mut self, s: &str) {
        self.typed.extend(s.chars());
        if self.typed.len() > 256 {
            let cut = self.typed.len() - 256;
            self.typed.drain(..cut);
        }
    }

    fn replace_shown(&mut self, desired: &[char]) -> Vec<Act> {
        let p = self.shown.iter().zip(desired).take_while(|(a, b)| a == b).count();
        let mut acts = Vec::new();
        if self.shown.len() > p {
            acts.push(Act::Back(self.shown.len() - p));
        }
        if desired.len() > p {
            acts.push(Act::Text(desired[p..].iter().collect()));
        }
        acts
    }

    /// Final words (`join`: the first word attaches without a space).
    pub fn commit(&mut self, text: &str, join: bool) -> Vec<Act> {
        let desired = format!("{}{}", self.sep(join, text), text);
        let chars: Vec<char> = desired.chars().collect();
        let acts = self.replace_shown(&chars);
        self.shown.clear();
        self.remember(&desired);
        acts
    }

    /// Live mode: the not-final text (replaces the previous one on screen).
    pub fn partial(&mut self, text: &str, join: bool) -> Vec<Act> {
        let desired: Vec<char> = format!("{}{}", self.sep(join, text), text).chars().collect();
        let acts = self.replace_shown(&desired);
        self.shown = desired;
        acts
    }

    /// Drops the live text from the screen (e.g. the session ended without committing it).
    pub fn clear_partial(&mut self) -> Vec<Act> {
        let acts = self.replace_shown(&[]);
        self.shown.clear();
        acts
    }

    /// A punctuation key: closing marks remove the space before them and add one after; « adds a space before and
    /// none after; " and ' are typed as they are.
    pub fn punct(&mut self, mark: &str) -> Vec<Act> {
        let mut acts = Vec::new();
        if is_closing(mark) {
            if self.last() == Some(' ') {
                acts.push(Act::Back(1));
                self.typed.pop();
            }
            let s = format!("{mark} ");
            self.remember(&s);
            acts.push(Act::Text(s));
        } else if mark == "«" {
            let s = match self.last() {
                Some(c) if !c.is_whitespace() => " «",
                _ => "«",
            };
            self.remember(s);
            acts.push(Act::Text(s.into()));
        } else {
            self.remember(mark);
            acts.push(Act::Text(mark.into()));
        }
        acts
    }

    pub fn space(&mut self) -> Vec<Act> {
        self.remember(" ");
        vec![Act::Text(" ".into())]
    }

    pub fn backspace(&mut self) {
        self.typed.pop();
    }

    pub fn enter(&mut self) {
        self.remember("\n");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spacing_and_punct() {
        let mut t = Typer::default();
        t.focus(1);
        assert_eq!(t.commit("سلام", false), vec![Act::Text("سلام".into())]);
        assert_eq!(t.commit("خوبی", false), vec![Act::Text(" خوبی".into())]);
        assert_eq!(t.punct("؟"), vec![Act::Text("؟ ".into())]);
        assert_eq!(t.commit("بله", false), vec![Act::Text("بله".into())]);
        t.space();
        assert_eq!(t.punct("،"), vec![Act::Back(1), Act::Text("، ".into())]);
        assert_eq!(t.punct("«"), vec![Act::Text("«".into())]);
        t.commit("کوه", false);
        assert_eq!(t.punct("»"), vec![Act::Text("» ".into())]);
        t.focus(2);
        assert_eq!(t.punct("«"), vec![Act::Text("«".into())]);
        t.commit("x", false);
        assert_eq!(t.punct("«"), vec![Act::Text(" «".into())]);
    }

    #[test]
    fn live_diff() {
        let mut t = Typer::default();
        t.focus(1);
        t.commit("Hello", false);
        assert_eq!(t.partial("wor", false), vec![Act::Text(" wor".into())]);
        assert_eq!(t.partial("world", false), vec![Act::Text("ld".into())]);
        assert_eq!(t.partial("word", false), vec![Act::Back(2), Act::Text("d".into())]);
        assert_eq!(t.commit("world.", false), vec![Act::Back(1), Act::Text("ld.".into())]);
        assert_eq!(t.partial("", false), vec![]);
        t.partial("abc", false);
        assert_eq!(t.clear_partial(), vec![Act::Back(4)]);
    }

    #[test]
    fn rows() {
        assert!(row_is_arabic("fa", Some(false), None, None, &["fa", "en"]));
        assert!(!row_is_arabic("en", Some(true), None, None, &["fa", "en"]));
        assert!(!row_is_arabic("auto", Some(false), Some("fa"), None, &["fa", "en"]));
        assert!(row_is_arabic("auto", None, Some("fa"), None, &["fa", "en"]));
        assert!(row_is_arabic("auto", None, None, None, &["fa", "en"]));
        assert!(!row_is_arabic("auto", None, None, None, &["fr", "de"]));
        assert_eq!(latest_script("hello سلام"), Some(true));
        assert_eq!(latest_script("سلام hello!"), Some(false));
        assert_eq!(strip_punct("سلام، خوبی؟ Yes."), "سلام خوبی Yes");
    }
}
