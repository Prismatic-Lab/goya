package com.sivr.goya;

import android.content.Context;
import android.content.res.Configuration;
import android.content.res.Resources;
import android.os.Build;

import java.util.Locale;

/**
 * Per-app UI language (Settings → App language: System / فارسی / English), applied by hand so it works the same in
 * the settings activity and inside the keyboard service on every Android version (AppCompat's per-app locales
 * don't reach an InputMethodService before Android 13). "System" follows the device: Persian when the device is
 * Persian, otherwise English (the default resources). English is LTR, Persian RTL.
 */
public final class Lang {
    /** Effective UI locale for the saved choice. */
    public static Locale locale(Context c) {
        String p = new Prefs(c).uiLang();
        if ("fa".equals(p)) return new Locale("fa", "IR");
        if ("en".equals(p)) return Locale.ENGLISH;
        Locale sys = systemLocale();
        String l = sys.getLanguage();
        if ("fa".equals(l) || "en".equals(l)) return sys;
        return Locale.ENGLISH;
    }

    @SuppressWarnings("deprecation")
    static Locale systemLocale() {
        Configuration sc = Resources.getSystem().getConfiguration();
        return Build.VERSION.SDK_INT >= 24 ? sc.getLocales().get(0) : sc.locale;
    }

    /** Short tag of the effective choice, to notice changes (the keyboard rebuilds its view when it changes). */
    public static String tag(Context c) { return locale(c).toString(); }

    /** A context whose resources and layout direction use the chosen UI language. */
    public static Context wrap(Context base) {
        Locale l = locale(base);
        // views with layoutDirection="locale" (and dialogs) resolve RTL/LTR from the default locale, not the config
        if (!l.equals(Locale.getDefault())) Locale.setDefault(l);
        Configuration cfg = new Configuration(base.getResources().getConfiguration());
        cfg.setLocale(l);
        cfg.setLayoutDirection(l);
        return base.createConfigurationContext(cfg);
    }

    @SuppressWarnings("deprecation")
    public static boolean isFa(Context c) {
        Configuration cfg = c.getResources().getConfiguration();
        Locale l = Build.VERSION.SDK_INT >= 24 ? cfg.getLocales().get(0) : cfg.locale;
        return "fa".equals(l.getLanguage());
    }

    private Lang() {}
}
