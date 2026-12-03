/* JNI bridge for com.sivr.goya.engine.Native. GPL-3.0-or-later. */
#include <jni.h>
#include <stdlib.h>
#include <string.h>
#include "goya_core.h"

#define FN(name) Java_com_sivr_goya_engine_Native_##name

static jstring to_jstring(JNIEnv *env, const char *s) {
    if (!s) return NULL;
    /* JSON from tinyasr is UTF-8; build via byte[] -> String to avoid modified-UTF-8 issues with 4-byte chars. */
    size_t n = strlen(s);
    jbyteArray arr = (*env)->NewByteArray(env, (jsize)n);
    if (!arr) return NULL;
    (*env)->SetByteArrayRegion(env, arr, 0, (jsize)n, (const jbyte *)s);
    jclass strCls = (*env)->FindClass(env, "java/lang/String");
    jmethodID ctor = (*env)->GetMethodID(env, strCls, "<init>", "([BLjava/lang/String;)V");
    jstring enc = (*env)->NewStringUTF(env, "UTF-8");
    jstring out = (jstring)(*env)->NewObject(env, strCls, ctor, arr, enc);
    (*env)->DeleteLocalRef(env, arr);
    (*env)->DeleteLocalRef(env, enc);
    (*env)->DeleteLocalRef(env, strCls);
    return out;
}

JNIEXPORT jint JNICALL FN(version)(JNIEnv *env, jclass c) { return (jint)tinyasr_version(); }

JNIEXPORT jint JNICALL FN(pinBigCores)(JNIEnv *env, jclass c) { return goya_pin_big_cores(); }

JNIEXPORT jlong JNICALL FN(load)(JNIEnv *env, jclass c, jstring asr, jstring vad, jint threads) {
    const char *a = (*env)->GetStringUTFChars(env, asr, NULL);
    const char *v = (*env)->GetStringUTFChars(env, vad, NULL);
    char err[512];
    tinyasr_models *m = goya_load(a, v, threads, err, sizeof err);
    (*env)->ReleaseStringUTFChars(env, asr, a);
    (*env)->ReleaseStringUTFChars(env, vad, v);
    if (!m) {
        jclass ex = (*env)->FindClass(env, "java/io/IOException");
        (*env)->ThrowNew(env, ex, err[0] ? err : "model load failed");
        return 0;
    }
    return (jlong)(intptr_t)m;
}

JNIEXPORT void JNICALL FN(free)(JNIEnv *env, jclass c, jlong m) { tinyasr_free((tinyasr_models *)(intptr_t)m); }

JNIEXPORT jstring JNICALL FN(langs)(JNIEnv *env, jclass c, jlong mp) {
    tinyasr_models *m = (tinyasr_models *)(intptr_t)mp;
    char buf[512];
    buf[0] = 0;
    uint32_t n = tinyasr_lang_count(m);
    for (uint32_t i = 0; i < n; i++) {
        const char *l = tinyasr_lang(m, i);
        if (!l) continue;
        if (buf[0]) strncat(buf, ",", sizeof buf - strlen(buf) - 1);
        strncat(buf, l, sizeof buf - strlen(buf) - 1);
    }
    return to_jstring(env, buf);
}

JNIEXPORT jlong JNICALL FN(sessionNew)(JNIEnv *env, jclass c, jlong m, jstring langs, jint beam, jboolean lowCpu) {
    const char *l = langs ? (*env)->GetStringUTFChars(env, langs, NULL) : NULL;
    tinyasr_session *s = goya_session_new((tinyasr_models *)(intptr_t)m, l, beam, lowCpu ? 1 : 0);
    if (l) (*env)->ReleaseStringUTFChars(env, langs, l);
    return (jlong)(intptr_t)s;
}

JNIEXPORT jstring JNICALL FN(push)(JNIEnv *env, jclass c, jlong s, jshortArray pcm, jint n) {
    jshort *p = (*env)->GetShortArrayElements(env, pcm, NULL);
    const char *r = goya_push_i16((tinyasr_session *)(intptr_t)s, (const int16_t *)p, (size_t)n);
    (*env)->ReleaseShortArrayElements(env, pcm, p, JNI_ABORT);
    return to_jstring(env, r);
}

JNIEXPORT jstring JNICALL FN(finish)(JNIEnv *env, jclass c, jlong s) {
    return to_jstring(env, tinyasr_session_finish((tinyasr_session *)(intptr_t)s));
}

JNIEXPORT void JNICALL FN(sessionFree)(JNIEnv *env, jclass c, jlong s) {
    tinyasr_session_free((tinyasr_session *)(intptr_t)s);
}
