package main

import (
	"github.com/DEADBA5E/V1Z/backend/engine"
)

type Renderer struct {
	engines  *engine.Manager
	onPreset func(path string, ok bool, message string, ms float64)
	request  uint64
	sequence uint64
	worker   *engine.Writer
}

var renderer = &Renderer{}

type RenderConfig struct {
	Display     int
	FPS         int
	FontBold    string
	FontRegular string
	Height      int
	RenderScale float64
	TextureDir  string
	Width       int
	Windowed    bool
	Worker      bool
}

func (r *Renderer) Stop() {
	if r.engines != nil {
		r.engines.Close()
	}
	r.stopNative()
}
func (r *Renderer) LoadPreset(path string) {
	if r.engines != nil {
		r.engines.Load(path)
		return
	}
	r.loadNative(path)
}
func (r *Renderer) PushPCM(samples []float32) {
	if r.engines != nil {
		r.engines.PushPCM(samples)
		return
	}
	r.pushNativePCM(samples)
}
func (r *Renderer) SetBeatSensitivity(v float64) {
	if r.engines != nil {
		r.engines.SetBeatSensitivity(v)
		return
	}
	r.setNativeBeat(v)
}
func (r *Renderer) EngineStatus() engine.Status {
	if r.engines == nil {
		return engine.Status{Selected: "projectm"}
	}
	return r.engines.Status()
}
func (r *Renderer) configureEngines(specs []engine.Spec, config engine.Command) {
	r.engines = engine.NewManager(specs, config, func(f engine.Frame, first bool) { r.submitFrame(f.Pixels, f.Width, f.Height, first, f.Warp) }, func(path string, ok bool, message string, ms float64) {
		if ok {
			r.loadNative(path)
		}
		if r.onPreset != nil {
			r.onPreset(path, ok, message, ms)
		}
	})
}
