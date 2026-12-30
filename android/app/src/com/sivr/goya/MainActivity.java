package com.sivr.goya;

import android.Manifest;
import android.content.Context;
import android.content.DialogInterface;
import android.content.Intent;
import android.content.pm.PackageManager;
import android.net.Uri;
import android.os.Bundle;
import android.provider.Settings;
import android.view.LayoutInflater;
import android.view.View;
import android.view.ViewGroup;
import android.view.inputmethod.InputMethodInfo;
import android.view.inputmethod.InputMethodManager;
import android.widget.CompoundButton;
import android.widget.FrameLayout;
import android.widget.ImageView;
import android.widget.LinearLayout;
import android.widget.TextView;

import androidx.appcompat.app.AppCompatActivity;
import androidx.core.content.ContextCompat;

import com.google.android.material.button.MaterialButton;
import com.google.android.material.button.MaterialButtonToggleGroup;
import com.google.android.material.card.MaterialCardView;
import com.google.android.material.color.DynamicColors;
import com.google.android.material.dialog.MaterialAlertDialogBuilder;
import com.google.android.material.materialswitch.MaterialSwitch;
import com.google.android.material.progressindicator.LinearProgressIndicator;
import com.google.android.material.radiobutton.MaterialRadioButton;
import com.sivr.goya.engine.ModelCatalog;
import com.sivr.goya.engine.ModelStore;

/** Setup screen (Material 3; Persian RTL or English LTR, per the app-language setting): download the model, grant the mic, enable + pick the keyboard, test,
 *  settings. */
public class MainActivity extends AppCompatActivity implements ModelStore.Listener {
    private static final int REQ_MIC = 1;
    private Prefs prefs;
    private ModelStore store;

    /** One setup step card. */
    private static final class Step {
        MaterialCardView card; FrameLayout avatar; ImageView icon; TextView num, title, body, progressText;
        LinearProgressIndicator progress; MaterialButton button; int iconRes; boolean done = false, init = false;
    }
    private Step sModel, sMic, sEnable, sPick;
    private TextView heroSub, setupTitle;
    private LinearLayout modelList;
    private String listSig;

    /** UI language chosen in the app (System / فارسی / English), applied before any resource is read. */
    @Override protected void attachBaseContext(Context base) { super.attachBaseContext(Lang.wrap(base)); }

    @Override protected void onCreate(Bundle b) {
        DynamicColors.applyToActivityIfAvailable(this);
        super.onCreate(b);
        prefs = new Prefs(this);
        store = ModelStore.get(this);
        setContentView(R.layout.activity_main);
        build();
        Ui.applyFont(findViewById(android.R.id.content));
        // toolbar: bold title, regular subtitle
        ViewGroup tb = findViewById(R.id.toolbar);
        for (int i = 0; i < tb.getChildCount(); i++) {
            View ch = tb.getChildAt(i);
            if (ch instanceof TextView) ((TextView) ch).setTypeface(Ui.font(this, getString(R.string.app_name).contentEquals(((TextView) ch).getText())));
        }
    }

    @Override protected void onResume() {
        super.onResume();
        store.addListener(this);
        refresh();
    }

    @Override protected void onPause() {
        store.removeListener(this);
        super.onPause();
    }

    @Override public void onWindowFocusChanged(boolean hasFocus) {
        super.onWindowFocusChanged(hasFocus);
        if (hasFocus) refresh();   // the keyboard picker dialog closed
    }

    @Override public void onModelState(String id) { refresh(); }

    // ---------------------------------------------------------------- layout

    private int c(int attr) { return Ui.color(this, attr); }

