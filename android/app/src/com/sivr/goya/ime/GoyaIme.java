package com.sivr.goya.ime;

import android.Manifest;
import android.animation.ValueAnimator;
import android.content.Context;
import android.content.Intent;
import android.content.pm.PackageManager;
import android.graphics.drawable.RippleDrawable;
import android.inputmethodservice.InputMethodService;
import android.os.Build;
import android.os.Handler;
import android.os.IBinder;
import android.os.Looper;
import android.view.ContextThemeWrapper;
import android.view.HapticFeedbackConstants;
import android.view.KeyEvent;
import android.view.LayoutInflater;
import android.view.MotionEvent;
import android.view.View;
import android.view.Window;
import android.view.WindowManager;
import android.view.inputmethod.EditorInfo;
import android.view.inputmethod.ExtractedText;
import android.view.inputmethod.ExtractedTextRequest;
import android.view.inputmethod.InputConnection;
import android.view.inputmethod.InputMethodManager;
import android.util.Log;
import android.view.ViewConfiguration;
import android.view.ViewGroup;
import android.widget.FrameLayout;
import android.widget.ImageView;
import android.widget.LinearLayout;
import android.widget.TextView;

import androidx.core.content.ContextCompat;

import com.google.android.material.button.MaterialButton;
import com.google.android.material.card.MaterialCardView;
import com.google.android.material.chip.Chip;
import com.google.android.material.color.DynamicColors;
import com.google.android.material.color.MaterialColors;
import com.google.android.material.floatingactionbutton.FloatingActionButton;
import com.google.android.material.shape.ShapeAppearanceModel;
import com.sivr.goya.Lang;
import com.sivr.goya.MainActivity;
import com.sivr.goya.Prefs;
import com.sivr.goya.R;
import com.sivr.goya.Ui;
import com.sivr.goya.engine.Engine;
import com.sivr.goya.engine.ModelCatalog;
import com.sivr.goya.engine.ModelStore;

import org.json.JSONArray;
import org.json.JSONObject;

/**
 * The voice keyboard (Material 3, follows the wallpaper colors on Android 12+, light/dark with the system):
 * live text as composing text plus a live preview, and the few keys needed to fix it up. Two layouts:
 * expanded (large mic FAB, language chip, preview/status, a punctuation row ؟ ! ، [touchpad] . : ؛ whose glyphs
 * follow the recognition language, a full-width space bar) and collapsed (one thin bar: expand, globe, touchpad, mic pill, enter, backspace). The last layout
 * is remembered. UI language follows the app setting (Lang); the view is rebuilt when it changes.
 *
 * Cursor touchpad (since 0.3.1; in the middle of the punctuation row since 0.3.2): a trackpad key (both layouts), or a long-press / sideways drag on space, moves
 * the cursor like a laptop trackpad: relative to how far the finger travels (CursorTouchpad: ~9dp per character,
 * ~20dp per line, mild acceleration for fast swipes), tracking the finger anywhere until it lifts, with a haptic tick
 * per step. Left/right are VISUAL:
 * the logical direction comes from the text around the cursor (CursorBidi), so in Persian dragging right moves
 * toward the start of the sentence. Characters move with setSelection over whole graphemes; lines use DPAD
 * up/down (only in multi-line fields, never past the first/last character so focus can't jump to another field).
 */
public class GoyaIme extends InputMethodService implements Engine.Callback, ModelStore.Listener {
    private static final int ST_IDLE = 0, ST_LISTENING = 1, ST_FINISHING = 2;
    private static final int PV_HINT = 0, PV_LIVE = 1, PV_ACTION = 2, PV_ERROR = 3;

    private final Handler h = new Handler(Looper.getMainLooper());
    private Prefs prefs;
    private Engine engine;
    private int state = ST_IDLE;
    private Runnable afterStop;

    /** Themed (Material 3 + dynamic colors) context the keyboard views are inflated with; rebuilt with the view. */
    private Context tc;
    private View root;
    private View expandedView, collapsedView;
    private boolean collapsed;

    // expanded
    private Chip langChip;
    private LinearLayout preview;
    private TextView status;
    private LevelBars levels;
    private FloatingActionButton mic;
    private View halo1, halo2;
    private MaterialButton enterBtn;
    private LinearLayout punctRow;
    private final MaterialButton[] punctKeys = new MaterialButton[6];
    // collapsed
    private MaterialCardView cMic;
    private ImageView cMicIcon;
    private TextView cMicLabel;
    private LevelBars cLevels;
    private MaterialButton cEnterBtn;

    private CursorTouchpad pad;
    // Selection mode (0.4.0): double-tap the touchpad key; while on, the touchpad extends a selection from an anchor.
    private boolean selMode;
    private int selAnchor = -1, selFocus = -1;
    private long padDownT, padLastTapUp;
    private boolean padDouble;
    private MaterialButton padKeyE, padKeyC;
    private String builtLang = "";
    private ValueAnimator breath, shapeAnim;
    private float level, breathV;
    private float micCorner = -1;
    private String liveDone = "";       // text committed during the current listening session (for the preview)

    // Punctuation row (0.3.2, Amir's order), Persian reading order from the right edge: ؟ ! ، [touchpad] . : ؛
    // The English set puts its equivalents in the same places (the row is never mirrored).
    private static final String[] PUNCT_FA = {"؟", "!", "،", ".", ":", "؛"};
    private static final String[] PUNCT_EN = {"?", "!", ",", ".", ":", ";"};
    private static final int PAD_SLOT = 3;  // touchpad is the 4th key from the right (the middle of 7)
    private static final int SCRIPT_NONE = 0, SCRIPT_ARABIC = 1, SCRIPT_LATIN = 2;
    private int lastScript = SCRIPT_NONE;   // script of the latest recognized text (decides the auto punctuation row)

    // text assembly for the current utterance
    private String prefix = null;     // " " or "" in front of the composing text, decided when composing starts
    private boolean composing;
    private String curLang = "";

    @Override public void onCreate() {
        super.onCreate();
        prefs = new Prefs(this);
        engine = Engine.get(this);
        ModelStore.get(this).addListener(this);
    }

    @Override public void onDestroy() {
        ModelStore.get(this).removeListener(this);
        engine.cancel();
        stopBreath();
        super.onDestroy();
    }

    @Override public boolean onEvaluateFullscreenMode() { return false; }

    @Override public View onCreateInputView() {
        stopBreath();
        builtLang = Lang.tag(this);
        tc = DynamicColors.wrapContextIfAvailable(new ContextThemeWrapper(Lang.wrap(this), R.style.Theme_Goya_Keyboard));
        root = buildView();
        return root;
    }

