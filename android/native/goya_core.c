/* Goya: thin layer over tinyasr shared by the JNI bridge and the host test.
 * GPL-3.0-or-later (links tinyasr). */
#define _GNU_SOURCE
#include "goya_core.h"
#include <sched.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>

static double mono_clock(void) {
    struct timespec ts;
    clock_gettime(CLOCK_MONOTONIC, &ts);
    return (double)ts.tv_sec + ts.tv_nsec / 1e9;
}

static uint8_t *read_file(const char *path, size_t *len, char *err, size_t err_len) {
    FILE *f = fopen(path, "rb");
    if (!f) { snprintf(err, err_len, "cannot open %s", path); return NULL; }
    fseek(f, 0, SEEK_END);
    long n = ftell(f);
    fseek(f, 0, SEEK_SET);
    if (n <= 0) { fclose(f); snprintf(err, err_len, "empty file %s", path); return NULL; }
    uint8_t *buf = (uint8_t *)malloc((size_t)n);
    if (!buf) { fclose(f); snprintf(err, err_len, "out of memory (%ld bytes)", n); return NULL; }
    size_t got = fread(buf, 1, (size_t)n, f);
    fclose(f);
    if (got != (size_t)n) { free(buf); snprintf(err, err_len, "short read %s", path); return NULL; }
    *len = (size_t)n;
    return buf;
}

int goya_pin_big_cores(void) {
#if defined(__linux__) || defined(__ANDROID__)
    int cap[256], n = 0, max = 0, big = 0;
    for (; n < 256; n++) {
        char path[80];
        snprintf(path, sizeof path, "/sys/devices/system/cpu/cpu%d/cpu_capacity", n);
        FILE *f = fopen(path, "r");
        if (f == NULL) break;
        if (fscanf(f, "%d", &cap[n]) != 1) cap[n] = 0;
        fclose(f);
        if (cap[n] > max) max = cap[n];
    }
    cpu_set_t set;
    CPU_ZERO(&set);
    for (int i = 0; i < n; i++)
        if (max > 0 && cap[i] * 10 >= max * 9) { CPU_SET(i, &set); big++; }
    if (big > 0) sched_setaffinity(0, sizeof set, &set);
    return big;
#else
    return 0;
#endif
}

tinyasr_models *goya_load(const char *asr_path, const char *vad_path, int threads, char *err, size_t err_len) {
    size_t asr_len = 0, vad_len = 0;
    err[0] = 0;
    uint8_t *asr = read_file(asr_path, &asr_len, err, err_len);
    if (!asr) return NULL;
    uint8_t *vad = read_file(vad_path, &vad_len, err, err_len);
    if (!vad) { free(asr); return NULL; }
    tinyasr_models *m = tinyasr_load(asr, asr_len, vad, vad_len, err, err_len);
    free(asr);
    free(vad);
    if (m && threads > 1) tinyasr_set_threads(m, (uint32_t)threads);
    return m;
}

tinyasr_session *goya_session_new(const tinyasr_models *m, const char *langs, int beam, int low_cpu) {
    return tinyasr_session_new(m, (langs && *langs) ? langs : NULL, NULL, mono_clock, (uint32_t)beam, low_cpu);
}

const char *goya_push_i16(tinyasr_session *s, const int16_t *pcm, size_t n) {
    float stackbuf[4096];
    float *buf = n <= 4096 ? stackbuf : (float *)malloc(n * sizeof(float));
    if (!buf) return NULL;
    for (size_t i = 0; i < n; i++) buf[i] = pcm[i] * (1.0f / 32768.0f);
    const char *r = tinyasr_session_push(s, buf, n);
    if (buf != stackbuf) free(buf);
    return r;
}
