package com.sivr.goya;

import android.Manifest;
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

/** Setup screen (Material 3, Persian, RTL): download the model, grant the mic, enable + pick the keyboard, test,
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
            if (ch instanceof TextView) ((TextView) ch).setTypeface(Ui.font(this, "گویا".contentEquals(((TextView) ch).getText())));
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

        sModel = step(steps, 1, R.drawable.ms_download, "دانلود موتور گفتار", "", "دانلود",
            new View.OnClickListener() { public void onClick(View v) { onModelButton(); } });
        sMic = step(steps, 2, R.drawable.ms_mic, "اجازه میکروفون",
            "صدا فقط روی همین گوشی پردازش می‌شود و جایی فرستاده نمی‌شود.", "اجازه دادن",
            new View.OnClickListener() { public void onClick(View v) { askMic(); } });
        sEnable = step(steps, 3, R.drawable.ms_keyboard, "فعال کردن کیبورد",
            "در تنظیمات اندروید، «گویا» را در فهرست کیبوردها روشن کنید. هشدار عمومی اندروید درباره‌ی کیبوردها را می‌توانید تأیید کنید؛ گویا هیچ متنی را ذخیره یا ارسال نمی‌کند.",
            "باز کردن تنظیمات کیبورد", new View.OnClickListener() { public void onClick(View v) {
                startActivity(new Intent(Settings.ACTION_INPUT_METHOD_SETTINGS));
            }});
        sPick = step(steps, 4, R.drawable.ms_swap_horiz, "انتخاب گویا به‌عنوان کیبورد",
            "برای برگشتن به کیبورد قبلی، دکمه‌ی کره (🌐) روی گویا را بزنید؛ نگه‌داشتن آن فهرست کیبوردها را باز می‌کند.",
            "انتخاب کیبورد", new View.OnClickListener() { public void onClick(View v) {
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
        toggle(sl, "نشانه‌گذاری خودکار", "نقطه، ویرگول و علامت سؤال را خودش بگذارد", prefs.punctuation(),
            new CompoundButton.OnCheckedChangeListener() { public void onCheckedChanged(CompoundButton b, boolean v) { prefs.setPunctuation(v); } });
        toggle(sl, "لرزش هنگام لمس", "بازخورد لمسی برای دکمه‌ها", prefs.haptic(),
            new CompoundButton.OnCheckedChangeListener() { public void onCheckedChanged(CompoundButton b, boolean v) { prefs.setHaptic(v); } });
        toggle(sl, "حالت کم‌مصرف", "برای گوشی‌های ضعیف‌تر: مصرف پردازنده کمتر، متن زنده کمی کم‌دقت‌تر", prefs.lowCpu(),
            new CompoundButton.OnCheckedChangeListener() { public void onCheckedChanged(CompoundButton b, boolean v) { prefs.setLowCpu(v); } });

        TextView about = findViewById(R.id.about);
        about.setText("گویا " + Ui.faDigits(versionName()) + " · موتور تشخیص گفتار: tinyasr (متن‌باز، GPL-3.0)\nمدل یک بار دانلود می‌شود و با به‌روزرسانی برنامه دوباره دانلود نمی‌شود.");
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
        s.num.setText("مرحله‌ی " + Ui.faDigits(String.valueOf(n)));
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
        String n = s.num.getText().toString().replace(" · انجام شد", "");
        s.num.setText(done ? n + " · انجام شد" : n);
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
        sModel.body.setText(ready ? "مدل «" + e.title + "» روی گوشی است. با به‌روزرسانی برنامه پاک نمی‌شود."
                : "مدل «" + e.title + "» — حدود " + Ui.mb(size) + ". فقط یک بار دانلود می‌شود و با به‌روزرسانی برنامه پاک نمی‌شود.");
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
            sModel.progressText.setText(s.status == ModelStore.INSTALLING ? "در حال بررسی و نصب…"
                    : Ui.mb(s.done) + " از " + Ui.mb(s.total) + " (" + Ui.faDigits(String.valueOf(per / 10)) + "٪)");
            sModel.button.setText("توقف");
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
                sModel.progressText.setText("خطا: " + s.error + " — اتصال را بررسی کنید و دوباره بزنید.");
                sModel.progressText.setTextColor(c(R.attr.colorError));
            } else {
                sModel.progressText.setText(part > 0 ? "دانلود نیمه‌کاره: ادامه از " + Ui.mb(part) : "");
                sModel.progressText.setVisibility(part > 0 ? View.VISIBLE : View.GONE);
            }
            sModel.button.setText(blocked ? "در انتظار دانلود دیگر…" : part > 0 ? "ادامه‌ی دانلود" : s.status == ModelStore.ERROR ? "تلاش دوباره" : "دانلود");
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
        heroSub.setText(doneCount == 4 ? "همه چیز آماده است. در هر برنامه‌ای کیبورد گویا را باز کنید و میکروفون را بزنید."
                : "صدا فقط روی همین گوشی پردازش می‌شود. " + Ui.faDigits(String.valueOf(doneCount)) + " از ۴ مرحله‌ی راه‌اندازی انجام شده.");
        setupTitle.setText(doneCount == 4 ? "راه‌اندازی · کامل" : "راه‌اندازی");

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
            dialog().setTitle("اجازه‌ی میکروفون")
                .setMessage("اجازه‌ی میکروفون رد شده است. در صفحه‌ی تنظیمات برنامه، بخش «مجوزها»، میکروفون را روشن کنید.")
                .setPositiveButton("باز کردن تنظیمات", new DialogInterface.OnClickListener() { public void onClick(DialogInterface d, int w) {
                    startActivity(new Intent(Settings.ACTION_APPLICATION_DETAILS_SETTINGS, Uri.parse("package:" + getPackageName())));
                }})
                .setNegativeButton("بعداً", null).show();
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
            t.setText(e.title);
            TextView sub = row.findViewById(R.id.model_sub);
            sub.setText((inst ? "دانلود شده" : Ui.mb(e.gzSize)) + (e.id.equals(ModelCatalog.DEFAULT_MODEL) ? " · پیش‌فرض" : ""));
            if (inst) sub.setTextColor(c(R.attr.colorPrimary));
            ImageView done = row.findViewById(R.id.model_done);
            done.setColorFilter(c(R.attr.colorPrimary));
            done.setVisibility(inst ? View.VISIBLE : View.GONE);
            row.setContentDescription(e.title + (isSel ? "، انتخاب شده" : ""));
            row.setOnClickListener(new View.OnClickListener() { public void onClick(View v) {
                if (store.isBusy()) return;
                prefs.setModel(e.id);
                prefs.setLang("");
                refresh();
            }});
            row.setOnLongClickListener(new View.OnLongClickListener() { public boolean onLongClick(View v) {
                if (!store.isInstalled(e) && store.partialBytes(e.id) == 0) return false;
                dialog().setTitle("حذف مدل")
                    .setMessage("مدل «" + e.title + "» از گوشی حذف شود؟")
                    .setPositiveButton("حذف", new DialogInterface.OnClickListener() { public void onClick(DialogInterface d, int w) {
                        if (e.id.equals(prefs.model())) com.sivr.goya.engine.Engine.get(MainActivity.this).release();
                        store.delete(e.id);
                        refresh();
                    }})
                    .setNegativeButton("انصراف", null).show();
                return true;
            }});
            Ui.applyFont(row);
            modelList.addView(row);
        }
    }
}
