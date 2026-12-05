//go:build projectm

// C interface to the V1Z renderer: SDL2 window + OpenGL 3.3 + projectM, with
// a now-playing HUD drawn on top. v1z_run owns the GL thread; every other
// function may be called from any thread.
#ifndef V1Z_RENDER_H
#define V1Z_RENDER_H

#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

typedef struct {
    int display;           // SDL display index; -1 picks the largest display
    double render_scale;   // projectM resolution relative to the window (0.25..1)
    const char *texture_dir;
    const char *font_regular;
    const char *font_bold;
    int worker, external_frames, width, height, fps;
    int windowed;          // 0 = fullscreen on the display, 1 = resizable window (development)
} v1z_config;

typedef void (*v1z_preset_cb)(const char *path, int ok, const char *message, double milliseconds);

typedef void (*v1z_frame_cb)(unsigned char *pixels, int width, int height, double seconds, float *uv, int warp_width, int warp_height, int repeat);
void v1z_set_frame_callback(v1z_frame_cb cb);
void v1z_submit_frame(const unsigned char *pixels, int width, int height, int first, const float *uv, int warp_width, int warp_height, int repeat);

void v1z_set_preset_callback(v1z_preset_cb cb);

// Blocks until v1z_stop is called or the window closes. Returns 0 on a clean exit.
int v1z_run(const v1z_config *config);
void v1z_stop(void);

void v1z_load_preset(const char *path);
void v1z_push_pcm(const float *interleaved_stereo, int frames);
void v1z_set_transition(double seconds);
void v1z_set_beat_sensitivity(double value);
void v1z_set_blackout(int on);

// Now-playing card. jpeg may be NULL (no artwork). Passing all NULLs hides the card.
void v1z_set_track(const unsigned char *jpeg, int jpeg_len, const char *title, const char *artist);
void v1z_set_detail(const char *detail);
void v1z_set_hud(int visible);
void v1z_set_recording(int on, double started_unix_seconds);
// QR code for the phone remote, drawn top-left with the HUD. modules is size*size
// bytes, non-zero = dark. NULL hides it; label is printed under the code.
void v1z_set_qr(const unsigned char *modules, int size, const char *label);
void v1z_set_qr_visible(int visible);

double v1z_fps(void);

// Artwork colour grading strength, 0..1. The palette comes from the track artwork.
void v1z_set_grade(double amount);
// 0 = luma (DEADCA7 Linux, default), 1 = hue (DEADCA7 Mac).
void v1z_set_grade_mode(int mode);
// Copies the current 9-colour palette (RGB floats). Returns 1 when artwork drives it.
int v1z_get_palette(float *out27);

// Album artwork drawn over the graded scene, each 0..1: opacity (0 hides it),
// scale, preset-inspired warp, black key, and screen blend (0 = normal).
// effect: 0 off, 1 vinyl, 2 VHS, 3 DVD bounce, 4 pixel, 5 ASCII.
void v1z_set_artwork(double opacity, double scale, double warp, double key, double screen, int effect);

// Ask the render thread for a downscaled copy of the next composited frame,
// then poll v1z_copy_snapshot until it returns the frame size. Pixels are RGBA,
// top row first.
void v1z_request_snapshot(int width, int height);
int v1z_copy_snapshot(unsigned char *out, int capacity, int *width, int *height);

#ifdef __cplusplus
}
#endif

#endif
