#pragma once

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

typedef struct V1zEngine V1zEngine;

typedef struct {
    float cpu_ms;
    float gpu_ms;
    float interval_ms;
    uint64_t missed;
} V1zFrameStats;

V1zEngine *v1z_create(void *metal_layer, uint32_t width, uint32_t height, float scale, const char *root);
void v1z_resize(V1zEngine *engine, uint32_t width, uint32_t height, float scale);
double v1z_load_preset(V1zEngine *engine, const char *path, float blend_seconds);
void v1z_set_audio(V1zEngine *engine, const float *interleaved_stereo, size_t frames);
V1zFrameStats v1z_frame(V1zEngine *engine, double time);
const char *v1z_adapter(const V1zEngine *engine);
void v1z_destroy(V1zEngine *engine);
