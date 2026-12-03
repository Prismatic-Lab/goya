#ifndef GOYA_CORE_H
#define GOYA_CORE_H
#include <stddef.h>
#include <stdint.h>
#include "tinyasr.h"

/* Pins the calling thread to the biggest cores; returns how many (0: unknown, nothing pinned). */
int goya_pin_big_cores(void);
/* Loads an uncompressed .tzf model and silero_vad.onnx from files. NULL on failure with the reason in err. */
tinyasr_models *goya_load(const char *asr_path, const char *vad_path, int threads, char *err, size_t err_len);
tinyasr_session *goya_session_new(const tinyasr_models *m, const char *langs, int beam, int low_cpu);
/* Pushes 16 kHz mono PCM16; returns the JSON event array (owned by the session). */
const char *goya_push_i16(tinyasr_session *s, const int16_t *pcm, size_t n);
#endif
