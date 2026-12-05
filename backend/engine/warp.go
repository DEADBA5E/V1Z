package engine

import (
	"bufio"
	"io"
	"math"
	"strconv"
	"strings"
)

type WarpIntent struct {
	CompositeShader bool               `json:"compositeShader"`
	FrameEquations  bool               `json:"frameEquations"`
	InitEquations   bool               `json:"initEquations"`
	Parameters      map[string]float64 `json:"parameters"`
	PixelEquations  bool               `json:"pixelEquations"`
	Source          string             `json:"source"`
	WarpShader      bool               `json:"warpShader"`
}

func ReadWarpIntent(r io.Reader) (WarpIntent, error) {
	result := WarpIntent{Parameters: map[string]float64{}, Source: "preset-intent"}
	scanner := bufio.NewScanner(io.LimitReader(r, 4<<20))
	scanner.Buffer(make([]byte, 4096), 1<<20)
	inPreset := false
	for scanner.Scan() {
		line := strings.TrimSpace(scanner.Text())
		if strings.HasPrefix(line, "[") {
			inPreset = strings.EqualFold(line, "[preset00]")
			continue
		}
		if !inPreset {
			continue
		}
		key, value, ok := strings.Cut(line, "=")
		if !ok {
			continue
		}
		key = strings.ToLower(strings.TrimSpace(key))
		value, _, _ = strings.Cut(value, "//")
		if strings.TrimSpace(value) == "" {
			continue
		}
		switch {
		case strings.HasPrefix(key, "per_frame_init_"):
			result.InitEquations = true
		case strings.HasPrefix(key, "per_frame_"):
			result.FrameEquations = true
		case strings.HasPrefix(key, "per_pixel_"):
			result.PixelEquations = true
		case strings.HasPrefix(key, "warp_"):
			result.WarpShader = true
		case strings.HasPrefix(key, "comp_"):
			result.CompositeShader = true
		}
		switch key {
		case "zoom", "zoomexp", "rot", "warp", "cx", "cy", "dx", "dy", "sx", "sy", "fwarpanimspeed", "fwarpscale", "btexwrap":
			n, err := strconv.ParseFloat(strings.TrimSpace(value), 64)
			if err == nil && !math.IsNaN(n) && !math.IsInf(n, 0) {
				result.Parameters[key] = n
			}
		}
	}
	return result, scanner.Err()
}

type WarpField struct {
	AddressMode string       `json:"addressMode"`
	Coordinates string       `json:"coordinates"`
	Height      int          `json:"height"`
	Mapping     string       `json:"mapping"`
	Request     uint64       `json:"request"`
	Sampling    string       `json:"sampling"`
	Seconds     float64      `json:"seconds"`
	Sequence    uint64       `json:"sequence"`
	Source      string       `json:"source"`
	Stage       string       `json:"stage"`
	UV          [][2]float32 `json:"uv"`
	Width       int          `json:"width"`
}

func (f WarpField) Valid() bool {
	if f.Sampling != "cell-centers" {
		return false
	}
	if f.Source != "engine" || f.Stage != "feedback-mesh" || f.Coordinates != "normalized-top-left" || f.Mapping != "destination-to-source" {
		return false
	}
	if f.AddressMode != "clamp" && f.AddressMode != "repeat" {
		return false
	}
	if f.Width < 2 || f.Height < 2 || f.Width > 257 || f.Height > 257 || len(f.UV) != f.Width*f.Height {
		return false
	}
	if math.IsNaN(f.Seconds) || math.IsInf(f.Seconds, 0) {
		return false
	}
	for _, uv := range f.UV {
		for _, v := range uv {
			if math.IsNaN(float64(v)) || math.IsInf(float64(v), 0) {
				return false
			}
		}
	}
	return true
}
