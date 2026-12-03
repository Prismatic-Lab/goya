/* Host test: streams a 16 kHz mono PCM16 WAV through tinyasr in 100 ms chunks, the way the keyboard does.
 * usage: hosttest model.tzf silero_vad.onnx file.wav [langs] */
#include "goya_core.h"
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>

static double now(void) { struct timespec t; clock_gettime(CLOCK_MONOTONIC, &t); return t.tv_sec + t.tv_nsec / 1e9; }

int main(int argc, char **argv) {
    if (argc < 4) { fprintf(stderr, "usage: %s model.tzf vad.onnx file.wav [langs]\n", argv[0]); return 2; }
    char err[512];
    double t0 = now();
    tinyasr_models *m = goya_load(argv[1], argv[2], 1, err, sizeof err);
    if (!m) { fprintf(stderr, "load failed: %s\n", err); return 1; }
    printf("version %u, chunk %u ms, langs:", tinyasr_version(), tinyasr_chunk_ms(m));
    for (uint32_t i = 0; i < tinyasr_lang_count(m); i++) printf(" %s", tinyasr_lang(m, i));
    printf("\nload %.2f s\n", now() - t0);
    FILE *f = fopen(argv[3], "rb");
    if (!f) return 1;
    fseek(f, 0, SEEK_END); long n = ftell(f); fseek(f, 44, SEEK_SET);
    size_t ns = (size_t)(n - 44) / 2;
    int16_t *pcm = malloc(ns * 2);
    if (fread(pcm, 2, ns, f) != ns) return 1;
    fclose(f);
    tinyasr_session *s = goya_session_new(m, argc > 4 ? argv[4] : "", 0, 0);
    t0 = now();
    for (size_t off = 0; off < ns; off += 1600) {
        size_t k = ns - off < 1600 ? ns - off : 1600;
        const char *ev = goya_push_i16(s, pcm + off, k);
        if (ev && strcmp(ev, "[]") != 0) printf("push@%.1fs %s\n", off / 16000.0, ev);
    }
    printf("finish %s\n", tinyasr_session_finish(s));
    double el = now() - t0;
    printf("audio %.2f s, processed in %.2f s (RTF %.2f)\n", ns / 16000.0, el, el / (ns / 16000.0));
    tinyasr_session_free(s);
    tinyasr_free(m);
    return 0;
}
