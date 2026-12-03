package com.sivr.goya.engine;

import android.content.Context;
import android.os.Handler;
import android.os.Looper;

import org.json.JSONObject;

import java.io.BufferedInputStream;
import java.io.File;
import java.io.FileInputStream;
import java.io.FileOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.net.HttpURLConnection;
import java.net.URL;
import java.security.MessageDigest;
import java.util.ArrayList;
import java.util.List;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;
import java.util.zip.GZIPInputStream;

/**
 * Model files live in getFilesDir()/models/&lt;id&gt;/ (app data: kept across app updates, removed only on uninstall
 * or "clear data"). Each installed model has manifest.json {id, file, sha256 (of the .gz = required version), size}.
 * A model is ready when its manifest's sha256 equals the catalog's and the unpacked file has the recorded size.
 * Downloads resume with HTTP Range from download.part, are checked against sha256, then gunzipped.
 */
public final class ModelStore {
    public interface Listener { void onModelState(String id); }

    public static final int IDLE = 0, DOWNLOADING = 1, INSTALLING = 2, READY = 3, ERROR = 4;

    public static final class State {
        public int status = IDLE;
        public long done, total;
        public String error;
    }

    private static ModelStore instance;
    public static synchronized ModelStore get(Context c) {
        if (instance == null) instance = new ModelStore(c.getApplicationContext());
        return instance;
    }

    private final File root;
    private final Handler main = new Handler(Looper.getMainLooper());
    private final ExecutorService exec = Executors.newSingleThreadExecutor();
    private final List<Listener> listeners = new ArrayList<>();
    private final java.util.Map<String, State> states = new java.util.HashMap<>();
    private volatile boolean cancel;
    private volatile String active;  // model id being downloaded (incl. its VAD step)

    private ModelStore(Context c) {
        root = new File(c.getFilesDir(), "models");
        root.mkdirs();
    }

    public File dir(String id) { return new File(root, id); }
    public File modelFile(ModelCatalog.Entry e) { return new File(dir(e.id), e.file); }
    public File vadFile() { return modelFile(ModelCatalog.VAD); }

    public synchronized void addListener(Listener l) { if (!listeners.contains(l)) listeners.add(l); }
    public synchronized void removeListener(Listener l) { listeners.remove(l); }

    private void notifyState(final String id) {
        main.post(new Runnable() { public void run() {
            List<Listener> copy;
            synchronized (ModelStore.this) { copy = new ArrayList<>(listeners); }
            for (Listener l : copy) l.onModelState(id);
        }});
    }

    public synchronized State state(String id) {
        State s = states.get(id);
        if (s == null) { s = new State(); states.put(id, s); }
        if (s.status != DOWNLOADING && s.status != INSTALLING) {
            ModelCatalog.Entry e = ModelCatalog.find(id);
            if (e != null && isInstalled(e) && isInstalled(ModelCatalog.VAD)) s.status = READY;
            else if (s.status == READY) s.status = IDLE;
        }
        return s;
    }

    /** True when the model (with the VAD) is installed and matches the version this app build requires. */
    public boolean isReady(String id) {
        ModelCatalog.Entry e = ModelCatalog.find(id);
        return e != null && isInstalled(e) && isInstalled(ModelCatalog.VAD);
    }

    public boolean isInstalled(ModelCatalog.Entry e) {
        try {
            File m = new File(dir(e.id), "manifest.json");
            if (!m.isFile()) return false;
            JSONObject j = new JSONObject(readSmall(m));
            if (!e.sha256.equalsIgnoreCase(j.optString("sha256"))) return false;
            File f = modelFile(e);
            return f.isFile() && f.length() == j.optLong("size", -1);
        } catch (Exception ex) {
            return false;
        }
    }

    /** Partial download bytes on disk (for showing resume progress before starting). */
    public long partialBytes(String id) {
        File p = new File(dir(id), "download.part");
        return p.isFile() ? p.length() : 0;
    }

    public boolean isBusy() { return active != null; }
    public String activeId() { return active; }

    public void cancel() { cancel = true; }

    /** Removes a model (keeps the shared VAD). */
    public void delete(String id) {
        if (id.equals(active)) return;
        deleteTree(dir(id));
        synchronized (this) { states.remove(id); }
        notifyState(id);
    }

    /** Marks a model as broken (e.g. tinyasr refused to load it) so it is downloaded again. */
    public void invalidate(String id) {
        new File(dir(id), "manifest.json").delete();
        notifyState(id);
    }

    public void download(final String id) {
        final ModelCatalog.Entry e = ModelCatalog.find(id);
        if (e == null || active != null) return;
        active = id;
        cancel = false;
        final State s = state(id);
        synchronized (this) { s.status = DOWNLOADING; s.error = null; s.done = 0; s.total = 0; }
        notifyState(id);
        exec.execute(new Runnable() { public void run() {
            try {
                long total = (isInstalled(ModelCatalog.VAD) ? 0 : ModelCatalog.VAD.gzSize) + (isInstalled(e) ? 0 : e.gzSize);
                long base = 0;
                synchronized (ModelStore.this) { s.total = total; }
                if (!isInstalled(ModelCatalog.VAD)) {
                    install(ModelCatalog.VAD, s, base);
                    base += ModelCatalog.VAD.gzSize;
                }
                if (!isInstalled(e)) install(e, s, base);
                synchronized (ModelStore.this) { s.status = READY; s.done = s.total; }
            } catch (Exception ex) {
                synchronized (ModelStore.this) {
                    s.status = cancel ? IDLE : ERROR;
                    s.error = cancel ? null : String.valueOf(ex.getMessage());
                }
            } finally {
                active = null;
                notifyState(id);
            }
        }});
    }

