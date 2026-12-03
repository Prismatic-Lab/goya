package com.sivr.goya.ime;

import android.content.Context;
import android.graphics.Canvas;
import android.graphics.Paint;
import android.graphics.RectF;
import android.os.SystemClock;
import android.util.AttributeSet;
import android.view.View;

/** A tiny live "voice level" meter: five rounded bars that follow the mic level and keep breathing while active. */
public class LevelBars extends View {
    private final Paint paint = new Paint(Paint.ANTI_ALIAS_FLAG);
    private final RectF r = new RectF();
    private static final float[] SHAPE = {0.55f, 0.85f, 1f, 0.8f, 0.6f};
    private float level, shown;
    private boolean active;

    public LevelBars(Context c) { this(c, null); }
    public LevelBars(Context c, AttributeSet a) { super(c, a); paint.setColor(0xFF000000); }

    public void setColor(int color) { paint.setColor(color); invalidate(); }
    public void setLevel(float l) { level = Math.max(0f, Math.min(1f, l)); }
    public void setActive(boolean a) {
        if (active == a) return;
        active = a;
        if (!a) { level = 0; shown = 0; }
        invalidate();
    }

    @Override protected void onDraw(Canvas c) {
        int w = getWidth(), h = getHeight();
        if (w == 0 || h == 0) return;
        shown += (level - shown) * 0.35f;
        float t = (SystemClock.uptimeMillis() % 100000) / 1000f;
        int n = SHAPE.length;
        float gap = w * 0.12f, bw = (w - gap * (n - 1)) / n;
        for (int i = 0; i < n; i++) {
            float breath = active ? 0.12f * (float) (0.5 + 0.5 * Math.sin(t * 6.0 + i * 1.3)) : 0f;
            float k = Math.min(1f, 0.22f + breath + shown * 1.6f * SHAPE[i]);
            float bh = Math.max(bw, h * k);
            float x = i * (bw + gap), y = (h - bh) / 2f;
            r.set(x, y, x + bw, y + bh);
            c.drawRoundRect(r, bw / 2f, bw / 2f, paint);
        }
        if (active && getVisibility() == VISIBLE) postInvalidateOnAnimation();
    }
}