    @Override public void onStartInputView(EditorInfo info, boolean restarting) {
        super.onStartInputView(info, restarting);
        if (root != null && !builtLang.equals(Lang.tag(this))) setInputView(onCreateInputView());   // UI language changed
        composing = false;
        prefix = null;
        setCollapsed(prefs.startCollapsed(), false);
        updateEnterKey(info);
        updateLangChip();
        refreshStatus();
        tintNavBar();
        if (micAllowed() && ModelStore.get(this).isReady(prefs.model())) engine.prepare(prefs.model());
    }

    @Override public void onFinishInputView(boolean finishingInput) {
        if (state != ST_IDLE) {
            InputConnection ic = getCurrentInputConnection();
            if (ic != null) ic.finishComposingText();
            engine.cancel();
            setState(ST_IDLE);
        }
        composing = false;
        if (pad != null) pad.end();
        setSelMode(false);
        stopBreath();
        super.onFinishInputView(finishingInput);
    }

    @Override public void onLowMemory() {
        super.onLowMemory();
        if (state == ST_IDLE) engine.release();
    }

    // ---------------------------------------------------------------- view

    private int c(int attr) { return MaterialColors.getColor(tc, attr, 0xFF808080); }
    private int dp(float v) { return Ui.dp(this, v); }
    private String s(int id) { return tc.getString(id); }
    private String s(int id, Object... a) { return tc.getString(id, a); }

    /** Gesture-nav strip under the keyboard gets the keyboard's surface color (no black band). */
    @SuppressWarnings("deprecation")
    private void tintNavBar() {
        if (getWindow() == null) return;
        Window w = getWindow().getWindow();
        if (w == null) return;
        int bg = c(R.attr.colorSurfaceContainer);
        w.addFlags(WindowManager.LayoutParams.FLAG_DRAWS_SYSTEM_BAR_BACKGROUNDS);
        w.setNavigationBarColor(bg);
        if (Build.VERSION.SDK_INT >= 26) {
            View d = w.getDecorView();
            int f = d.getSystemUiVisibility();
            f = MaterialColors.isColorLight(bg) ? f | View.SYSTEM_UI_FLAG_LIGHT_NAVIGATION_BAR : f & ~View.SYSTEM_UI_FLAG_LIGHT_NAVIGATION_BAR;
            d.setSystemUiVisibility(f);
        }
    }

    private View buildView() {
        View v = LayoutInflater.from(tc).inflate(R.layout.kb_root, null);
        expandedView = v.findViewById(R.id.kb_expanded);
        collapsedView = v.findViewById(R.id.kb_collapsed);

        // expanded
        langChip = v.findViewById(R.id.kb_lang);
        langChip.setOnClickListener(new View.OnClickListener() { public void onClick(View b) { haptic(b); cycleLang(); } });
        preview = v.findViewById(R.id.kb_preview);
        status = v.findViewById(R.id.kb_status);
        levels = v.findViewById(R.id.kb_levels);
        v.findViewById(R.id.kb_settings).setOnClickListener(new View.OnClickListener() { public void onClick(View b) { openApp(); } });
        View globe = v.findViewById(R.id.kb_globe);
        bind(globe, new Runnable() { public void run() { switchKeyboard(); } });
        globe.setOnLongClickListener(pickerOnLongClick());
        v.findViewById(R.id.kb_collapse).setOnClickListener(new View.OnClickListener() { public void onClick(View b) { haptic(b); setCollapsed(true, true); } });
        mic = v.findViewById(R.id.kb_mic);
        mic.setOnClickListener(new View.OnClickListener() { public void onClick(View b) { haptic(b); toggleMic(); } });
        halo1 = v.findViewById(R.id.kb_halo1);
        halo2 = v.findViewById(R.id.kb_halo2);
        setupBackspace(v.findViewById(R.id.kb_back));
        enterBtn = v.findViewById(R.id.kb_enter);
        bind(enterBtn, new Runnable() { public void run() { pressEnter(); } });
        punctRow = v.findViewById(R.id.kb_punct);
        LayoutInflater li = LayoutInflater.from(tc);
        for (int i = 0; i < punctKeys.length; i++) {
            if (i == PAD_SLOT) punctRow.addView(li.inflate(R.layout.kb_pad_key, punctRow, false));
            final MaterialButton k = (MaterialButton) li.inflate(R.layout.kb_punct_key, punctRow, false);
            punctKeys[i] = k;
            punctRow.addView(k);
            bind(k, new Runnable() { public void run() { typePunct(k.getText().toString()); } });
        }
        setupSpace(v.findViewById(R.id.kb_space));
        setupPadKey(punctRow.findViewById(R.id.kb_pad));
        padKeyE = punctRow.findViewById(R.id.kb_pad);

        // collapsed
        v.findViewById(R.id.kc_expand).setOnClickListener(new View.OnClickListener() { public void onClick(View b) { haptic(b); setCollapsed(false, true); } });
        View cGlobe = v.findViewById(R.id.kc_globe);
        bind(cGlobe, new Runnable() { public void run() { switchKeyboard(); } });
        cGlobe.setOnLongClickListener(pickerOnLongClick());
        cMic = v.findViewById(R.id.kc_mic);
        cMic.setOnClickListener(new View.OnClickListener() { public void onClick(View b) { haptic(b); toggleMic(); } });
        cMicIcon = v.findViewById(R.id.kc_mic_icon);
        cMicLabel = v.findViewById(R.id.kc_mic_label);
        cLevels = v.findViewById(R.id.kc_levels);
        cEnterBtn = v.findViewById(R.id.kc_enter);
        bind(cEnterBtn, new Runnable() { public void run() { pressEnter(); } });
        setupBackspace(v.findViewById(R.id.kc_back));
        setupPadKey(v.findViewById(R.id.kc_pad));
        padKeyC = v.findViewById(R.id.kc_pad);

        halo1.setBackground(Ui.circle(c(R.attr.colorError)));
        halo2.setBackground(Ui.circle(c(R.attr.colorError)));
        levels.setColor(c(R.attr.colorError));
        Ui.applyFont(v);
        micCorner = -1;
        applyMode();
        updatePunctRow();

        if (pad != null) pad.end();
        pad = new CursorTouchpad(getResources().getDisplayMetrics().density, padTarget);
        return v;
    }

    private void setCollapsed(boolean col, boolean remember) {
        collapsed = col;
        if (remember) prefs.setKbMode(col ? "collapsed" : "expanded");
        applyMode();
    }

    private void applyMode() {
        if (expandedView == null) return;
        expandedView.setVisibility(collapsed ? View.GONE : View.VISIBLE);
        collapsedView.setVisibility(collapsed ? View.VISIBLE : View.GONE);
        updateMicViews();
        if (!collapsed) updatePunctRow();
    }

