package com.sivr.goya.ime;

import android.view.View;

/**
 * Cursor touchpad (like a laptop trackpad): RELATIVE movement. Every ~9dp of finger travel sideways moves the cursor
 * one character, every ~20dp up/down one line; a fast swipe gets mild acceleration (up to 2x). Nothing springs
 * back: lifting the finger just stops. The gesture keeps tracking after the finger leaves the pad (anywhere over the
 * keyboard or the screen) until it lifts, because Android keeps delivering the touch stream to the view that got
 * the down event. At a text edge the extra travel is dropped instead of piling up.
 */
final class CursorTouchpad {
    interface Target {
        /** axis 0: dir +1 = visually right; axis 1: dir +1 = down. Returns false when nothing moved (an edge). */
        boolean step(int axis, int dir);
        void onPadStart(View host);
        void onPadEnd(View host, int steps);
        void tick(View host);
    }

    static final float STEP_X_DP = 9f, STEP_Y_DP = 20f;

    private final Target t;
    private final float dp;
    private View host;
    private boolean active, vertical;
    private float lastX, lastY, accX, accY;
    private long lastT;
    private int steps;

    CursorTouchpad(float density, Target t) { this.dp = density; this.t = t; }

    boolean active() { return active; }

    void start(View host, float rawX, float rawY, long time, boolean verticalEnabled) {
        if (active) end();
        this.host = host;
        active = true;
        vertical = verticalEnabled;
        lastX = rawX; lastY = rawY; lastT = time;
        accX = accY = 0;
        steps = 0;
        t.onPadStart(host);
    }

    void move(float rawX, float rawY, long time) {
        if (!active) return;
        float dx = rawX - lastX, dy = rawY - lastY;
        long dt = Math.max(1, time - lastT);
        lastX = rawX; lastY = rawY; lastT = time;
        float v = (float) Math.hypot(dx, dy) / dp / dt;           // dp per ms
        float gain = 1f + Math.max(0f, Math.min(1f, (v - 0.3f) / 1.2f));   // 1x slow .. 2x fast
        accX += dx * gain;
        accY = vertical ? accY + dy * gain : 0;
        accX = run(0, accX, STEP_X_DP * dp);
        if (vertical) accY = run(1, accY, STEP_Y_DP * dp);
    }

    private float run(int axis, float acc, float step) {
        int guard = 0;
        while (Math.abs(acc) >= step && guard++ < 60) {
            int dir = acc > 0 ? 1 : -1;
            if (t.step(axis, dir)) { steps++; t.tick(host); acc -= dir * step; }
            else return 0;
        }
        return acc;
    }

    void end() {
        if (!active) return;
        active = false;
        t.onPadEnd(host, steps);
    }
}
