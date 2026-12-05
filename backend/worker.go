package main

import (
	"bufio"
	"encoding/binary"
	"encoding/json"
	"math"
	"os"

	"github.com/DEADBA5E/V1Z/backend/engine"
)

func runProjectMWorker() int {
	input := bufio.NewReader(os.Stdin)
	decoder := json.NewDecoder(input)
	var init engine.Command
	if err := decoder.Decode(&init); err != nil || init.Type != "init" || init.Protocol != engine.Protocol || init.Width < 16 || init.Height < 16 || init.Width > 3840 || init.Height > 2160 || init.FPS < 1 || init.FPS > 120 {
		return 1
	}
	renderer.worker = engine.NewWriter(os.Stdout)
	renderer.request = init.Request
	renderer.onPreset = func(path string, ok bool, message string, ms float64) {
		kind := "loaded"
		if !ok {
			kind = "error"
		}
		_ = renderer.worker.Write(engine.Event{Message: message, Request: init.Request, Type: kind}, nil)
	}
	renderer.loadNative(init.Preset)
	renderer.setNativeBeat(init.BeatSensitivity)
	renderer.SetHUD(false)
	renderer.SetGrade(0)
	go func() {
		defer renderer.Stop()
		for {
			var c engine.Command
			if decoder.Decode(&c) != nil {
				return
			}
			switch c.Type {
			case "audio":
				if c.SampleRate != 48000 || len(c.PCM)%8 != 0 || len(c.PCM) > 48000*8 {
					return
				}
				samples := make([]float32, len(c.PCM)/4)
				for i := range samples {
					samples[i] = math.Float32frombits(binary.LittleEndian.Uint32(c.PCM[i*4:]))
				}
				renderer.pushNativePCM(samples)
			case "settings":
				renderer.setNativeBeat(c.BeatSensitivity)
			case "stop":
				return
			}
		}
	}()
	return renderer.Run(RenderConfig{FPS: init.FPS, Height: init.Height, RenderScale: 1, TextureDir: init.Textures, Width: init.Width, Windowed: true, Worker: true})
}
