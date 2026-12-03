package com.sivr.goya.engine;

/** JNI over tinyasr (native/goya_jni.c). Not thread-safe per session; call everything from the engine thread. */
public final class Native {
    static { System.loadLibrary("goya"); }
    private Native() {}

    public static native int version();
    /** Pins the calling thread to the biggest CPU cores; returns how many (0 = unknown). */
    public static native int pinBigCores();
    /** Loads an uncompressed .tzf model + silero_vad.onnx; throws IOException with tinyasr's reason. */
    public static native long load(String asrPath, String vadPath, int threads) throws java.io.IOException;
    public static native void free(long models);
    public static native String langs(long models);
    public static native long sessionNew(long models, String langs, int beam, boolean lowCpu);
    public static native String push(long session, short[] pcm, int n);
    public static native String finish(long session);
    public static native void sessionFree(long session);
}