    private View.OnLongClickListener pickerOnLongClick() {
        return new View.OnLongClickListener() { public boolean onLongClick(View v) {
            InputMethodManager imm = (InputMethodManager) getSystemService(INPUT_METHOD_SERVICE);
            if (imm != null) imm.showInputMethodPicker();
            return true;
        }};
    }

    /** Click = haptic + the action now, or after the live text is finalized when listening. */
    private void bind(View v, final Runnable action) {
        v.setOnClickListener(new View.OnClickListener() { public void onClick(View b) {
            haptic(b);
            runKey(action);
        }});
    }

    private void runKey(Runnable action) {
        if (state == ST_IDLE) action.run();
        else { afterStop = action; stopListening(); }
    }

    private void setupBackspace(final View v) {
        final Runnable[] rep = new Runnable[1];
        rep[0] = new Runnable() { public void run() {
            if (state == ST_IDLE) deleteOne();
            h.postDelayed(rep[0], 55);
        }};
        v.setOnTouchListener(new View.OnTouchListener() { public boolean onTouch(View view, MotionEvent e) {
            switch (e.getActionMasked()) {
                case MotionEvent.ACTION_DOWN:
                    if (Build.VERSION.SDK_INT >= 21) view.getBackground().setHotspot(e.getX(), e.getY());
                    view.setPressed(true);
                    haptic(view);
                    if (state != ST_IDLE) { afterStop = null; stopListening(); }
                    else deleteOne();
                    h.postDelayed(rep[0], 420);
                    return true;
                case MotionEvent.ACTION_UP:
                case MotionEvent.ACTION_CANCEL:
                    view.setPressed(false);
                    h.removeCallbacks(rep[0]);
                    return true;
            }
            return false;
        }});
    }

    // ---------------------------------------------------------------- cursor touchpad

    /** Trackpad key: touching it starts the touchpad; the finger is tracked (even outside the key) until it lifts. */
    private void setupPadKey(View k) {
        if (k == null) return;
        k.setOnTouchListener(new View.OnTouchListener() { public boolean onTouch(View view, MotionEvent e) {
            switch (e.getActionMasked()) {
                case MotionEvent.ACTION_DOWN:
                    if (Build.VERSION.SDK_INT >= 21 && view.getBackground() != null) view.getBackground().setHotspot(e.getX(), e.getY());
                    view.getParent().requestDisallowInterceptTouchEvent(true);
                    padDownT = e.getEventTime();
                    padDouble = padDownT - padLastTapUp < DOUBLE_TAP_MS;
                    padLastTapUp = 0;
                    if (padDouble && !selMode) setSelMode(true);
                    haptic(view);
                    pad.start(view, e.getRawX(), e.getRawY(), e.getEventTime(), multiLine());
                    return true;
                case MotionEvent.ACTION_MOVE:
                    for (int i = 0; i < e.getHistorySize(); i++) {
                        float hx = e.getHistoricalX(i) + e.getRawX() - e.getX(), hy = e.getHistoricalY(i) + e.getRawY() - e.getY();
                        pad.move(hx, hy, e.getHistoricalEventTime(i));
                    }
                    pad.move(e.getRawX(), e.getRawY(), e.getEventTime());
                    return true;
                case MotionEvent.ACTION_UP:
                case MotionEvent.ACTION_CANCEL: {
                    pad.end();
                    boolean tap = e.getActionMasked() == MotionEvent.ACTION_UP && padSteps == 0
                            && e.getEventTime() - padDownT < TAP_MS;
                    if (tap && !padDouble) {
                        if (selMode) setSelMode(false);          // a single tap leaves selection mode
                        padLastTapUp = e.getEventTime();         // may be the first half of a double-tap
                    }
                    padLook();
                    return true;
                }
            }
            return false;
        }});
    }

    private static final long DOUBLE_TAP_MS = 320, TAP_MS = 260;
    private int padSteps;

    /** Selection mode on/off: the touchpad keys keep a primary outline and tint, and the preview says what to do. */
    private void setSelMode(boolean on) {
        if (selMode == on) return;
        selMode = on;
        selAnchor = selFocus = -1;
        if (on) {
            if (state == ST_LISTENING) { afterStop = null; stopListening(); }
            if (status != null) setPreview(s(R.string.st_select_mode), PV_ACTION, false);
        } else {
            refreshStatus();
        }
        padLook();
    }

    private void padLook() {
        for (MaterialButton b : new MaterialButton[]{padKeyE, padKeyC}) {
            if (b == null || (pad != null && pad.active() && b.isPressed())) continue;
            b.setStrokeColor(Ui.csl(c(selMode ? R.attr.colorPrimary : R.attr.colorOutlineVariant)));
            b.setStrokeWidth(selMode ? dp(2) : dp(1));
            b.setIconTint(Ui.csl(c(selMode ? R.attr.colorOnPrimaryContainer : R.attr.colorOnSurfaceVariant)));
            b.setBackgroundTintList(Ui.csl(c(selMode ? R.attr.colorPrimaryContainer : R.attr.colorSurfaceContainerHighest)));
        }
    }

    /** Space: a tap types a space; holding it (350 ms) or dragging it sideways turns it into the touchpad
     *  (like Gboard's space-bar cursor, and up/down moves lines too). */
    private void setupSpace(final View k) {
        final float slop = Math.max(ViewConfiguration.get(this).getScaledTouchSlop(), dp(10));
        final float[] down = new float[2];
        final Runnable hold = new Runnable() { public void run() {
            if (!k.isPressed() || pad.active()) return;
            haptic(k);
            pad.start(k, down[0], down[1], android.os.SystemClock.uptimeMillis(), multiLine());
        }};
        k.setOnTouchListener(new View.OnTouchListener() { public boolean onTouch(View view, MotionEvent e) {
            switch (e.getActionMasked()) {
                case MotionEvent.ACTION_DOWN:
                    if (Build.VERSION.SDK_INT >= 21 && view.getBackground() != null) view.getBackground().setHotspot(e.getX(), e.getY());
                    view.setPressed(true);
                    view.getParent().requestDisallowInterceptTouchEvent(true);
                    down[0] = e.getRawX(); down[1] = e.getRawY();
                    h.postDelayed(hold, 350);
                    return true;
                case MotionEvent.ACTION_MOVE:
                    if (!pad.active() && Math.abs(e.getRawX() - down[0]) > slop) {
                        h.removeCallbacks(hold);
                        haptic(view);
                        // start from here, not from the down point: no jump by the slop distance
                        pad.start(view, e.getRawX(), e.getRawY(), e.getEventTime(), multiLine());
                    }
                    pad.move(e.getRawX(), e.getRawY(), e.getEventTime());
                    return true;
                case MotionEvent.ACTION_UP:
                    h.removeCallbacks(hold);
                    view.setPressed(false);
                    if (pad.active()) pad.end();
                    else { haptic(view); runKey(new Runnable() { public void run() { commit(" "); } }); }
                    return true;
                case MotionEvent.ACTION_CANCEL:
                    h.removeCallbacks(hold);
                    view.setPressed(false);
                    pad.end();
                    return true;
            }
            return false;
        }});
    }

