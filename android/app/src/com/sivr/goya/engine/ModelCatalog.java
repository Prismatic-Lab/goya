package com.sivr.goya.engine;

/**
 * The downloadable models. Files come from the tinyasr repository pinned to one commit, so the model always matches
 * the library compiled into this APK (tinyasr API/model version 7). The sha256 of the .gz is the model's "version":
 * when a future app update pins a newer commit, the sha changes and only then is the model downloaded again.
 */
public final class ModelCatalog {
    public static final String COMMIT = "5144cc9dc6251fc6f451d59f3431e1664ab07fc3";
    public static final String[] MIRRORS = {
        "https://raw.githubusercontent.com/dkaraush/tinyasr/" + COMMIT + "/models/",
        "https://dkaraush.github.io/tinyasr/models/",   // follows the repo's main branch; sha256 check guards it
    };
    public static final String DEFAULT_MODEL = "en-fa";

    public static final class Entry {
        public final String id, title, langs, file, sha256;
        public final long gzSize;
        Entry(String id, String title, String langs, long gzSize, String sha256) {
            this.id = id; this.title = title; this.langs = langs; this.gzSize = gzSize; this.sha256 = sha256;
            this.file = id.equals("vad") ? "silero_vad.onnx" : id + ".tzf";
        }
        public String gzName() { return file + ".gz"; }
    }

    /** Silero VAD: needed with every model, downloaded once. */
    public static final Entry VAD = new Entry("vad", "Silero VAD", "", 1936861L,
        "4f4fd094f7d05a852d037c5c190c91fd2c0b87047f4f788da63ad7322e7fbc13");

    public static final Entry[] MODELS = {
        new Entry("en-fa", "فارسی + انگلیسی", "fa,en", 30111631L, "026ec5da9f9eede7619f2c18e1fe2766a389dd6368f998572d2edc7cb9e36411"),
        new Entry("ar", "عربی", "ar", 31288207L, "5fe1ead077de58c3ad899b9ca8f25bf64797872ca8f8a380d41a8ed927e8cbb4"),
        new Entry("tr-az", "ترکی + آذربایجانی", "tr,az", 31313514L, "84120b4649fa4d0d44888ef149d03cac9e4cdfd895d3dd17739f07cc63c85f67"),
        new Entry("en-ru-uk", "انگلیسی + روسی + اوکراینی", "en,ru,uk", 33400935L, "5215d4e6c90b9c119f1267862d83833ba5b6ea9c28c5df4ebefe4265e26f2f53"),
        new Entry("en-es-it-pt", "انگلیسی + اسپانیایی + ایتالیایی + پرتغالی", "en,es,it,pt", 32201841L, "7f2dcfcf16abd076769291aff538afa48ae08697c1ec69b90c7b9896f28b2e20"),
        new Entry("fr-de", "فرانسوی + آلمانی", "fr,de", 32274593L, "bad824503ae2250abab9004e36e863746e540209e01200a2294314e185a6b226"),
        new Entry("hi-mr-ur", "هندی + مراتی + اردو", "hi,mr,ur", 31845599L, "5f537351717b1770462a9d5b5c073e02a8f861b7610afcf517f7b7127cff3840"),
        new Entry("id-ms", "اندونزیایی + مالایی", "id,ms", 31307751L, "6182c427226c7ac59e92690fb86cde8414eba8ecb41af1d048bfb19d0e552756"),
        new Entry("uz", "ازبکی", "uz", 34192850L, "525696fb30a35ca5adb5615faec55553f451b9c2aa5401b33fa15bec2ae833b6"),
        new Entry("en-km", "انگلیسی + خمری", "en,km", 30127841L, "3c967ecf85208ef859f8610084df306b844f01a82f072aeda1413f960774d590"),
        new Entry("zh", "چینی", "zh", 37248441L, "5c381dab6ed388ac485c957835e3fe0d67edaebf00c98163b0666dabab478eea"),
    };

    public static Entry find(String id) {
        if ("vad".equals(id)) return VAD;
        for (Entry e : MODELS) if (e.id.equals(id)) return e;
        return null;
    }

    private ModelCatalog() {}
}