    private void install(ModelCatalog.Entry e, State s, long base) throws Exception {
        File d = dir(e.id);
        d.mkdirs();
        File part = new File(d, "download.part");
        IOException last = null;
        boolean ok = false;
        for (String mirror : ModelCatalog.MIRRORS) {
            if (cancel) throw new IOException("cancelled");
            try {
                fetch(mirror + e.gzName(), part, e.gzSize, s, base);
                ok = true;
                break;
            } catch (IOException ex) {
                last = ex;
            }
        }
        if (!ok) throw last != null ? last : new IOException("download failed");
        synchronized (this) { s.status = INSTALLING; }
        notifyState(e.id);
        String sha = sha256(part);
        if (!sha.equalsIgnoreCase(e.sha256)) {
            part.delete();
            throw new IOException("checksum mismatch, please retry");
        }
        File tmp = new File(d, e.file + ".tmp");
        long size = gunzip(part, tmp);
        File dst = modelFile(e);
        dst.delete();
        if (!tmp.renameTo(dst)) throw new IOException("rename failed");
        JSONObject j = new JSONObject();
        j.put("id", e.id);
        j.put("file", e.file);
        j.put("sha256", e.sha256);
        j.put("size", size);
        j.put("commit", ModelCatalog.COMMIT);
        j.put("tinyasr", 7);
        writeSmall(new File(d, "manifest.json"), j.toString());
        part.delete();
        synchronized (this) { s.status = DOWNLOADING; }
    }

    private void fetch(String url, File part, long expected, State s, long base) throws IOException {
        for (int redirects = 0; redirects < 5; redirects++) {
            long have = part.isFile() ? part.length() : 0;
            if (have > expected) { part.delete(); have = 0; }
            if (have == expected) return;
            HttpURLConnection c = (HttpURLConnection) new URL(url).openConnection();
            c.setConnectTimeout(20000);
            c.setReadTimeout(30000);
            c.setInstanceFollowRedirects(true);
            c.setRequestProperty("User-Agent", "Goya/0.1 (Android)");
            c.setRequestProperty("Accept-Encoding", "identity");
            if (have > 0) c.setRequestProperty("Range", "bytes=" + have + "-");
            int code = c.getResponseCode();
            boolean append;
            if (code == 206) append = true;
            else if (code == 200) { append = false; have = 0; }
            else if (code == 416) { c.disconnect(); part.delete(); continue; }
            else { c.disconnect(); throw new IOException("HTTP " + code); }
            InputStream in = new BufferedInputStream(c.getInputStream(), 65536);
            OutputStream out = new FileOutputStream(part, append);
            byte[] buf = new byte[65536];
            long got = have, lastNote = 0;
            try {
                int n;
                while ((n = in.read(buf)) > 0) {
                    if (cancel) throw new IOException("cancelled");
                    out.write(buf, 0, n);
                    got += n;
                    long now = android.os.SystemClock.uptimeMillis();
                    if (now - lastNote > 150) {
                        lastNote = now;
                        synchronized (this) { s.done = base + got; }
                        notifyState(active);
                    }
                }
            } finally {
                out.close();
                in.close();
                c.disconnect();
            }
            if (part.length() == expected) return;
            if (part.length() > expected) { part.delete(); throw new IOException("file larger than expected"); }
            throw new IOException("connection ended early");
        }
        throw new IOException("too many retries");
    }

    private static String sha256(File f) throws Exception {
        MessageDigest md = MessageDigest.getInstance("SHA-256");
        InputStream in = new FileInputStream(f);
        try {
            byte[] buf = new byte[65536];
            int n;
            while ((n = in.read(buf)) > 0) md.update(buf, 0, n);
        } finally { in.close(); }
        StringBuilder sb = new StringBuilder();
        for (byte b : md.digest()) sb.append(String.format("%02x", b & 0xff));
        return sb.toString();
    }

    private static long gunzip(File src, File dst) throws IOException {
        InputStream in = new GZIPInputStream(new FileInputStream(src), 65536);
        OutputStream out = new FileOutputStream(dst);
        long total = 0;
        try {
            byte[] buf = new byte[65536];
            int n;
            while ((n = in.read(buf)) > 0) { out.write(buf, 0, n); total += n; }
        } finally { in.close(); out.close(); }
        return total;
    }

    private static String readSmall(File f) throws IOException {
        InputStream in = new FileInputStream(f);
        try {
            byte[] b = new byte[(int) Math.min(f.length(), 65536)];
            int n = 0, r;
            while (n < b.length && (r = in.read(b, n, b.length - n)) > 0) n += r;
            return new String(b, 0, n, "UTF-8");
        } finally { in.close(); }
    }

    private static void writeSmall(File f, String s) throws IOException {
        File tmp = new File(f.getPath() + ".tmp");
        OutputStream out = new FileOutputStream(tmp);
        try { out.write(s.getBytes("UTF-8")); } finally { out.close(); }
        if (!tmp.renameTo(f)) throw new IOException("rename failed");
    }

    private static void deleteTree(File f) {
        File[] kids = f.listFiles();
        if (kids != null) for (File k : kids) deleteTree(k);
        f.delete();
    }
}