    private void build() {
        heroSub = findViewById(R.id.hero_sub);
        setupTitle = findViewById(R.id.setup_title);
        findViewById(R.id.hero_icon_bg).setBackground(Ui.circle(c(R.attr.colorPrimary)));
        LinearLayout steps = findViewById(R.id.steps);

        sModel = step(steps, 1, R.drawable.ms_download, getString(R.string.step_model_title), "", getString(R.string.step_model_button),
            new View.OnClickListener() { public void onClick(View v) { onModelButton(); } });
        sMic = step(steps, 2, R.drawable.ms_mic, getString(R.string.step_mic_title),
            getString(R.string.step_mic_body), getString(R.string.step_mic_button),
            new View.OnClickListener() { public void onClick(View v) { askMic(); } });
        sEnable = step(steps, 3, R.drawable.ms_keyboard, getString(R.string.step_enable_title),
            getString(R.string.step_enable_body), getString(R.string.step_enable_button), new View.OnClickListener() { public void onClick(View v) {
                startActivity(new Intent(Settings.ACTION_INPUT_METHOD_SETTINGS));
            }});
        sPick = step(steps, 4, R.drawable.ms_swap_horiz, getString(R.string.step_pick_title),
            getString(R.string.step_pick_body), getString(R.string.step_pick_button), new View.OnClickListener() { public void onClick(View v) {
                InputMethodManager imm = (InputMethodManager) getSystemService(INPUT_METHOD_SERVICE);
                if (imm != null) imm.showInputMethodPicker();
            }});

        modelList = findViewById(R.id.model_list);

        // keyboard settings
        LinearLayout sl = findViewById(R.id.settings_list);
        MaterialButtonToggleGroup g = findViewById(R.id.mode_group);
        String d = prefs.kbDefault();
        g.check("expanded".equals(d) ? R.id.mode_expanded : "collapsed".equals(d) ? R.id.mode_collapsed : R.id.mode_last);
        g.addOnButtonCheckedListener(new MaterialButtonToggleGroup.OnButtonCheckedListener() {
            public void onButtonChecked(MaterialButtonToggleGroup group, int id, boolean checked) {
                if (!checked) return;
                String m = id == R.id.mode_expanded ? "expanded" : id == R.id.mode_collapsed ? "collapsed" : "last";
                prefs.setKbDefault(m);
                if (!"last".equals(m)) prefs.setKbMode(m);
            }});
        toggle(sl, getString(R.string.opt_punct_title), getString(R.string.opt_punct_sub), prefs.punctuation(),
            new CompoundButton.OnCheckedChangeListener() { public void onCheckedChanged(CompoundButton b, boolean v) { prefs.setPunctuation(v); } });
        toggle(sl, getString(R.string.opt_editor_title), getString(R.string.opt_editor_sub), prefs.editor(),
            new CompoundButton.OnCheckedChangeListener() { public void onCheckedChanged(CompoundButton b, boolean v) { prefs.setEditor(v); } });
        toggle(sl, getString(R.string.opt_haptic_title), getString(R.string.opt_haptic_sub), prefs.haptic(),
            new CompoundButton.OnCheckedChangeListener() { public void onCheckedChanged(CompoundButton b, boolean v) { prefs.setHaptic(v); } });
        toggle(sl, getString(R.string.opt_lowcpu_title), getString(R.string.opt_lowcpu_sub), prefs.lowCpu(),
            new CompoundButton.OnCheckedChangeListener() { public void onCheckedChanged(CompoundButton b, boolean v) { prefs.setLowCpu(v); } });

        // app language: System / فارسی / English (applies to this screen and the keyboard)
        MaterialButtonToggleGroup lg = findViewById(R.id.lang_group);
        String ul = prefs.uiLang();
        for (int id : new int[]{R.id.lang_system, R.id.lang_fa, R.id.lang_en}) findViewById(id).setSaveEnabled(false);
        lg.setSaveEnabled(false);
        lg.check("fa".equals(ul) ? R.id.lang_fa : "en".equals(ul) ? R.id.lang_en : R.id.lang_system);
        lg.addOnButtonCheckedListener(new MaterialButtonToggleGroup.OnButtonCheckedListener() {
            public void onButtonChecked(MaterialButtonToggleGroup group, int id, boolean checked) {
                if (!checked) return;
                String l = id == R.id.lang_fa ? "fa" : id == R.id.lang_en ? "en" : "";
                if (l.equals(prefs.uiLang())) return;
                String before = Lang.tag(MainActivity.this);
                prefs.setUiLang(l);
                if (!before.equals(Lang.tag(MainActivity.this))) recreate();
            }});

        TextView about = findViewById(R.id.about);
        about.setText(getString(R.string.about, Ui.num(this, versionName())));
        about.setOnClickListener(new View.OnClickListener() { public void onClick(View v) {
            try { startActivity(new Intent(Intent.ACTION_VIEW, Uri.parse("https://github.com/dkaraush/tinyasr"))); } catch (Exception ignored) {}
        }});
    }