    /** Active touchpad look: the key stays pressed and gets a primary outline until the finger lifts. */
    private void padActive(View host, boolean on) {
        if (host == null) return;
        host.setPressed(on);
        if (host instanceof MaterialButton) {
            MaterialButton b = (MaterialButton) host;
            b.setStrokeColor(Ui.csl(c(on ? R.attr.colorPrimary : R.attr.colorOutlineVariant)));
            b.setStrokeWidth(on ? dp(2) : (host.getId() == R.id.kb_space ? 0 : dp(1)));
        }
    }

    private boolean multiLine() {
        EditorInfo ei = getCurrentInputEditorInfo();
        return ei != null && (ei.inputType & android.text.InputType.TYPE_TEXT_FLAG_MULTI_LINE) != 0;
    }

    private final CursorTouchpad.Target padTarget = new CursorTouchpad.Target() {
        public void onPadStart(View host) {
            padActive(host, true);
            // live dictation owns the composing text: finish it first, the cursor moves once it is final
            if (state == ST_LISTENING) { afterStop = null; stopListening(); }
        }
        public void onPadEnd(View host, int steps) {
            padSteps = steps;
            padActive(host, false);
            padLook();
            Log.i("Goya", "touchpad: " + steps + " steps" + (selMode ? " (select)" : ""));
        }
        public void tick(View host) {
            if (host != null && prefs.haptic()) host.performHapticFeedback(Build.VERSION.SDK_INT >= 27
                    ? HapticFeedbackConstants.TEXT_HANDLE_MOVE : HapticFeedbackConstants.CLOCK_TICK,
                    HapticFeedbackConstants.FLAG_IGNORE_GLOBAL_SETTING);
        }
        public boolean step(int axis, int dir) {
            if (state != ST_IDLE) return false;
            if (selMode) return axis == 0 ? stepSelect(dir > 0) : stepSelectLine(dir > 0);
            return axis == 0 ? stepChar(dir > 0) : stepLine(dir > 0);
        }
    };

    /** One user-perceived character visually left/right (see CursorBidi for the bidi rule). */
    private boolean stepChar(boolean visualRight) {
        InputConnection ic = getCurrentInputConnection();
        if (ic == null) return false;
        if (composing) { ic.finishComposingText(); composing = false; prefix = null; }
        CharSequence before = null, after = null, selected = null;
        int selStart = -1, selEnd = -1;
        if (Build.VERSION.SDK_INT >= 31) {
            android.view.inputmethod.SurroundingText st = ic.getSurroundingText(64, 64, 0);
            if (st != null && st.getText() != null && st.getSelectionStart() >= 0) {
                CharSequence t = st.getText();
                int a = Math.min(st.getSelectionStart(), st.getSelectionEnd()), b = Math.max(st.getSelectionStart(), st.getSelectionEnd());
                before = t.subSequence(0, a); after = t.subSequence(b, t.length()); selected = t.subSequence(a, b);
                if (st.getOffset() >= 0) { selStart = st.getOffset() + a; selEnd = st.getOffset() + b; }
            }
        }
        if (before == null) {
            before = ic.getTextBeforeCursor(64, 0);
            after = ic.getTextAfterCursor(64, 0);
            selected = ic.getSelectedText(0);
        }
        if (selStart < 0) {
            ExtractedTextRequest req = new ExtractedTextRequest();
            ExtractedText et = null;
            try { et = ic.getExtractedText(req, 0); } catch (Exception ignored) {}
            if (et != null && et.selectionStart >= 0) {
                selStart = et.startOffset + Math.min(et.selectionStart, et.selectionEnd);
                selEnd = et.startOffset + Math.max(et.selectionStart, et.selectionEnd);
            }
        }
        int dir = CursorBidi.logicalDir(before, after, visualRight, arabicPunct());
        if (selStart < 0) {
            // position unknown (unusual editor): let the editor move visually itself
            if (dir < 0 ? (before == null || before.length() == 0) : (after == null || after.length() == 0)) return false;
            sendDownUpKeyEvents(visualRight ? KeyEvent.KEYCODE_DPAD_RIGHT : KeyEvent.KEYCODE_DPAD_LEFT);
            return true;
        }
        if (selected != null && selected.length() > 0 || selEnd > selStart) {
            int p = dir < 0 ? selStart : selEnd;   // first step collapses a selection toward the drag
            return ic.setSelection(p, p);
        }
        int n = dir < 0 ? CursorBidi.clusterBefore(before) : CursorBidi.clusterAfter(after);
        if (n == 0) return false;
        int p = selStart + dir * n;
        return ic.setSelection(p, p);
    }

    /** Text around the selection: before / selected / after and absolute positions (-1 when the editor hides them). */
    private static final class Around { CharSequence before, selected, after; int start = -1, end = -1; }

    private Around around(InputConnection ic) {
        Around r = new Around();
        if (Build.VERSION.SDK_INT >= 31) {
            android.view.inputmethod.SurroundingText st = ic.getSurroundingText(64, 64, 0);
            if (st != null && st.getText() != null && st.getSelectionStart() >= 0) {
                CharSequence t = st.getText();
                int a = Math.min(st.getSelectionStart(), st.getSelectionEnd()), b = Math.max(st.getSelectionStart(), st.getSelectionEnd());
                r.before = t.subSequence(0, a); r.after = t.subSequence(b, t.length()); r.selected = t.subSequence(a, b);
                if (st.getOffset() >= 0) { r.start = st.getOffset() + a; r.end = st.getOffset() + b; }
            }
        }
        if (r.before == null) {
            r.before = ic.getTextBeforeCursor(64, 0);
            r.after = ic.getTextAfterCursor(64, 0);
            r.selected = ic.getSelectedText(0);
        }
        if (r.selected == null) r.selected = "";
        if (r.start < 0) {
            ExtractedText et = null;
            try { et = ic.getExtractedText(new ExtractedTextRequest(), 0); } catch (Exception ignored) {}
            if (et != null && et.selectionStart >= 0) {
                r.start = et.startOffset + Math.min(et.selectionStart, et.selectionEnd);
                r.end = et.startOffset + Math.max(et.selectionStart, et.selectionEnd);
            }
        }
        return r;
    }

