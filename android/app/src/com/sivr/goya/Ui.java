package com.sivr.goya;

import android.content.Context;
import android.content.res.ColorStateList;
import android.graphics.Typeface;
import android.graphics.drawable.GradientDrawable;
import android.os.Build;
import android.util.TypedValue;
import android.view.View;
import android.view.ViewGroup;
import android.widget.TextView;

import com.google.android.material.color.MaterialColors;

/** Font (Vazirmatn), theme-color lookup and number formatting shared by the app screen and the keyboard. */
public final class Ui {
    private static Typeface regular, bold;

    public static Typeface font(Context c, boolean isBold) {
        if (regular == null) {
            try {
                regular = Typeface.createFromAsset(c.getAssets(), "fonts/Vazirmatn-Regular.ttf");
                bold = Typeface.createFromAsset(c.getAssets(), "fonts/Vazirmatn-Bold.ttf");
            } catch (Throwable t) {
                regular = Typeface.DEFAULT;
                bold = Typeface.DEFAULT_BOLD;
            }
        }
        return isBold ? bold : regular;
    }

    public static int dp(Context c, float v) {
        return Math.round(TypedValue.applyDimension(TypedValue.COMPLEX_UNIT_DIP, v, c.getResources().getDisplayMetrics()));
    }

    /** A Material color role (R.attr.colorPrimary, ...) from the view's (possibly dynamic) theme. */
    public static int color(View v, int attr) { return MaterialColors.getColor(v, attr); }
    public static int color(Context c, int attr) { return MaterialColors.getColor(c, attr, 0xFF808080); }

    public static ColorStateList csl(int color) { return ColorStateList.valueOf(color); }

    public static GradientDrawable circle(int color) {
        GradientDrawable g = new GradientDrawable();
        g.setShape(GradientDrawable.OVAL);
        g.setColor(color);
        return g;
    }

    public static GradientDrawable round(int color, float radiusPx) {
        GradientDrawable g = new GradientDrawable();
        g.setColor(color);
        g.setCornerRadius(radiusPx);
        return g;
    }

    /** Applies Vazirmatn to every TextView in a tree: medium/bold Material text styles get the bold cut. */
    public static void applyFont(View v) {
        if (v instanceof TextView) {
            TextView t = (TextView) v;
            Typeface cur = t.getTypeface();
            font(v.getContext(), false);
            if (cur != regular && cur != bold) {
                boolean b = cur != null && (cur.isBold() || (Build.VERSION.SDK_INT >= 28 && cur.getWeight() >= 500));
                t.setTypeface(font(v.getContext(), b));
            }
        }
        if (v instanceof ViewGroup) {
            ViewGroup g = (ViewGroup) v;
            for (int i = 0; i < g.getChildCount(); i++) applyFont(g.getChildAt(i));
        }
    }

    public static String faDigits(String s) {
        StringBuilder b = new StringBuilder(s.length());
        for (char ch : s.toCharArray()) b.append(ch >= '0' && ch <= '9' ? (char) ('۰' + (ch - '0')) : ch);
        return b.toString();
    }

    /** Digits as the UI language writes them: Persian digits in the Persian UI, ASCII in English. */
    public static String num(Context c, String s) { return Lang.isFa(c) ? faDigits(s) : s; }
    public static String num(Context c, long n) { return num(c, String.valueOf(n)); }

    public static String mb(Context c, long bytes) {
        return c.getString(R.string.mb, num(c, String.format(java.util.Locale.US, "%.1f", bytes / 1048576.0)));
    }

    private Ui() {}
}