    private String versionName() {
        try { return getPackageManager().getPackageInfo(getPackageName(), 0).versionName; } catch (Exception e) { return ""; }
    }

    private Step step(LinearLayout parent, int n, int icon, String title, String body, String button, View.OnClickListener l) {
        Step s = new Step();
        s.card = (MaterialCardView) LayoutInflater.from(this).inflate(R.layout.item_step, parent, false);
        parent.addView(s.card);
        s.avatar = s.card.findViewById(R.id.step_avatar);
        s.icon = s.card.findViewById(R.id.step_icon);
        s.num = s.card.findViewById(R.id.step_num);
        s.title = s.card.findViewById(R.id.step_title);
        s.body = s.card.findViewById(R.id.step_body);
        s.progress = s.card.findViewById(R.id.step_progress);
        s.progressText = s.card.findViewById(R.id.step_progress_text);
        s.button = s.card.findViewById(R.id.step_button);
        s.iconRes = icon;
        s.title.setText(title);
        s.body.setText(body);
        s.body.setVisibility(body.isEmpty() ? View.GONE : View.VISIBLE);
        s.num.setText(getString(R.string.step_n, Ui.num(this, n)));
        s.num.setTag(s.num.getText().toString());
        s.button.setText(button);
        s.button.setOnClickListener(l);
        setDone(s, false);
        return s;
    }

    /** Done: check icon on a primary circle, "انجام شد", quieter card. Pending: icon on secondaryContainer. */
    private void setDone(Step s, boolean done) {
        if (s.init && s.done == done) return;
        s.init = true;
        s.done = done;
        s.avatar.setBackground(Ui.circle(c(done ? R.attr.colorPrimary : R.attr.colorSecondaryContainer)));
        s.icon.setImageResource(done ? R.drawable.ms_check : s.iconRes);
        s.icon.setColorFilter(c(done ? R.attr.colorOnPrimary : R.attr.colorOnSecondaryContainer));
        String n = (String) s.num.getTag();
        s.num.setText(done ? getString(R.string.step_done_suffix, n) : n);
        s.num.setTextColor(c(done ? R.attr.colorPrimary : R.attr.colorOnSurfaceVariant));
        s.card.setCardBackgroundColor(c(done ? R.attr.colorSurfaceContainerLow : R.attr.colorSurface));
        s.card.setStrokeColor(c(done ? R.attr.colorSurfaceContainerLow : R.attr.colorOutlineVariant));
    }

    private void toggle(LinearLayout parent, String title, String sub, boolean on, CompoundButton.OnCheckedChangeListener l) {
        View row = LayoutInflater.from(this).inflate(R.layout.item_switch, parent, false);
        ((TextView) row.findViewById(R.id.sw_title)).setText(title);
        ((TextView) row.findViewById(R.id.sw_sub)).setText(sub);
        final MaterialSwitch sw = row.findViewById(R.id.sw);
        sw.setSaveEnabled(false);   // the three rows share one view id: never restore one row's state into another
        sw.setChecked(on);
        sw.setOnCheckedChangeListener(l);
        row.setOnClickListener(new View.OnClickListener() { public void onClick(View v) { sw.toggle(); } });
        parent.addView(row);
    }

    // ---------------------------------------------------------------- state

    private boolean micGranted() { return checkSelfPermission(Manifest.permission.RECORD_AUDIO) == PackageManager.PERMISSION_GRANTED; }

    private boolean imeEnabled() {
        InputMethodManager imm = (InputMethodManager) getSystemService(INPUT_METHOD_SERVICE);
        if (imm == null) return false;
        for (InputMethodInfo i : imm.getEnabledInputMethodList()) if (i.getPackageName().equals(getPackageName())) return true;
        return false;
    }

    private boolean imeCurrent() {
        String cur = Settings.Secure.getString(getContentResolver(), Settings.Secure.DEFAULT_INPUT_METHOD);
        return cur != null && cur.startsWith(getPackageName() + "/");
    }