    /** Selection mode: move the selection's free end (focus) one character visually; the anchor stays put. */
    private boolean stepSelect(boolean visualRight) {
        InputConnection ic = getCurrentInputConnection();
        if (ic == null) return false;
        if (composing) { ic.finishComposingText(); composing = false; prefix = null; }
        Around r = around(ic);
        if (r.start < 0) {
            // positions unknown: shift + arrow extends the selection in standard editors
            sendShifted(visualRight ? KeyEvent.KEYCODE_DPAD_RIGHT : KeyEvent.KEYCODE_DPAD_LEFT);
            return true;
        }
        if (selAnchor < 0 || Math.min(selAnchor, selFocus) != r.start || Math.max(selAnchor, selFocus) != r.end) {
            selAnchor = r.start; selFocus = r.end;     // (re)start from what the editor shows
        }
        CharSequence b, a;
        if (selFocus == r.end) { b = TextUtilsCat(r.before, r.selected); a = r.after; }
        else { b = r.before; a = TextUtilsCat(r.selected, r.after); }
        int dir = CursorBidi.logicalDir(b, a, visualRight, arabicPunct());
        int n = dir < 0 ? CursorBidi.clusterBefore(b) : CursorBidi.clusterAfter(a);
        if (n == 0) return false;
        selFocus += dir * n;
        return ic.setSelection(Math.min(selAnchor, selFocus), Math.max(selAnchor, selFocus));
    }

    private static CharSequence TextUtilsCat(CharSequence x, CharSequence y) {
        return (x == null ? "" : x.toString()) + (y == null ? "" : y.toString());
    }

    /** Selection mode, vertical: shift + up/down (the editor knows its lines), then pick up where the focus went. */
    private boolean stepSelectLine(boolean down) {
        InputConnection ic = getCurrentInputConnection();
        if (ic == null || !multiLine()) return false;
        if (composing) { ic.finishComposingText(); composing = false; prefix = null; }
        CharSequence edge = down ? ic.getTextAfterCursor(1, 0) : ic.getTextBeforeCursor(1, 0);
        if (edge == null || edge.length() == 0) return false;
        sendShifted(down ? KeyEvent.KEYCODE_DPAD_DOWN : KeyEvent.KEYCODE_DPAD_UP);
        selAnchor = selFocus = -1;   // re-read on the next horizontal step
        return true;
    }

    private void sendShifted(int code) {
        InputConnection ic = getCurrentInputConnection();
        if (ic == null) return;
        long t = android.os.SystemClock.uptimeMillis();
        int meta = KeyEvent.META_SHIFT_ON | KeyEvent.META_SHIFT_LEFT_ON;
        ic.sendKeyEvent(new KeyEvent(t, t, KeyEvent.ACTION_DOWN, code, 0, meta));
        ic.sendKeyEvent(new KeyEvent(t, t, KeyEvent.ACTION_UP, code, 0, meta));
    }

    /** One line up/down with DPAD keys (the editor knows its own line layout). Single-line fields: nothing. */
    private boolean stepLine(boolean down) {
        InputConnection ic = getCurrentInputConnection();
        if (ic == null || !multiLine()) return false;
        if (composing) { ic.finishComposingText(); composing = false; prefix = null; }
        CharSequence edge = down ? ic.getTextAfterCursor(1, 0) : ic.getTextBeforeCursor(1, 0);
        if (edge == null || edge.length() == 0) return false;   // never let DPAD move focus out of the field
        sendDownUpKeyEvents(down ? KeyEvent.KEYCODE_DPAD_DOWN : KeyEvent.KEYCODE_DPAD_UP);
        return true;
    }

    // ---------------------------------------------------------------- keys

    private void haptic(View v) {
        if (prefs.haptic()) v.performHapticFeedback(HapticFeedbackConstants.KEYBOARD_TAP,
                HapticFeedbackConstants.FLAG_IGNORE_GLOBAL_SETTING);
    }

    private void commit(String s) {
        InputConnection ic = getCurrentInputConnection();
        if (ic != null) ic.commitText(s, 1);
    }

    /** Closing marks (؟ ، . ! » ؛ ? , ; ) hug the word and add a space; « opens (space before, none after);
     *  English quotes are typed as-is. */
    private void typePunct(String s) {
        InputConnection ic = getCurrentInputConnection();
        if (ic == null || s.isEmpty()) return;
        CharSequence b = ic.getTextBeforeCursor(1, 0);
        boolean spaceBefore = b != null && b.length() == 1 && b.charAt(0) == ' ';
        if (s.equals("\"") || s.equals("'")) { ic.commitText(s, 1); return; }
        if (s.equals("«")) {
            boolean needSpace = b != null && b.length() == 1 && !Character.isWhitespace(b.charAt(0));
            ic.commitText((needSpace ? " " : "") + s, 1);
            return;
        }
        if (spaceBefore) ic.deleteSurroundingText(1, 0);
        ic.commitText(s + " ", 1);
    }

    // ---------------------------------------------------------------- punctuation language

    /** True when the punctuation row should be Persian/Arabic-script (؟ ، ؛ « »). */
    private boolean arabicPunct() {
        String sel = prefs.lang();
        if (!sel.isEmpty()) return isArabicLang(sel);                    // the language toggle wins when set
        if (lastScript != SCRIPT_NONE) return lastScript == SCRIPT_ARABIC; // auto: latest recognized text
        if (!curLang.isEmpty()) return isArabicLang(curLang);           // auto: language tinyasr detected
        InputConnection ic = getCurrentInputConnection();                // auto: what is already in the field
        if (ic != null) {
            int sc = scriptOf(ic.getTextBeforeCursor(40, 0));
            if (sc != SCRIPT_NONE) return sc == SCRIPT_ARABIC;
        }
        ModelCatalog.Entry e = ModelCatalog.find(prefs.model());       // finally the model (en-fa -> Persian)
        if (e == null) return true;
        for (String l : e.langs.split(",")) if (isArabicLang(l)) return true;
        return false;
    }

    private static boolean isArabicLang(String l) { return l.equals("fa") || l.equals("ar") || l.equals("ur"); }

    /** Script of the last letter-bearing run of the text: Arabic script vs Latin (latest letter wins). */
    static int scriptOf(CharSequence t) {
        if (t == null) return SCRIPT_NONE;
        for (int i = t.length() - 1; i >= 0; i--) {
            char ch = t.charAt(i);
            if ((ch >= 0x0600 && ch <= 0x06FF) || (ch >= 0x0750 && ch <= 0x077F) || (ch >= 0xFB50 && ch <= 0xFDFF)
                    || (ch >= 0xFE70 && ch <= 0xFEFF)) {
                if (Character.isLetter(ch)) return SCRIPT_ARABIC;
            } else if ((ch >= 'a' && ch <= 'z') || (ch >= 'A' && ch <= 'Z') || (ch >= 0xC0 && ch <= 0x24F && Character.isLetter(ch))) {
                return SCRIPT_LATIN;
            }
        }
        return SCRIPT_NONE;
    }

