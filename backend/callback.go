//go:build projectm

package main

import "C"

//export goPresetResult
func goPresetResult(path *C.char, ok C.int, message *C.char, milliseconds C.double) {
	if renderer.onPreset != nil {
		renderer.onPreset(C.GoString(path), ok != 0, C.GoString(message), float64(milliseconds))
	}
}
