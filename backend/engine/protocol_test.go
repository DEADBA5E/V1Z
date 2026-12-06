package engine

import (
	"bufio"
	"bytes"
	"strings"
	"testing"
)

func TestFrameRoundTrip(t *testing.T) {
	t.Run("behavior", func(t *testing.T) {
		for _, name := range []string{"FrameRoundTrip"} {
			t.Run(name, func(t *testing.T) {
				var stream bytes.Buffer
				pixels := []byte{255, 0, 0, 255, 0, 255, 0, 255}
				if err := NewWriter(&stream).Write(Event{Height: 1, Request: 7, Type: "frame", Width: 2}, pixels); err != nil {
					t.Fatal(err)
				}
				frame, err := Read(bufio.NewReader(&stream))
				if err != nil {
					t.Fatal(err)
				}
				if frame.Request != 7 || !bytes.Equal(frame.Pixels, pixels) {
					t.Fatalf("wrong frame: %+v", frame)
				}
			})
		}
	})
}
func TestRejectInvalidPayloads(t *testing.T) {
	t.Run("behavior", func(t *testing.T) {
		for _, name := range []string{"RejectInvalidPayloads"} {
			t.Run(name, func(t *testing.T) {
				for _, line := range []string{
					`{"protocol":1,"type":"frame","width":3841,"height":1,"bytes":15364}`,
					`{"protocol":1,"type":"frame","width":2,"height":1,"bytes":4}`,
					`{"protocol":1,"type":"loaded","bytes":1}`,
					`{"protocol":2,"type":"loaded"}`,
					`{"protocol":1,"type":"frame","width":1,"height":1,"bytes":4}`,
				} {
					if _, err := Read(bufio.NewReader(strings.NewReader(line + "\n"))); err == nil {
						t.Errorf("accepted %s", line)
					}
				}
			})
		}
	})
}

func TestWarpFrameSynchronization(t *testing.T) {
	t.Run("metadata", func(t *testing.T) {
		for _, tc := range []struct {
			mutate func(*WarpField)
			name   string
			valid  bool
		}{
			{mutate: func(w *WarpField) {}, name: "matching frame", valid: true},
			{mutate: func(w *WarpField) { w.Request++ }, name: "different request"},
			{mutate: func(w *WarpField) { w.Sequence++ }, name: "different sequence"},
			{mutate: func(w *WarpField) { w.Seconds++ }, name: "different time"},
			{mutate: func(w *WarpField) { w.Sampling = "vertices" }, name: "unknown sampling"},
			{mutate: func(w *WarpField) { w.UV = nil }, name: "missing points"},
		} {
			t.Run(tc.name, func(t *testing.T) {
				warp := WarpField{AddressMode: "clamp", Coordinates: "normalized-top-left", Height: 2, Mapping: "destination-to-source", Request: 4, Sampling: "cell-centers", Seconds: 1, Sequence: 30, Source: "engine", Stage: "feedback-mesh", UV: [][2]float32{{.25, .25}, {.75, .25}, {.25, .75}, {.75, .75}}, Width: 2}
				tc.mutate(&warp)
				var stream bytes.Buffer
				err := NewWriter(&stream).Write(Event{Height: 1, Request: 4, Seconds: 1, Sequence: 30, Type: "frame", Warp: &warp, Width: 1}, []byte{0, 0, 0, 255})
				if err != nil {
					t.Fatal(err)
				}
				_, err = Read(bufio.NewReader(&stream))
				if (err == nil) != tc.valid {
					t.Fatalf("valid=%v, error=%v", tc.valid, err)
				}
			})
		}
	})
}

func TestLargestWarpFieldFitsSessionReader(t *testing.T) {
	t.Run("behavior", func(t *testing.T) {
		uv := make([][2]float32, 257*257)
		for i := range uv {
			uv[i] = [2]float32{0.123456, 0.654321}
		}
		warp := WarpField{AddressMode: "clamp", Coordinates: "normalized-top-left", Height: 257, Mapping: "destination-to-source", Request: 4, Sampling: "cell-centers", Seconds: 1, Sequence: 30, Source: "engine", Stage: "feedback-mesh", UV: uv, Width: 257}
		var stream bytes.Buffer
		if err := NewWriter(&stream).Write(Event{Height: 1, Request: 4, Seconds: 1, Sequence: 30, Type: "frame", Warp: &warp, Width: 1}, []byte{0, 0, 0, 255}); err != nil {
			t.Fatal(err)
		}
		frame, err := Read(bufio.NewReaderSize(&stream, 64<<10))
		if err != nil {
			t.Fatal(err)
		}
		if frame.Warp == nil || len(frame.Warp.UV) != 257*257 {
			t.Fatalf("warp field lost: %+v", frame.Warp)
		}
	})
}
