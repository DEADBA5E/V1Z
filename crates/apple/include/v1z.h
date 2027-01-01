#pragma once

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

typedef struct {
    void *(*start)(uint32_t width, uint32_t height, uint32_t fps, uint32_t mbps, uint32_t keyframe, uint32_t profile);
    void *(*next)(void *encoder);
    void (*encode)(void *encoder, void *surface, bool keyframe);
    void (*stop)(void *encoder);
} V1zEncoders;

void v1z_start(const char *bundle, const char *state, const char *name, const char *key, V1zEncoders encoders);
void v1z_screen(void *metal_layer, uint32_t width, uint32_t height, double hz);
void v1z_resize(uint32_t width, uint32_t height);
void v1z_display(void *metal_layer, uint32_t width, uint32_t height, double hz, const char *name);
void v1z_view(float scale, float left, float top, float right, float bottom);
void v1z_touch(uint64_t id, uint32_t phase, float x, float y);
void v1z_active(bool active);
bool v1z_mic_wanted(void);
void v1z_mic_state(int32_t state);
void v1z_mic_hear(const int16_t *samples, size_t len);
void v1z_battery(int32_t percent, bool plugged);
void v1z_encoded(const uint8_t *data, size_t len, bool keyframe);
void v1z_deadstream(bool container, int32_t keychain, const char *server, const char *token);
