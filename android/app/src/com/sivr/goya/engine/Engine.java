package com.sivr.goya.engine;

import android.content.Context;
import android.media.AudioFormat;
import android.media.AudioRecord;
import android.media.MediaRecorder;
import android.os.Handler;
import android.os.Looper;
import android.os.Process;

import java.util.ArrayList;
import java.util.List;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;
import java.util.concurrent.ThreadFactory;

/**
 * Process-wide speech engine. Every tinyasr call runs on one persistent thread ("goya-asr", pinned to the big cores,
 * which tinyasr's own worker threads inherit). The microphone is read on its own thread in 100 ms chunks; queued
 * chunks are pushed together, so a slow re-decode never drops audio.
 */
public final class Engine {
    public interface Callback {
        /** Main thread: a JSON array of tinyasr events (commit / partial / language / eou). */
        void onEvents(String json);
        /** Main thread: microphone level 0..1. */
        void onLevel(float level);
        /** Main thread: the session ended (after the final events), error == null when it ended normally. */
        void onStopped(String error);
    }

    private static Engine instance;
    public static synchronized Engine get(Context c) {
        if (instance == null) instance = new Engine(c.getApplicationContext());
        return instance;
    }

    private final Context ctx;
    private final Handler main = new Handler(Looper.getMainLooper());
    private final ExecutorService asr = Executors.newSingleThreadExecutor(new ThreadFactory() {
        public Thread newThread(Runnable r) {
            Thread t = new Thread(r, "goya-asr");
            t.setPriority(Thread.MAX_PRIORITY);
            return t;
        }
    });

    // asr-thread state
    private long models;
    private String loadedId;
    private int threads;
    private boolean pinned;
    private String loadedLangs = "";

    // shared
    private final Object lock = new Object();
    private final List<short[]> pending = new ArrayList<>();
    private boolean drainQueued;
    private volatile boolean recording;
    private volatile int generation;
    private Thread recThread;
    private Callback cb;
    private volatile boolean loading;

    private Engine(Context c) { this.ctx = c; }

    public boolean isRecording() { return recording; }
    public boolean isLoading() { return loading; }

    private void ensurePinned() {
        if (pinned) return;
        pinned = true;
        try { Process.setThreadPriority(Process.THREAD_PRIORITY_URGENT_AUDIO); } catch (Throwable ignored) {}
        int big = Native.pinBigCores();
        threads = big > 0 ? Math.min(big, 4) : 2;
    }

    /** asr thread: loads the model if needed. Returns an error message or null. */
    private String loadOnAsr(String id) {
        ensurePinned();
        if (models != 0 && id.equals(loadedId)) return null;
        ModelStore store = ModelStore.get(ctx);
        ModelCatalog.Entry e = ModelCatalog.find(id);
        if (e == null || !store.isReady(id)) return "model-missing";
        if (models != 0) { Native.free(models); models = 0; loadedId = null; }
        loading = true;
        try {
            models = Native.load(store.modelFile(e).getPath(), store.vadFile().getPath(), threads);
            loadedId = id;
            loadedLangs = Native.langs(models);
            return null;
        } catch (Throwable t) {
            // tinyasr validates the file; a corrupt / mismatched file gets downloaded again
            store.invalidate(id);
            return "model-corrupt";
        } finally {
            loading = false;
        }
    }

    /** Warm up: load the model in the background (e.g. when the keyboard appears). */
    public void prepare(final String id) {
        asr.execute(new Runnable() { public void run() { loadOnAsr(id); } });
    }

    /** Frees the loaded model (e.g. on low memory). */
    public void release() {
        asr.execute(new Runnable() { public void run() {
            if (!recording && models != 0) { Native.free(models); models = 0; loadedId = null; }
        }});
    }

    public String loadedLangs() { return loadedLangs; }

    /** Starts listening. langs: "" = all languages of the model, or e.g. "fa". */
    public void start(final String id, final String langs, final boolean lowCpu, final Callback callback) {
        if (recording) return;
        recording = true;
        final int gen = ++generation;
        synchronized (lock) { pending.clear(); drainQueued = false; cb = callback; }
        final long[] session = new long[1];
        asr.execute(new Runnable() { public void run() {
            String err = loadOnAsr(id);
            if (err != null) { recording = false; postStopped(callback, err, gen); return; }
            session[0] = Native.sessionNew(models, langs, 0, lowCpu);
            sessionRef = session[0];
        }});
        recThread = new Thread(new Runnable() { public void run() { recordLoop(gen, callback); } }, "goya-mic");
        recThread.start();
    }