    private void refresh() {
        if (sModel == null) return;
        String id = prefs.model();
        ModelCatalog.Entry e = ModelCatalog.find(id);
        if (e == null) { prefs.setModel(ModelCatalog.DEFAULT_MODEL); id = ModelCatalog.DEFAULT_MODEL; e = ModelCatalog.find(id); }
        ModelStore.State s = store.state(id);
        boolean ready = s.status == ModelStore.READY;
        boolean busy = s.status == ModelStore.DOWNLOADING || s.status == ModelStore.INSTALLING;
        String otherBusy = store.activeId();
        boolean blocked = otherBusy != null && !otherBusy.equals(id);
        long size = e.gzSize + (store.isInstalled(ModelCatalog.VAD) ? 0 : ModelCatalog.VAD.gzSize);
        String title = Prefs.modelTitle(this, e);
        sModel.body.setText(ready ? getString(R.string.model_ready, title) : getString(R.string.model_need, title, Ui.mb(this, size)));
        sModel.body.setVisibility(View.VISIBLE);
        setDone(sModel, ready);
        sModel.progress.setVisibility(ready ? View.GONE : View.VISIBLE);
        sModel.progressText.setVisibility(ready ? View.GONE : View.VISIBLE);
        sModel.progressText.setTextColor(c(R.attr.colorOnSurfaceVariant));
        if (busy) {
            int per = s.total > 0 ? (int) (1000 * s.done / s.total) : 0;
            if (s.status == ModelStore.INSTALLING || s.total <= 0) {
                if (!sModel.progress.isIndeterminate()) { sModel.progress.setVisibility(View.INVISIBLE); sModel.progress.setIndeterminate(true); sModel.progress.setVisibility(View.VISIBLE); }
            } else {
                if (sModel.progress.isIndeterminate()) { sModel.progress.setVisibility(View.INVISIBLE); sModel.progress.setIndeterminate(false); sModel.progress.setVisibility(View.VISIBLE); }
                sModel.progress.setProgressCompat(per, true);
            }
            sModel.progressText.setText(s.status == ModelStore.INSTALLING ? getString(R.string.installing)
                    : getString(R.string.progress_of, Ui.mb(this, s.done), Ui.mb(this, s.total), Ui.num(this, per / 10)));
            sModel.button.setText(R.string.stop);
            styleButton(sModel.button, false);
            sModel.button.setVisibility(View.VISIBLE);
            sModel.button.setEnabled(true);
        } else if (ready) {
            sModel.button.setVisibility(View.GONE);
        } else {
            if (sModel.progress.isIndeterminate()) { sModel.progress.setVisibility(View.INVISIBLE); sModel.progress.setIndeterminate(false); sModel.progress.setVisibility(View.VISIBLE); }
            long part = store.partialBytes(id);
            sModel.progress.setProgressCompat(part > 0 ? (int) (1000 * part / e.gzSize) : 0, false);
            if (s.status == ModelStore.ERROR) {
                sModel.progressText.setText(getString(R.string.download_error, s.error));
                sModel.progressText.setTextColor(c(R.attr.colorError));
            } else {
                sModel.progressText.setText(part > 0 ? getString(R.string.partial_resume, Ui.mb(this, part)) : "");
                sModel.progressText.setVisibility(part > 0 ? View.VISIBLE : View.GONE);
            }
            sModel.button.setText(blocked ? R.string.waiting_other : part > 0 ? R.string.resume_download
                    : s.status == ModelStore.ERROR ? R.string.retry : R.string.step_model_button);
            styleButton(sModel.button, true);
            sModel.button.setEnabled(!blocked);
            sModel.button.setVisibility(View.VISIBLE);
        }

        boolean mic = micGranted();
        setDone(sMic, mic);
        sMic.button.setVisibility(mic ? View.GONE : View.VISIBLE);
        boolean en = imeEnabled();
        setDone(sEnable, en);
        sEnable.button.setVisibility(en ? View.GONE : View.VISIBLE);
        boolean cur = imeCurrent();
        setDone(sPick, cur);
        sPick.button.setVisibility(cur ? View.GONE : View.VISIBLE);
        sPick.button.setEnabled(en);

        int doneCount = (ready ? 1 : 0) + (mic ? 1 : 0) + (en ? 1 : 0) + (cur ? 1 : 0);
        heroSub.setText(doneCount == 4 ? getString(R.string.hero_all_done) : getString(R.string.hero_progress, Ui.num(this, doneCount)));
        setupTitle.setText(doneCount == 4 ? R.string.setup_done : R.string.setup);

        StringBuilder sig = new StringBuilder(id).append(store.isBusy());
        for (ModelCatalog.Entry m : ModelCatalog.MODELS) sig.append(store.isInstalled(m) ? '1' : '0');
        if (!sig.toString().equals(listSig)) { listSig = sig.toString(); buildModelList(); }
    }

