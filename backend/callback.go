//go:build projectm

package main

import "C"
import "unsafe"
import "github.com/DEADBA5E/V1Z/backend/engine"

//export goPresetResult
func goPresetResult(path *C.char, ok C.int, message *C.char, milliseconds C.double) {
	if renderer.onPreset != nil {
		renderer.onPreset(C.GoString(path), ok != 0, C.GoString(message), float64(milliseconds))
	}
}

//export goEngineFrame
func goEngineFrame(pixels *C.uchar, width, height C.int, seconds C.double, uv *C.float, warpWidth, warpHeight, repeat C.int) {
	if renderer.worker == nil {
		return
	}
	renderer.sequence++
	data := unsafe.Slice((*byte)(unsafe.Pointer(pixels)), int(width)*int(height)*4)
	var warp *engine.WarpField
	if uv != nil && warpWidth > 0 && warpHeight > 0 {
		mode := "clamp"
		if repeat != 0 {
			mode = "repeat"
		}
		warp = &engine.WarpField{AddressMode: mode, Coordinates: "normalized-top-left", Height: int(warpHeight), Mapping: "destination-to-source", Request: renderer.request, Sampling: "cell-centers", Seconds: float64(seconds), Sequence: renderer.sequence, Source: "engine", Stage: "feedback-mesh", UV: unsafe.Slice((*[2]float32)(unsafe.Pointer(uv)), int(warpWidth)*int(warpHeight)), Width: int(warpWidth)}
		if !warp.Valid() {
			warp = nil
		}
	}
	err := renderer.worker.Write(engine.Event{Height: int(height), Request: renderer.request, Seconds: float64(seconds), Sequence: renderer.sequence, Type: "frame", Warp: warp, Width: int(width)}, data)
	if err != nil {
		renderer.Stop()
	}
}
