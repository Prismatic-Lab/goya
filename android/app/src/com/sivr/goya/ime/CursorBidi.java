package com.sivr.goya.ime;

import java.text.BreakIterator;

/**
 * Which LOGICAL way the cursor must go so it moves VISUALLY left or right, from the text around it (pure Java, so it
 * is unit-tested on the host). Rule: the strong character the cursor would step over decides.
 *   visual right: the nearest strong char before the cursor is RTL (Persian)  -> backward (it sits to the right)
 *                 else the nearest strong char after the cursor is LTR        -> forward
 *   visual left : the nearest strong char after the cursor is RTL             -> forward (it sits to the left)
 *                 else the nearest strong char before the cursor is LTR       -> backward
 *   otherwise (only neutrals/digits around, or an RTL|LTR boundary): the paragraph direction decides.
 * Neutrals (spaces, punctuation, digits) are skipped, so a Persian sentence moves right-to-left across spaces too.
 */
public final class CursorBidi {
    public static final int NONE = 0, LTR = 1, RTL = 2;
    public static final int BACKWARD = -1, FORWARD = 1;

    public static int strong(int cp) {
        byte d = Character.getDirectionality(cp);
        switch (d) {
            case Character.DIRECTIONALITY_LEFT_TO_RIGHT:
            case Character.DIRECTIONALITY_LEFT_TO_RIGHT_EMBEDDING:
            case Character.DIRECTIONALITY_LEFT_TO_RIGHT_OVERRIDE:
                return LTR;
            case Character.DIRECTIONALITY_RIGHT_TO_LEFT:
            case Character.DIRECTIONALITY_RIGHT_TO_LEFT_ARABIC:
            case Character.DIRECTIONALITY_RIGHT_TO_LEFT_EMBEDDING:
            case Character.DIRECTIONALITY_RIGHT_TO_LEFT_OVERRIDE:
                return RTL;
            default:
                return NONE;
        }
    }

    /** Direction of the nearest strong char before the cursor (scans back, stops at a line break). */
    public static int before(CharSequence b) {
        if (b == null) return NONE;
        for (int i = b.length(); i > 0; ) {
            int cp = Character.codePointBefore(b, i);
            if (cp == '\n') return NONE;
            int s = strong(cp);
            if (s != NONE) return s;
            i -= Character.charCount(cp);
        }
        return NONE;
    }

    /** Direction of the nearest strong char after the cursor (stops at a line break). */
    public static int after(CharSequence a) {
        if (a == null) return NONE;
        for (int i = 0; i < a.length(); ) {
            int cp = Character.codePointAt(a, i);
            if (cp == '\n') return NONE;
            int s = strong(cp);
            if (s != NONE) return s;
            i += Character.charCount(cp);
        }
        return NONE;
    }

    /** Paragraph direction (first strong char of the cursor's line, as Android's default text direction does);
     *  fallbackRtl when the visible window has none. */
    public static boolean paragraphRtl(CharSequence b, CharSequence a, boolean fallbackRtl) {
        int start = 0;
        if (b != null) {
            int nl = b.toString().lastIndexOf('\n');
            start = nl + 1;
            for (int i = start; i < b.length(); ) {
                int cp = Character.codePointAt(b, i);
                int s = strong(cp);
                if (s != NONE) return s == RTL;
                i += Character.charCount(cp);
            }
        }
        int s = after(a);
        return s == NONE ? fallbackRtl : s == RTL;
    }

    public static int logicalDir(CharSequence b, CharSequence a, boolean visualRight, boolean fallbackRtl) {
        int db = before(b), da = after(a);
        if (visualRight) {
            if (db == RTL) return BACKWARD;
            if (da == LTR) return FORWARD;
        } else {
            if (da == RTL) return FORWARD;
            if (db == LTR) return BACKWARD;
        }
        boolean rtl = paragraphRtl(b, a, fallbackRtl);
        return visualRight == rtl ? BACKWARD : FORWARD;
    }

    /** Marks and joiners that belong to the character before them (ICU usually agrees; older break rules don't). */
    static boolean extender(int cp) {
        int t = Character.getType(cp);
        return t == Character.NON_SPACING_MARK || t == Character.ENCLOSING_MARK || t == Character.COMBINING_SPACING_MARK
                || cp == 0x200C || cp == 0x200D || (cp >= 0xFE00 && cp <= 0xFE0F) || (cp >= 0x1F3FB && cp <= 0x1F3FF)
                || (cp >= 0xE0020 && cp <= 0xE007F);
    }

    /** Length (in chars) of the user-perceived character just before the cursor (letter + its marks, emoji, ZWNJ). */
    public static int clusterBefore(CharSequence b) {
        if (b == null || b.length() == 0) return 0;
        String s = b.toString();
        BreakIterator it = BreakIterator.getCharacterInstance();
        it.setText(s);
        int p = it.preceding(s.length());
        if (p == BreakIterator.DONE || p >= s.length()) p = s.length() - Character.charCount(Character.codePointBefore(s, s.length()));
        if (p > 0 && Character.isLowSurrogate(s.charAt(p)) && Character.isHighSurrogate(s.charAt(p - 1))) p--;
        // the cluster must start on a base character: walk back over extenders (and a char joined by ZWJ)
        while (p > 0) {
            int cp = Character.codePointAt(s, p);
            int prev = Character.codePointBefore(s, p);
            if (extender(cp) || prev == 0x200D) p -= Character.charCount(prev);
            else break;
        }
        return Math.max(1, s.length() - p);
    }

    /** Length (in chars) of the user-perceived character just after the cursor. */
    public static int clusterAfter(CharSequence a) {
        if (a == null || a.length() == 0) return 0;
        String s = a.toString();
        BreakIterator it = BreakIterator.getCharacterInstance();
        it.setText(s);
        int p = it.following(0);
        if (p == BreakIterator.DONE || p <= 0) p = Character.charCount(Character.codePointAt(s, 0));
        if (p < s.length() && Character.isLowSurrogate(s.charAt(p)) && Character.isHighSurrogate(s.charAt(p - 1))) p++;
        while (p < s.length()) {
            int cp = Character.codePointAt(s, p);
            int prev = Character.codePointBefore(s, p);
            if (extender(cp) || prev == 0x200D) p += Character.charCount(cp);
            else break;
        }
        return Math.max(1, p);
    }

    private CursorBidi() {}
}