    /** Filled for the main call to action, tonal for "stop". */
    private void styleButton(MaterialButton b, boolean filled) {
        b.setBackgroundTintList(Ui.csl(c(filled ? R.attr.colorPrimary : R.attr.colorSecondaryContainer)));
        b.setTextColor(c(filled ? R.attr.colorOnPrimary : R.attr.colorOnSecondaryContainer));
    }

    private void onModelButton() {
        String id = prefs.model();
        ModelStore.State s = store.state(id);
        if (s.status == ModelStore.DOWNLOADING || s.status == ModelStore.INSTALLING) store.cancel();
        else if (!store.isBusy()) store.download(id);
        refresh();
    }

    private void askMic() {
        if (shouldShowRequestPermissionRationale(Manifest.permission.RECORD_AUDIO) || !micGranted()) {
            requestPermissions(new String[]{Manifest.permission.RECORD_AUDIO}, REQ_MIC);
        }
    }

    @Override public void onRequestPermissionsResult(int code, String[] perms, int[] res) {
        super.onRequestPermissionsResult(code, perms, res);
        if (code == REQ_MIC && !micGranted() && !shouldShowRequestPermissionRationale(Manifest.permission.RECORD_AUDIO)) {
            // "don't ask again": send the user to the app's settings page
            dialog().setTitle(R.string.mic_dialog_title)
                .setMessage(R.string.mic_dialog_msg)
                .setPositiveButton(R.string.open_settings, new DialogInterface.OnClickListener() { public void onClick(DialogInterface d, int w) {
                    startActivity(new Intent(Settings.ACTION_APPLICATION_DETAILS_SETTINGS, Uri.parse("package:" + getPackageName())));
                }})
                .setNegativeButton(R.string.later, null).show();
        }
        refresh();
    }

    private MaterialAlertDialogBuilder dialog() { return new MaterialAlertDialogBuilder(this); }

    private void buildModelList() {
        modelList.removeAllViews();
        String sel = prefs.model();
        LayoutInflater li = LayoutInflater.from(this);
        for (final ModelCatalog.Entry e : ModelCatalog.MODELS) {
            View row = li.inflate(R.layout.item_model, modelList, false);
            boolean isSel = e.id.equals(sel);
            boolean inst = store.isInstalled(e);
            MaterialRadioButton rb = row.findViewById(R.id.model_radio);
            rb.setSaveEnabled(false);
            rb.setChecked(isSel);
            TextView t = row.findViewById(R.id.model_title);
            final String title = Prefs.modelTitle(this, e);
            t.setText(title);
            TextView sub = row.findViewById(R.id.model_sub);
            sub.setText((inst ? getString(R.string.model_downloaded) : Ui.mb(this, e.gzSize))
                    + (e.id.equals(ModelCatalog.DEFAULT_MODEL) ? getString(R.string.model_default_suffix) : ""));
            if (inst) sub.setTextColor(c(R.attr.colorPrimary));
            ImageView done = row.findViewById(R.id.model_done);
            done.setColorFilter(c(R.attr.colorPrimary));
            done.setVisibility(inst ? View.VISIBLE : View.GONE);
            row.setContentDescription(title + (isSel ? getString(R.string.model_selected_suffix) : ""));
            row.setOnClickListener(new View.OnClickListener() { public void onClick(View v) {
                if (store.isBusy()) return;
                prefs.setModel(e.id);
                prefs.setLang("");
                refresh();
            }});
            row.setOnLongClickListener(new View.OnLongClickListener() { public boolean onLongClick(View v) {
                if (!store.isInstalled(e) && store.partialBytes(e.id) == 0) return false;
                dialog().setTitle(R.string.delete_model_title)
                    .setMessage(getString(R.string.delete_model_msg, title))
                    .setPositiveButton(R.string.delete, new DialogInterface.OnClickListener() { public void onClick(DialogInterface d, int w) {
                        if (e.id.equals(prefs.model())) com.sivr.goya.engine.Engine.get(MainActivity.this).release();
                        store.delete(e.id);
                        refresh();
                    }})
                    .setNegativeButton(R.string.cancel, null).show();
                return true;
            }});
            Ui.applyFont(row);
            modelList.addView(row);
        }
    }
}
