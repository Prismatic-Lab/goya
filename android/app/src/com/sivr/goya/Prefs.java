package com.sivr.goya;

import android.content.Context;
import android.content.SharedPreferences;

import com.sivr.goya.engine.ModelCatalog;

public final class Prefs {
    private final SharedPreferences p;
    public Prefs(Context c) { p = c.getSharedPreferences("goya", Context.MODE_PRIVATE); }

    public String model() { return p.getString("model", ModelCatalog.DEFAULT_MODEL); }
    public void setModel(String id) { p.edit().putString("model", id).apply(); }
    /** "" = every language of the model (auto), or one code such as "fa". */
    public String lang() { return p.getString("lang", ""); }
    public void setLang(String l) { p.edit().putString("lang", l).apply(); }
    public boolean punctuation() { return p.getBoolean("punct", true); }
    public void setPunctuation(boolean b) { p.edit().putBoolean("punct", b).apply(); }
    /** Persian editor (Virastar rules: ZWNJ, ی/ک, Persian digits, punctuation spacing), on by default since 0.4.0. */
    public boolean editor() { return p.getBoolean("editor", true); }
    public void setEditor(boolean b) { p.edit().putBoolean("editor", b).apply(); }
    public boolean haptic() { return p.getBoolean("haptic", true); }
    public void setHaptic(boolean b) { p.edit().putBoolean("haptic", b).apply(); }
    public boolean lowCpu() { return p.getBoolean("lowcpu", false); }
    public void setLowCpu(boolean b) { p.edit().putBoolean("lowcpu", b).apply(); }

    /** Keyboard layout last used: "expanded" or "collapsed" (remembered across sessions). */
    public String kbMode() { return p.getString("kb_mode", "expanded"); }
    public void setKbMode(String m) { p.edit().putString("kb_mode", m).apply(); }
    /** Mode the keyboard opens in: "last" (remember the last one), "expanded" or "collapsed". */
    public String kbDefault() { return p.getString("kb_default", "last"); }
    public void setKbDefault(String m) { p.edit().putString("kb_default", m).apply(); }
    /** The mode to open with now. */
    public boolean startCollapsed() {
        String d = kbDefault();
        return "last".equals(d) ? "collapsed".equals(kbMode()) : "collapsed".equals(d);
    }

    /** App/keyboard UI language: "" = follow the device, "fa" or "en". */
    public String uiLang() { return p.getString("ui_lang", ""); }
    public void setUiLang(String l) { p.edit().putString("ui_lang", l).commit(); }

    /** Name of a recognition language in the UI language (the chip shows "English" in both UIs, as before). */
    public static String langName(Context c, String code) {
        if ("en".equals(code)) return "English";
        int id = langRes(code);
        return id == 0 ? code : c.getString(id);
    }

    /** Model title in the UI language, from its languages ("fa,en" -> "Persian + English"). */
    public static String modelTitle(Context c, ModelCatalog.Entry e) {
        if (e.langs.isEmpty()) return e.title;
        StringBuilder b = new StringBuilder();
        for (String l : e.langs.split(",")) {
            if (b.length() > 0) b.append(c.getString(R.string.lang_join));
            int id = langRes(l);
            b.append(id == 0 ? l : c.getString(id));
        }
        return b.toString();
    }

    static int langRes(String code) {
        switch (code) {
            case "": return R.string.lang_auto;
            case "fa": return R.string.lang_fa;
            case "en": return R.string.lang_en;
            case "ar": return R.string.lang_ar;
            case "tr": return R.string.lang_tr;
            case "az": return R.string.lang_az;
            case "ru": return R.string.lang_ru;
            case "uk": return R.string.lang_uk;
            case "es": return R.string.lang_es;
            case "it": return R.string.lang_it;
            case "pt": return R.string.lang_pt;
            case "fr": return R.string.lang_fr;
            case "de": return R.string.lang_de;
            case "hi": return R.string.lang_hi;
            case "mr": return R.string.lang_mr;
            case "ur": return R.string.lang_ur;
            case "id": return R.string.lang_id;
            case "ms": return R.string.lang_ms;
            case "uz": return R.string.lang_uz;
            case "km": return R.string.lang_km;
            case "zh": return R.string.lang_zh;
            default: return 0;
        }
    }
}
