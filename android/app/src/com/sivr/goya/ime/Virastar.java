package com.sivr.goya.ime;

import java.util.regex.Matcher;
import java.util.regex.Pattern;

/**
 * Persian text cleanup for recognized text (since 0.4.0, on by default), in the spirit of Virastar
 * (aziz/virastar, brothersincode/virastar): pure rules, no model, pure Java (unit-tested on the host).
 * Only text that contains Persian/Arabic letters is touched, and every rule is idempotent, so running it again on
 * its own output (partials are re-cleaned on every update) changes nothing.
 *   - Arabic ك ي ى -> Persian ک ی ی
 *   - می / نمی + space + verb -> ZWNJ (می‌روم، نمی‌دانم)
 *   - word + space + ها/های/هایی/هایم... , تر/ترین -> ZWNJ (کتاب‌ها، بزرگ‌تر)
 *   - Latin , ; ? -> ، ؛ ؟ and no space before closing marks, one space after them
 *   - Latin/Arabic-Indic digits -> Persian digits (not inside a Latin word such as mp3)
 *   - repeated spaces -> one, ZWNJ next to a space or doubled -> removed
 */
public final class Virastar {
    private static final String FA = "\u0600-\u06FF\uFB50-\uFDFF\uFE70-\uFEFF";
    private static final String ZWNJ = "\u200C";

    private static final Pattern HAS_FA = Pattern.compile("[" + FA + "]");
    private static final Pattern MI = Pattern.compile("(^|[\\s\u00AB(])(ن?می)[ \u00A0]+(?=[" + FA + "])");
    private static final Pattern SUFFIX = Pattern.compile(
            "([" + FA + "])[ \u00A0]+(ها|های|هایی|هایم|هایت|هایش|هایمان|هایتان|هایشان|تر|ترین|تری|ترند)"
            + "(?=$|[\\s.,!?;:\u060C\u061B\u061F\u00BB)\u2026])");
    private static final Pattern SPACE_BEFORE_PUNCT = Pattern.compile("[ \u00A0]+([.,!?;:\u060C\u061B\u061F\u00BB)\u2026])");
    private static final Pattern PUNCT_NO_SPACE_AFTER = Pattern.compile("([\u060C\u061B\u061F!])(?=[" + FA + "A-Za-z\u00AB])");
    private static final Pattern MULTI_SPACE = Pattern.compile("[ \u00A0]{2,}");
    private static final Pattern ZWNJ_SPACE = Pattern.compile("[ \u00A0]*\u200C+[ \u00A0]+|[ \u00A0]+\u200C+[ \u00A0]*");
    private static final Pattern ZWNJ_MULTI = Pattern.compile("\u200C{2,}");

    /** True when the text has Persian/Arabic letters (only then is it cleaned). */
    public static boolean persian(CharSequence s) { return s != null && HAS_FA.matcher(s).find(); }

    public static String clean(String s) {
        if (s == null || s.isEmpty() || !persian(s)) return s;
        StringBuilder b = new StringBuilder(s.length());
        for (int i = 0; i < s.length(); i++) {
            char c = s.charAt(i);
            switch (c) {
                case '\u0643': c = '\u06A9'; break;           // ك -> ک
                case '\u064A': case '\u0649': c = '\u06CC'; break;   // ي ى -> ی
                case ',': c = '\u060C'; break;
                case ';': c = '\u061B'; break;
                case '?': c = '\u061F'; break;
                default: break;
            }
            b.append(c);
        }
        String t = digits(b.toString());
        t = ZWNJ_SPACE.matcher(t).replaceAll(" ");
        t = ZWNJ_MULTI.matcher(t).replaceAll(ZWNJ);
        t = MULTI_SPACE.matcher(t).replaceAll(" ");
        t = MI.matcher(t).replaceAll("$1$2" + ZWNJ);
        // twice: «کتاب ها تر» style chains are rare, but one pass cannot see an overlapping second suffix
        for (int k = 0; k < 2; k++) t = SUFFIX.matcher(t).replaceAll("$1" + ZWNJ + "$2");
        t = SPACE_BEFORE_PUNCT.matcher(t).replaceAll("$1");
        t = PUNCT_NO_SPACE_AFTER.matcher(t).replaceAll("$1 ");
        return t;
    }

    /** ASCII and Arabic-Indic digits -> Persian, except digits touching a Latin letter (mp3, A4, 3D). */
    static String digits(String s) {
        StringBuilder b = new StringBuilder(s.length());
        int n = s.length();
        for (int i = 0; i < n; i++) {
            char c = s.charAt(i);
            boolean ascii = c >= '0' && c <= '9', arabic = c >= '\u0660' && c <= '\u0669';
            if (!ascii && !arabic) { b.append(c); continue; }
            if (ascii) {
                int a = i, z = i;
                while (a > 0 && Character.isDigit(s.charAt(a - 1))) a--;
                while (z + 1 < n && Character.isDigit(s.charAt(z + 1))) z++;
                boolean latin = (a > 0 && latinLetter(s.charAt(a - 1))) || (z + 1 < n && latinLetter(s.charAt(z + 1)));
                if (latin) { b.append(c); continue; }
                b.append((char) ('\u06F0' + (c - '0')));
            } else {
                b.append((char) ('\u06F0' + (c - '\u0660')));
            }
        }
        return b.toString();
    }

    private static boolean latinLetter(char c) { return (c >= 'A' && c <= 'Z') || (c >= 'a' && c <= 'z'); }

    /**
     * Joint at a commit boundary: the field already ends with {@code before} and {@code next} is about to be typed
     * (with its leading space). Returns how many chars to delete before the cursor and the text to type instead of
     * {@code next}, or null when nothing changes. Handles «می» + verb and word + «ها/تر» split across two commits.
     */
    public static String[] joint(CharSequence before, String next) {
        if (before == null || next == null || next.isEmpty()) return null;
        String b = before.toString();
        String nx = next.replaceFirst("^[ \u00A0]+", "");
        int lead = next.length() - nx.length();
        if (nx.isEmpty()) return null;
        // "... می" + " روم"  (also when the field ends with "می ")
        Matcher m = Pattern.compile("(^|[\\s\u00AB(])(ن?می)([ \u00A0]?)$").matcher(b);
        if (m.find() && Character.toString(nx.charAt(0)).matches("[" + FA + "]")
                && (lead > 0 || m.group(3).length() > 0)) {
            return new String[] { Integer.toString(m.group(3).length()), ZWNJ + nx };
        }
        // "کتاب" + " ها ..."
        Matcher s = Pattern.compile("^(ها|های|هایی|هایم|هایت|هایش|هایمان|هایتان|هایشان|تر|ترین|تری|ترند)"
                + "(?=$|[\\s.,!?;:\u060C\u061B\u061F\u00BB)\u2026])").matcher(nx);
        boolean endsSpace = b.endsWith(" ") || b.endsWith("\u00A0");
        String core = endsSpace ? b.substring(0, b.length() - 1) : b;
        if (s.find() && core.length() > 0 && Character.toString(core.charAt(core.length() - 1)).matches("[" + FA + "]")
                && (lead > 0 || endsSpace)) {
            return new String[] { endsSpace ? "1" : "0", ZWNJ + nx };
        }
        return null;
    }

    private Virastar() {}
}