    private volatile long sessionRef;

    /** Stops listening; the remaining audio is decoded and the final words are delivered before onStopped. */
    public void stop() { recording = false; }

    /** Stops and drops the session without delivering more text (e.g. the text field went away). */
    public void cancel() { generation++; recording = false; }

    private void recordLoop(final int gen, final Callback callback) {
        try { Process.setThreadPriority(Process.THREAD_PRIORITY_URGENT_AUDIO); } catch (Throwable ignored) {}
        int min = AudioRecord.getMinBufferSize(16000, AudioFormat.CHANNEL_IN_MONO, AudioFormat.ENCODING_PCM_16BIT);
        AudioRecord rec = null;
        String error = null;
        try {
            rec = new AudioRecord(MediaRecorder.AudioSource.VOICE_RECOGNITION, 16000, AudioFormat.CHANNEL_IN_MONO,
                    AudioFormat.ENCODING_PCM_16BIT, Math.max(min, 16000 * 2 * 2));
            if (rec.getState() != AudioRecord.STATE_INITIALIZED) throw new IllegalStateException("mic");
            rec.startRecording();
            while (recording && gen == generation) {
                short[] buf = new short[1600];
                int n = 0;
                while (n < buf.length && recording) {
                    int r = rec.read(buf, n, buf.length - n);
                    if (r < 0) throw new IllegalStateException("mic read " + r);
                    n += r;
                }
                if (n == 0) continue;
                if (n < buf.length) { short[] b2 = new short[n]; System.arraycopy(buf, 0, b2, 0, n); buf = b2; }
                double sum = 0;
                for (int i = 0; i < n; i++) sum += (double) buf[i] * buf[i];
                final float level = (float) Math.min(1.0, Math.sqrt(sum / n) / 6000.0);
                main.post(new Runnable() { public void run() { if (gen == generation) callback.onLevel(level); } });
                enqueue(buf, gen);
            }
        } catch (Throwable t) {
            error = (t instanceof SecurityException) ? "mic-permission" : "mic";
        } finally {
            if (rec != null) {
                try { rec.stop(); } catch (Throwable ignored) {}
                rec.release();
            }
            recording = false;
        }
        final String err = error;
        asr.execute(new Runnable() { public void run() {
            long s = sessionRef;
            sessionRef = 0;
            if (s != 0) {
                if (gen == generation) {
                    drain(s, gen, callback);
                    final String fin = Native.finish(s);
                    if (fin != null && gen == generation) deliver(fin, gen, callback);
                }
                Native.sessionFree(s);
            }
            if (err != null || s != 0) postStopped(callback, err, gen);
        }});
    }

    private void enqueue(short[] buf, final int gen) {
        synchronized (lock) {
            pending.add(buf);
            if (drainQueued) return;
            drainQueued = true;
        }
        final Callback c = cb;
        asr.execute(new Runnable() { public void run() {
            long s = sessionRef;
            if (s == 0) { synchronized (lock) { drainQueued = false; } return; }
            drain(s, gen, c);
        }});
    }

    private void drain(long s, int gen, Callback c) {
        short[] all;
        synchronized (lock) {
            drainQueued = false;
            if (pending.isEmpty()) return;
            int n = 0;
            for (short[] b : pending) n += b.length;
            all = new short[n];
            int o = 0;
            for (short[] b : pending) { System.arraycopy(b, 0, all, o, b.length); o += b.length; }
            pending.clear();
        }
        String ev = Native.push(s, all, all.length);
        if (ev != null && gen == generation) deliver(ev, gen, c);
    }

    private void deliver(final String json, final int gen, final Callback c) {
        if (json.equals("[]")) return;
        main.post(new Runnable() { public void run() { if (gen == generation) c.onEvents(json); } });
    }

    private void postStopped(final Callback c, final String err, final int gen) {
        main.post(new Runnable() { public void run() { if (gen == generation) c.onStopped(err); } });
    }
}
