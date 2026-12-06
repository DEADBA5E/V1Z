package main

import (
	"context"
	"crypto/sha256"
	"encoding/binary"
	"encoding/json"
	"flag"
	"fmt"
	"image"
	"image/png"
	"math"
	"os"
	"path/filepath"
	"time"

	"github.com/DEADBA5E/V1Z/backend/engine"
	"github.com/cockroachdb/errors"
)

func run() error {
	preset := flag.String("preset", "references/presets/identity.milk", "preset path")
	output := flag.String("output", "build/reference.png", "captured PNG")
	width := flag.Int("width", 320, "frame width")
	height := flag.Int("height", 180, "frame height")
	frames := flag.Int("frames", 30, "frames before capture")
	audio := flag.String("audio", "silence", "silence, tone, left, right, or pulse")
	fps := flag.Int("fps", 30, "target frame rate")
	frequency := flag.Float64("frequency", 110, "audio tone frequency in Hz")
	flag.Parse()
	if *audio != "silence" && *audio != "tone" && *audio != "left" && *audio != "right" && *audio != "pulse" {
		return errors.New("unknown audio fixture")
	}
	if *fps < 1 || *fps > 120 || *frequency < 1 || *frequency > 20000 {
		return errors.New("invalid FPS or frequency")
	}
	if len(flag.Args()) == 0 || *frames < 1 {
		return errors.Newf("provide a worker command after -- and a positive frame count")
	}
	path, err := filepath.Abs(*preset)
	if err != nil {
		return err
	}
	data, err := os.ReadFile(path)
	if err != nil {
		return err
	}
	ctx, cancel := context.WithTimeout(context.Background(), time.Duration(45+*frames/(*fps))*time.Second)
	defer cancel()
	started := time.Now()
	session, err := engine.Start(ctx, engine.Spec{Command: flag.Args()}, engine.Command{BeatSensitivity: 1, FPS: *fps, Height: *height, Preset: path, Request: 1, SampleRate: 48000, Width: *width})
	if err != nil {
		return err
	}
	defer session.Close()
	{
		go func() {
			ticker := time.NewTicker(20 * time.Millisecond)
			defer ticker.Stop()
			var offset uint64
			for {
				select {
				case <-ctx.Done():
					return
				case <-ticker.C:
					pcm := make([]byte, 960*8)
					for i := 0; i < 960; i++ {
						v := float32(0.5 * math.Sin(2*math.Pi*(*frequency)*float64(offset+uint64(i))/48000))
						if *audio == "silence" || (*audio == "pulse" && (offset+uint64(i))/24000%2 != 0) {
							v = 0
						}
						left, right := v, v
						if *audio == "left" {
							right = 0
						}
						if *audio == "right" {
							left = 0
						}
						binary.LittleEndian.PutUint32(pcm[i*8:], math.Float32bits(left))
						binary.LittleEndian.PutUint32(pcm[i*8+4:], math.Float32bits(right))
					}
					session.Send(engine.Command{PCM: pcm, SampleOffset: offset, SampleRate: 48000, Type: "audio"})
					offset += 960
				}
			}
		}()
	}
	var frame engine.Frame
	var firstFrame time.Time
	var startupDropped uint64
	for i := 0; i < *frames; i++ {
		select {
		case <-ctx.Done():
			return ctx.Err()
		case value, ok := <-session.Frames:
			if !ok {
				return errors.Newf("worker stopped: %v", session.Err())
			}
			frame = value
			if firstFrame.IsZero() {
				firstFrame = time.Now()
				startupDropped = session.Dropped()
			}
		}
	}
	elapsed := time.Since(firstFrame).Seconds()
	activeFPS := 0.0
	if *frames > 1 && elapsed > 0 {
		activeFPS = float64(*frames-1) / elapsed
	}
	if err := os.MkdirAll(filepath.Dir(*output), 0755); err != nil {
		return err
	}
	file, err := os.Create(*output)
	if err != nil {
		return err
	}
	err = png.Encode(file, &image.RGBA{Pix: frame.Pixels, Rect: image.Rect(0, 0, frame.Width, frame.Height), Stride: frame.Width * 4})
	closeErr := file.Close()
	if err != nil {
		return err
	}
	if closeErr != nil {
		return closeErr
	}
	return json.NewEncoder(os.Stdout).Encode(struct {
		ActiveFPS      float64      `json:"activeFPS"`
		Audio          string       `json:"audio"`
		AudioDropped   uint64       `json:"audioDropped"`
		Clock          string       `json:"clock"`
		Frame          engine.Event `json:"frame"`
		Frequency      float64      `json:"frequency"`
		Output         string       `json:"output"`
		Preset         string       `json:"preset"`
		SHA256         string       `json:"sha256"`
		StartupDropped uint64       `json:"startupDropped"`
		StartupMS      float64      `json:"startupMS"`
		SteadyDropped  uint64       `json:"steadyDropped"`
		TargetFPS      int          `json:"targetFPS"`
	}{ActiveFPS: activeFPS, Audio: *audio, AudioDropped: session.Dropped(), Clock: "worker-controlled", Frame: frame.Event, Frequency: *frequency, Output: *output, Preset: path, SHA256: fmt.Sprintf("%x", sha256.Sum256(data)), StartupDropped: startupDropped, StartupMS: float64(firstFrame.Sub(started).Microseconds()) / 1000, SteadyDropped: session.Dropped() - startupDropped, TargetFPS: *fps})
}

func main() {
	if err := run(); err != nil {
		fmt.Fprintln(os.Stderr, err)
		os.Exit(1)
	}
}
