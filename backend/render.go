//go:build projectm

package main

/*
#cgo CXXFLAGS: -std=c++17 -O2 -Wall
#cgo linux pkg-config: sdl2 SDL2_ttf SDL2_image gl
#cgo linux LDFLAGS: -lprojectM-4 -lstdc++ -lm -ldl -lpthread
#cgo darwin pkg-config: sdl2 SDL2_ttf SDL2_image
#cgo darwin LDFLAGS: -lprojectM-4 -framework OpenGL
#include <stdlib.h>
#include "render.h"

extern void goPresetResult(char *path, int ok, char *message, double milliseconds);
extern void goEngineFrame(unsigned char *pixels, int width, int height, double seconds, float *uv, int warp_width, int warp_height, int repeat);
static void install_frame_callback(void) { v1z_set_frame_callback((v1z_frame_cb)goEngineFrame); }
static void install_preset_callback(void) {
	v1z_set_preset_callback((v1z_preset_cb)goPresetResult);
}
*/
import "C"

import (
	"bytes"
	"github.com/DEADBA5E/V1Z/backend/engine"
	"image"
	"image/jpeg"
	"sync"
	"time"
	"unsafe"
)

func (r *Renderer) Run(cfg RenderConfig) int {
	C.install_preset_callback()
	C.install_frame_callback()
	textures := C.CString(cfg.TextureDir)
	regular := C.CString(cfg.FontRegular)
	bold := C.CString(cfg.FontBold)
	defer C.free(unsafe.Pointer(textures))
	defer C.free(unsafe.Pointer(regular))
	defer C.free(unsafe.Pointer(bold))
	c := C.v1z_config{
		display:         C.int(cfg.Display),
		font_bold:       bold,
		font_regular:    regular,
		render_scale:    C.double(cfg.RenderScale),
		texture_dir:     textures,
		windowed:        cbool(cfg.Windowed),
		worker:          cbool(cfg.Worker),
		external_frames: cbool(r.engines != nil),
		width:           C.int(cfg.Width),
		height:          C.int(cfg.Height),
		fps:             C.int(cfg.FPS),
	}
	return int(C.v1z_run(&c))
}

func (r *Renderer) stopNative() { C.v1z_stop() }

func (r *Renderer) loadNative(path string) {
	s := C.CString(path)
	defer C.free(unsafe.Pointer(s))
	C.v1z_load_preset(s)
}

func (r *Renderer) pushNativePCM(interleaved []float32) {
	if len(interleaved) < 2 {
		return
	}
	C.v1z_push_pcm((*C.float)(unsafe.Pointer(&interleaved[0])), C.int(len(interleaved)/2))
}

func (r *Renderer) SetTransition(seconds float64) { C.v1z_set_transition(C.double(seconds)) }
func (r *Renderer) setNativeBeat(v float64)       { C.v1z_set_beat_sensitivity(C.double(v)) }
func (r *Renderer) SetBlackout(on bool)           { C.v1z_set_blackout(cbool(on)) }
func (r *Renderer) SetHUD(on bool)                { C.v1z_set_hud(cbool(on)) }
func (r *Renderer) FPS() float64                  { return float64(C.v1z_fps()) }
func (r *Renderer) SetQRVisible(on bool)          { C.v1z_set_qr_visible(cbool(on)) }

func (r *Renderer) SetQR(modules []byte, size int, label string) {
	l := C.CString(label)
	defer C.free(unsafe.Pointer(l))
	var p *C.uchar
	if size > 0 && len(modules) >= size*size {
		p = (*C.uchar)(unsafe.Pointer(&modules[0]))
	}
	C.v1z_set_qr(p, C.int(size), l)
}

func (r *Renderer) SetRecording(on bool, started float64) {
	C.v1z_set_recording(cbool(on), C.double(started))
}

func (r *Renderer) SetTrack(jpeg []byte, title, artist string) {
	t := C.CString(title)
	a := C.CString(artist)
	defer C.free(unsafe.Pointer(t))
	defer C.free(unsafe.Pointer(a))
	var p *C.uchar
	if len(jpeg) > 0 {
		p = (*C.uchar)(unsafe.Pointer(&jpeg[0]))
	}
	C.v1z_set_track(p, C.int(len(jpeg)), t, a)
}

func (r *Renderer) SetDetail(detail string) {
	d := C.CString(detail)
	defer C.free(unsafe.Pointer(d))
	C.v1z_set_detail(d)
}

func (r *Renderer) SetGrade(amount float64) { C.v1z_set_grade(C.double(amount)) }

func (r *Renderer) SetGradeMode(mode string) {
	m := C.int(0)
	if mode == "hue" {
		m = 1
	}
	C.v1z_set_grade_mode(m)
}

func (r *Renderer) SetArtwork(l ArtworkLook) {
	C.v1z_set_artwork(C.double(l.Opacity), C.double(l.Scale), C.double(l.Warp), C.double(l.Key), C.double(l.Screen), C.int(l.Effect))
}

func (r *Renderer) Palette() ([][3]uint8, bool) {
	var f [27]C.float
	active := C.v1z_get_palette(&f[0]) != 0
	out := make([][3]uint8, 9)
	for i := range out {
		for k := 0; k < 3; k++ {
			out[i][k] = uint8(min(max(float64(f[i*3+k]), 0), 1)*255 + 0.5)
		}
	}
	return out, active
}

var snapshotMu sync.Mutex

func (r *Renderer) Snapshot(width, height int) ([]byte, bool) {
	snapshotMu.Lock()
	defer snapshotMu.Unlock()
	C.v1z_request_snapshot(C.int(width), C.int(height))
	buf := make([]byte, width*height*4)
	deadline := time.Now().Add(time.Second)
	for time.Now().Before(deadline) {
		var w, h C.int
		if C.v1z_copy_snapshot((*C.uchar)(unsafe.Pointer(&buf[0])), C.int(len(buf)), &w, &h) != 0 {
			img := &image.RGBA{Pix: buf[:int(w)*int(h)*4], Stride: int(w) * 4, Rect: image.Rect(0, 0, int(w), int(h))}
			for i := 3; i < len(img.Pix); i += 4 {
				img.Pix[i] = 255
			}
			var out bytes.Buffer
			if jpeg.Encode(&out, img, &jpeg.Options{Quality: 82}) != nil {
				return nil, false
			}
			return out.Bytes(), true
		}
		time.Sleep(5 * time.Millisecond)
	}
	return nil, false
}

func cbool(b bool) C.int {
	if b {
		return 1
	}
	return 0
}

func (r *Renderer) submitFrame(pixels []byte, width, height int, first bool, warp *engine.WarpField) {
	if len(pixels) == 0 {
		return
	}
	var uv *C.float
	var w, h, repeat C.int
	if warp != nil && warp.Valid() {
		uv = (*C.float)(unsafe.Pointer(&warp.UV[0][0]))
		w = C.int(warp.Width)
		h = C.int(warp.Height)
		repeat = cbool(warp.AddressMode == "repeat")
	}
	C.v1z_submit_frame((*C.uchar)(unsafe.Pointer(&pixels[0])), C.int(width), C.int(height), cbool(first), uv, w, h, repeat)
}
