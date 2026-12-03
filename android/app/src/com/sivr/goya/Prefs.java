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

    public static String langName(String code) {
        switch (code) {
            case "": return "خودکار";
            case "fa": return "فارسی";
            case "en": return "English";
            case "ar": return "عربی";
            case "tr": return "ترکی";
            case "az": return "آذری";
            case "ru": return "روسی";
            case "uk": return "اوکراینی";
            case "es": return "اسپانیایی";
            case "it": return "ایتالیایی";
            case "pt": return "پرتغالی";
            case "fr": return "فرانسوی";
            case "de": return "آلمانی";
            case "hi": return "هندی";
            case "mr": return "مراتی";
            case "ur": return "اردو";
            case "id": return "اندونزیایی";
            case "ms": return "مالایی";
            case "uz": return "ازبکی";
            case "km": return "خمری";
            case "zh": return "چینی";
            default: return code;
        }
    }
}