    private void noteRecognized(String text) {
        int sc = scriptOf(text);
        if (sc != SCRIPT_NONE && sc != lastScript) { lastScript = sc; updatePunctRow(); }
    }

    private void updatePunctRow() {
        if (punctRow == null || punctKeys[0] == null) return;
        boolean fa = arabicPunct();
        String[] set = fa ? PUNCT_FA : PUNCT_EN;
        for (int i = 0; i < punctKeys.length; i++) punctKeys[i].setText(set[i]);
        // one fixed physical order for both sets (laid out RTL in kb_root.xml): ؟/? right edge, touchpad middle, ؛/; left edge
    }

    private void deleteOne() {
        InputConnection ic = getCurrentInputConnection();
        if (ic == null) return;
        CharSequence sel = ic.getSelectedText(0);
        if (sel != null && sel.length() > 0) ic.commitText("", 1);
        else sendDownUpKeyEvents(KeyEvent.KEYCODE_DEL);
    }

    private void pressEnter() {
        InputConnection ic = getCurrentInputConnection();
        if (ic == null) return;
        EditorInfo ei = getCurrentInputEditorInfo();
        int action = ei == null ? EditorInfo.IME_ACTION_NONE : ei.imeOptions & EditorInfo.IME_MASK_ACTION;
        boolean noEnterAction = ei != null && (ei.imeOptions & EditorInfo.IME_FLAG_NO_ENTER_ACTION) != 0;
        boolean multiLine = ei != null && (ei.inputType & android.text.InputType.TYPE_TEXT_FLAG_MULTI_LINE) != 0;
        if (!noEnterAction && !multiLine && action != EditorInfo.IME_ACTION_NONE && action != EditorInfo.IME_ACTION_UNSPECIFIED) {
            ic.performEditorAction(action);
        } else {
            sendDownUpKeyEvents(KeyEvent.KEYCODE_ENTER);
        }
    }

    private void updateEnterKey(EditorInfo ei) {
        if (enterBtn == null) return;
        int action = ei == null ? EditorInfo.IME_ACTION_NONE : ei.imeOptions & EditorInfo.IME_MASK_ACTION;
        boolean noEnterAction = ei != null && (ei.imeOptions & EditorInfo.IME_FLAG_NO_ENTER_ACTION) != 0;
        boolean multiLine = ei != null && (ei.inputType & android.text.InputType.TYPE_TEXT_FLAG_MULTI_LINE) != 0;
        String label = null;
        if (!noEnterAction && !multiLine) {
            switch (action) {
                case EditorInfo.IME_ACTION_GO: label = s(R.string.enter_go); break;
                case EditorInfo.IME_ACTION_SEARCH: label = s(R.string.enter_search); break;
                case EditorInfo.IME_ACTION_SEND: label = s(R.string.enter_send); break;
                case EditorInfo.IME_ACTION_NEXT: label = s(R.string.enter_next); break;
                case EditorInfo.IME_ACTION_DONE: label = s(R.string.enter_done); break;
                case EditorInfo.IME_ACTION_PREVIOUS: label = s(R.string.enter_prev); break;
            }
        }
        setEnter(enterBtn, label);
        setEnter(cEnterBtn, label);
    }

    private void setEnter(MaterialButton b, String label) {
        if (b == null) return;
        if (label == null) { b.setText(""); b.setIcon(ContextCompat.getDrawable(tc, R.drawable.ms_keyboard_return)); }
        else { b.setIcon(null); b.setText(label); }
    }

    @SuppressWarnings("deprecation")
    private void switchKeyboard() {
        boolean ok = false;
        if (Build.VERSION.SDK_INT >= 28) ok = switchToPreviousInputMethod();
        else {
            InputMethodManager imm = (InputMethodManager) getSystemService(INPUT_METHOD_SERVICE);
            IBinder token = getWindow() != null && getWindow().getWindow() != null
                    ? getWindow().getWindow().getAttributes().token : null;
            if (imm != null && token != null) ok = imm.switchToLastInputMethod(token);
        }
        if (!ok) {
            InputMethodManager imm = (InputMethodManager) getSystemService(INPUT_METHOD_SERVICE);
            if (imm != null) imm.showInputMethodPicker();
        }
    }

