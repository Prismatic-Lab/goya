//! The downloadable models: the same list, sources and sha256 pins as the Android app (ModelCatalog.java).
//! Files come from the tinyasr repository pinned to the commit this program is built from (model version 7).
//! The sha256 of the .gz is the model's "version": an app update downloads a model again only if it pins another sha.

pub const COMMIT: &str = "5144cc9dc6251fc6f451d59f3431e1664ab07fc3";
pub const DEFAULT_MODEL: &str = "en-fa";

pub fn mirrors() -> [String; 2] {
    [
        format!("https://raw.githubusercontent.com/dkaraush/tinyasr/{COMMIT}/models/"),
        // follows the repo's main branch; the sha256 check guards it
        "https://dkaraush.github.io/tinyasr/models/".to_string(),
    ]
}

#[derive(Clone, Copy, Debug)]
pub struct Entry {
    pub id: &'static str,
    pub title: &'static str,
    pub langs: &'static str,
    pub gz_size: u64,
    pub sha256: &'static str,
}

impl Entry {
    /// The unpacked file name.
    pub fn file(&self) -> String {
        if self.id == "vad" { "silero_vad.onnx".into() } else { format!("{}.tzf", self.id) }
    }
    pub fn gz_name(&self) -> String {
        format!("{}.gz", self.file())
    }
    pub fn lang_list(&self) -> Vec<&'static str> {
        self.langs.split(',').filter(|s| !s.is_empty()).collect()
    }
}

/// Silero VAD: needed with every model, downloaded once.
pub const VAD: Entry = Entry {
    id: "vad", title: "Silero VAD", langs: "", gz_size: 1936861,
    sha256: "4f4fd094f7d05a852d037c5c190c91fd2c0b87047f4f788da63ad7322e7fbc13",
};

pub const MODELS: [Entry; 11] = [
    Entry { id: "en-fa", title: "فارسی + انگلیسی", langs: "fa,en", gz_size: 30111631, sha256: "026ec5da9f9eede7619f2c18e1fe2766a389dd6368f998572d2edc7cb9e36411" },
    Entry { id: "ar", title: "عربی", langs: "ar", gz_size: 31288207, sha256: "5fe1ead077de58c3ad899b9ca8f25bf64797872ca8f8a380d41a8ed927e8cbb4" },
    Entry { id: "tr-az", title: "ترکی + آذربایجانی", langs: "tr,az", gz_size: 31313514, sha256: "84120b4649fa4d0d44888ef149d03cac9e4cdfd895d3dd17739f07cc63c85f67" },
    Entry { id: "en-ru-uk", title: "انگلیسی + روسی + اوکراینی", langs: "en,ru,uk", gz_size: 33400935, sha256: "5215d4e6c90b9c119f1267862d83833ba5b6ea9c28c5df4ebefe4265e26f2f53" },
    Entry { id: "en-es-it-pt", title: "انگلیسی + اسپانیایی + ایتالیایی + پرتغالی", langs: "en,es,it,pt", gz_size: 32201841, sha256: "7f2dcfcf16abd076769291aff538afa48ae08697c1ec69b90c7b9896f28b2e20" },
    Entry { id: "fr-de", title: "فرانسوی + آلمانی", langs: "fr,de", gz_size: 32274593, sha256: "bad824503ae2250abab9004e36e863746e540209e01200a2294314e185a6b226" },
    Entry { id: "hi-mr-ur", title: "هندی + مراتی + اردو", langs: "hi,mr,ur", gz_size: 31845599, sha256: "5f537351717b1770462a9d5b5c073e02a8f861b7610afcf517f7b7127cff3840" },
    Entry { id: "id-ms", title: "اندونزیایی + مالایی", langs: "id,ms", gz_size: 31307751, sha256: "6182c427226c7ac59e92690fb86cde8414eba8ecb41af1d048bfb19d0e552756" },
    Entry { id: "uz", title: "ازبکی", langs: "uz", gz_size: 34192850, sha256: "525696fb30a35ca5adb5615faec55553f451b9c2aa5401b33fa15bec2ae833b6" },
    Entry { id: "en-km", title: "انگلیسی + خمری", langs: "en,km", gz_size: 30127841, sha256: "3c967ecf85208ef859f8610084df306b844f01a82f072aeda1413f960774d590" },
    Entry { id: "zh", title: "چینی", langs: "zh", gz_size: 37248441, sha256: "5c381dab6ed388ac485c957835e3fe0d67edaebf00c98163b0666dabab478eea" },
];

pub fn find(id: &str) -> Option<Entry> {
    if id == "vad" { return Some(VAD); }
    MODELS.iter().copied().find(|e| e.id == id)
}

/// Persian name of a language code (for the chip and menus).
pub fn lang_name(code: &str) -> String {
    match code {
        "" | "auto" => "خودکار",
        "fa" => "فارسی", "en" => "English", "ar" => "عربی", "tr" => "ترکی", "az" => "آذری", "ru" => "روسی",
        "uk" => "اوکراینی", "es" => "اسپانیایی", "it" => "ایتالیایی", "pt" => "پرتغالی", "fr" => "فرانسوی",
        "de" => "آلمانی", "hi" => "هندی", "mr" => "مراتی", "ur" => "اردو", "id" => "اندونزیایی", "ms" => "مالایی",
        "uz" => "ازبکی", "km" => "خمری", "zh" => "چینی",
        other => return other.to_string(),
    }
    .to_string()
}

/// Short label on the language chip.
pub fn lang_chip(code: &str) -> String {
    match code {
        "" | "auto" => "خودکار".into(),
        "fa" => "فا".into(),
        "ar" => "عر".into(),
        "ur" => "ار".into(),
        c => c.to_uppercase(),
    }
}