    private void openApp() {
        Intent i = new Intent(this, MainActivity.class);
        i.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK | Intent.FLAG_ACTIVITY_CLEAR_TOP);
        startActivity(i);
    }

    private void cycleLang() {
        ModelCatalog.Entry e = ModelCatalog.find(prefs.model());
        String[] langs = e == null ? new String[0] : e.langs.split(",");
        String cur = prefs.lang();
        String next = "";
        if (langs.length > 1) {
            if (cur.isEmpty()) next = langs[0];
            else {
                int idx = -1;
                for (int i = 0; i < langs.length; i++) if (langs[i].equals(cur)) idx = i;
                next = (idx < 0 || idx + 1 >= langs.length) ? "" : langs[idx + 1];
            }
        }
        prefs.setLang(next);
        if (!next.isEmpty()) lastScript = SCRIPT_NONE;   // a fixed language decides; auto starts from the next text
        updateLangChip();
        updatePunctRow();
    }

    private void updateLangChip() {
        if (langChip == null) return;
        ModelCatalog.Entry e = ModelCatalog.find(prefs.model());
        String l = prefs.lang();
        if (e != null && !l.isEmpty() && !("," + e.langs + ",").contains("," + l + ",")) { prefs.setLang(""); l = ""; }
        langChip.setText(Prefs.langName(tc, l));
        langChip.setVisibility(e != null && e.langs.contains(",") ? View.VISIBLE : View.GONE);
    }

    // ---------------------------------------------------------------- status / preview / mic

    private boolean micAllowed() {
        return checkSelfPermission(Manifest.permission.RECORD_AUDIO) == PackageManager.PERMISSION_GRANTED;
    }

    private static String join(String a, String b) {
        if (a == null || a.isEmpty()) return b;
        if (b == null || b.isEmpty()) return a;
        return a + " " + b;
    }

    /** The preview pill above the keys: live text while listening, otherwise the status / a call to action. */
    private void setPreview(String text, int kind, boolean openAppOnTap) {
        if (status == null) return;
        int bg, fg;
        switch (kind) {
            case PV_ACTION: bg = c(R.attr.colorTertiaryContainer); fg = c(R.attr.colorOnTertiaryContainer); break;
            case PV_ERROR: bg = c(R.attr.colorErrorContainer); fg = c(R.attr.colorOnErrorContainer); break;
            case PV_LIVE: bg = c(R.attr.goyaKeyColor); fg = c(R.attr.colorOnSurface); break;
            default: bg = c(R.attr.goyaKeyColor); fg = c(R.attr.colorOnSurfaceVariant); break;
        }
        preview.setBackground(new RippleDrawable(Ui.csl(c(R.attr.colorControlHighlight)), Ui.round(bg, dp(20)), null));
        status.setText(text);
        status.setTextColor(fg);
        status.setTextSize(kind == PV_LIVE ? 15 : 13.5f);
        if (openAppOnTap) preview.setOnClickListener(new View.OnClickListener() { public void onClick(View v) { openApp(); } });
        else { preview.setOnClickListener(null); preview.setClickable(false); }
    }

    private void showLive(String text) {
        if (state != ST_LISTENING || text == null || text.isEmpty()) return;
        setPreview(text, PV_LIVE, false);
        if (cMicLabel != null) { cMicLabel.setText(text); cMicLabel.setVisibility(View.VISIBLE); }
    }

    private void refreshStatus() {
        if (status == null) return;
        ModelStore store = ModelStore.get(this);
        String model = prefs.model();
        if (state == ST_LISTENING) {
            setPreview(curLang.isEmpty() ? s(R.string.st_listening) : s(R.string.st_listening_lang, Prefs.langName(tc, curLang)), PV_HINT, false);
            status.setTextColor(c(R.attr.colorError));
        } else if (state == ST_FINISHING) {
            setPreview(s(R.string.st_finishing), PV_HINT, false);
        } else if (!store.isReady(model)) {
            ModelStore.State s = store.state(model);
            if (s.status == ModelStore.DOWNLOADING || s.status == ModelStore.INSTALLING) {
                int pct = s.total > 0 ? (int) (100 * s.done / s.total) : 0;
                setPreview(s(R.string.st_downloading, Ui.num(tc, pct)), PV_HINT, true);
            } else {
                setPreview(s(R.string.st_no_model), PV_ACTION, true);
            }
        } else if (!micAllowed()) {
            setPreview(s(R.string.st_need_mic), PV_ACTION, true);
        } else if (engine.isLoading()) {
            setPreview(s(R.string.st_loading), PV_HINT, false);
        } else {
            setPreview(s(R.string.st_ready), PV_HINT, false);
        }
        updateMicViews();
    }

    @Override public void onModelState(String id) { refreshStatus(); }

    /** Mic FAB (expanded) and mic pill (collapsed): primary when ready, error-red + level meter while listening,
     *  tertiary with a hint when it can't be used yet (model / permission). */
    private void updateMicViews() {
        if (cMic == null) return;
        ModelStore store = ModelStore.get(this);
        String model = prefs.model();
        boolean usable = store.isReady(model) && micAllowed();
        boolean active = state != ST_IDLE;
        int bg, fg;
        String lbl = "";
        if (active) {
            bg = c(R.attr.colorError); fg = c(R.attr.colorOnError);
            lbl = state == ST_LISTENING ? s(R.string.st_listening) : "…";
        } else if (!usable) {
            bg = c(R.attr.colorTertiaryContainer); fg = c(R.attr.colorOnTertiaryContainer);
            if (!store.isReady(model)) {
                ModelStore.State st = store.state(model);
                lbl = (st.status == ModelStore.DOWNLOADING || st.status == ModelStore.INSTALLING)
                        ? s(R.string.pill_downloading, Ui.num(tc, st.total > 0 ? (int) (100 * st.done / st.total) : 0))
                        : s(R.string.pill_download);
            } else lbl = s(R.string.pill_need_mic);
        } else {
            bg = c(R.attr.colorPrimary); fg = c(R.attr.colorOnPrimary);
        }
        // collapsed pill
        cMic.setCardBackgroundColor(bg);
        cMic.setRippleColor(Ui.csl((fg & 0x00FFFFFF) | 0x33000000));
        cMicIcon.setImageResource(active ? R.drawable.ms_stop : R.drawable.ms_mic);
        cMicIcon.setColorFilter(fg);
        cMicLabel.setTextColor(fg);
        cMicLabel.setText(lbl);
        cMicLabel.setVisibility(lbl.isEmpty() ? View.GONE : View.VISIBLE);
        cLevels.setColor(fg);
        cLevels.setVisibility(state == ST_LISTENING ? View.VISIBLE : View.GONE);
        cLevels.setActive(state == ST_LISTENING && collapsed);
        cMic.setAlpha(state == ST_FINISHING ? 0.7f : 1f);
        cMic.setContentDescription(s(active ? R.string.kb_stop_desc : R.string.kb_mic_desc));

        // expanded FAB
        if (mic != null) {
            int fbg = active ? bg : usable ? c(R.attr.colorPrimary) : c(R.attr.colorSurfaceContainerHighest);
            int ffg = active ? fg : usable ? c(R.attr.colorOnPrimary) : c(R.attr.colorOnSurfaceVariant);
            mic.setBackgroundTintList(Ui.csl(fbg));
            mic.setImageTintList(Ui.csl(ffg));
            mic.setRippleColor(Ui.csl((ffg & 0x00FFFFFF) | 0x33000000));
            mic.setImageResource(active ? R.drawable.ms_stop : R.drawable.ms_mic);
            mic.setAlpha(state == ST_FINISHING ? 0.6f : 1f);
            mic.setContentDescription(s(active ? R.string.kb_stop_desc : R.string.kb_mic_desc));
            morphMic(active ? 48 : 28);
            levels.setVisibility(state == ST_LISTENING ? View.VISIBLE : View.GONE);
            levels.setActive(state == ST_LISTENING && !collapsed);
        }
        if (state == ST_LISTENING) startBreath(); else stopBreath();
    }

    /** Large FAB shape: rounded square when idle, circle while listening (M3 shape morph). */
    private void morphMic(float targetDp) {
        final float to = dp(targetDp);
        if (micCorner < 0) { micCorner = to; setMicCorner(to); return; }
        if (Math.abs(micCorner - to) < 0.5f) return;
        if (shapeAnim != null) shapeAnim.cancel();
        shapeAnim = ValueAnimator.ofFloat(micCorner, to);
        shapeAnim.setDuration(220);
        shapeAnim.addUpdateListener(new ValueAnimator.AnimatorUpdateListener() { public void onAnimationUpdate(ValueAnimator a) {
            micCorner = (Float) a.getAnimatedValue();
            setMicCorner(micCorner);
        }});
        shapeAnim.start();
    }

    private void setMicCorner(float px) {
        if (mic != null) mic.setShapeAppearanceModel(ShapeAppearanceModel.builder().setAllCornerSizes(px).build());
    }

    /** Halo rings around the FAB: a slow breath plus the live mic level. */
    private void startBreath() {
        if (breath != null) return;
        breath = ValueAnimator.ofFloat(0f, 1f);
        breath.setDuration(900);
        breath.setRepeatMode(ValueAnimator.REVERSE);
        breath.setRepeatCount(ValueAnimator.INFINITE);
        breath.addUpdateListener(new ValueAnimator.AnimatorUpdateListener() { public void onAnimationUpdate(ValueAnimator a) {
            breathV = (Float) a.getAnimatedValue();
            drawHalo();
        }});
        breath.start();
    }

    private void stopBreath() {
        if (breath != null) { breath.cancel(); breath = null; }
        level = 0; breathV = 0;
        if (halo1 != null) {
            halo1.setAlpha(0f); halo2.setAlpha(0f);
            halo1.setScaleX(1f); halo1.setScaleY(1f); halo2.setScaleX(1f); halo2.setScaleY(1f);
        }
    }

    private void drawHalo() {
        if (halo1 == null || collapsed) return;
        float l = Math.min(1f, level * 1.6f);
        float s1 = 0.92f + 0.04f * breathV + 0.10f * l, s2 = 0.88f + 0.05f * breathV + 0.14f * l;
        halo1.setScaleX(s1); halo1.setScaleY(s1); halo1.setAlpha(0.22f + 0.30f * l);
        halo2.setScaleX(s2); halo2.setScaleY(s2); halo2.setAlpha(0.10f + 0.18f * l);
    }

    private void setState(int s) {
        state = s;
        if (s == ST_LISTENING) liveDone = "";
        refreshStatus();
    }

    private void toggleMic() {
        if (state == ST_LISTENING) { afterStop = null; stopListening(); return; }
        if (state == ST_FINISHING) return;
        String model = prefs.model();
        if (!ModelStore.get(this).isReady(model) || !micAllowed()) { openApp(); return; }
        InputConnection ic = getCurrentInputConnection();
        if (ic == null) return;
        composing = false;
        prefix = null;
        curLang = "";
        setState(ST_LISTENING);
        engine.start(model, prefs.lang(), prefs.lowCpu(), this);
    }

    private void stopListening() {
        if (state != ST_LISTENING) return;
        setState(ST_FINISHING);
        engine.stop();
    }

    @Override public void onLevel(float lv) {
        if (state != ST_LISTENING) return;
        level = level * 0.5f + lv * 0.5f;
        if (levels != null) levels.setLevel(lv * 1.6f);
        if (cLevels != null) cLevels.setLevel(lv * 1.6f);
        drawHalo();
    }

    @Override public void onStopped(String error) {
        InputConnection ic = getCurrentInputConnection();
        if (composing && ic != null) ic.finishComposingText();
        composing = false;
        prefix = null;
        boolean wasActive = state != ST_IDLE;
        setState(ST_IDLE);
        if (error != null && status != null) {
            if (error.equals("model-missing") || error.equals("model-corrupt")) {
                setPreview(s(error.equals("model-corrupt") ? R.string.st_model_corrupt : R.string.st_no_model), PV_ACTION, true);
            } else if (error.equals("mic-permission")) {
                setPreview(s(R.string.st_need_mic), PV_ACTION, true);
            } else {
                setPreview(s(R.string.st_mic_busy), PV_ERROR, false);
            }
        }
        Runnable a = afterStop;
        afterStop = null;
        if (a != null && wasActive) a.run();
    }

    // ---------------------------------------------------------------- recognized text

    @Override public void onEvents(String json) {
        InputConnection ic = getCurrentInputConnection();
        if (ic == null) return;
        try {
            JSONArray arr = new JSONArray(json);
            ic.beginBatchEdit();
            for (int i = 0; i < arr.length(); i++) {
                JSONObject ev = arr.getJSONObject(i);
                String type = ev.optString("type");
                if (type.equals("commit")) {
                    String text = edit(words(ev.optJSONArray("words")));
                    if (text.isEmpty()) {
                        if (composing) ic.setComposingText("", 1);
                    } else {
                        String full = prefixFor(ic) + text;
                        if (prefs.editor() && Virastar.persian(text)) {
                            // join «می» + verb / word + «ها» split across two commits
                            if (composing) { ic.setComposingText("", 1); composing = false; }
                            String[] j = Virastar.joint(ic.getTextBeforeCursor(24, 0), full);
                            if (j != null) {
                                int del = Integer.parseInt(j[0]);
                                if (del > 0) ic.deleteSurroundingText(del, 0);
                                full = j[1];
                            }
                        }
                        ic.commitText(full, 1);
                        noteRecognized(text);
                        liveDone = join(liveDone, text);
                        showLive(liveDone);
                    }
                    composing = false;
                    prefix = null;
                } else if (type.equals("partial")) {
                    String open = words(ev.optJSONArray("open"));
                    String tail = words(ev.optJSONArray("tail"));
                    String text = edit(open.isEmpty() ? tail : tail.isEmpty() ? open : open + sep() + tail);
                    if (text.isEmpty()) {
                        if (composing) { ic.setComposingText("", 1); composing = false; prefix = null; }
                    } else {
                        ic.setComposingText(prefixFor(ic) + text, 1);
                        composing = true;
                        noteRecognized(text);
                        showLive(join(liveDone, text));
                    }
                } else if (type.equals("language")) {
                    curLang = ev.optString("lang");
                    refreshStatus();
                    updatePunctRow();
                }
            }
            ic.endBatchEdit();
        } catch (Exception ignored) {
        }
    }

    /** Space in front of the new text when the field does not already end with whitespace (decided once). */
    private String prefixFor(InputConnection ic) {
        if (prefix == null) {
            if (composing) return "";
            CharSequence b = ic.getTextBeforeCursor(1, 0);
            prefix = (b != null && b.length() > 0 && !Character.isWhitespace(b.charAt(0))) ? " " : "";
        }
        return prefix;
    }

    /** Persian editor on recognized text (Settings → Persian editor, on by default). */
    private String edit(String t) { return prefs.editor() ? Virastar.clean(t) : t; }

    private String sep() { return "zh".equals(prefs.model()) ? "" : " "; }

    private String words(JSONArray w) {
        if (w == null) return "";
        boolean punct = prefs.punctuation();
        StringBuilder sb = new StringBuilder();
        for (int i = 0; i < w.length(); i++) {
            JSONObject o = w.optJSONObject(i);
            if (o == null) continue;
            String t = o.optString("text").trim();
            if (!punct) t = stripPunct(t);
            if (t.isEmpty()) continue;
            if (sb.length() > 0) sb.append(sep());
            sb.append(t);
        }
        return sb.toString();
    }

    private static String stripPunct(String t) {
        StringBuilder sb = new StringBuilder(t.length());
        for (int i = 0; i < t.length(); i++) {
            char ch = t.charAt(i);
            if (".,!?;:،؛؟…。？！，".indexOf(ch) >= 0) continue;
            sb.append(ch);
        }
        return sb.toString();
    }
}
