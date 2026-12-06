package engine

import (
	"math"
	"strings"
	"testing"
)

func TestWarpIntentDoesNotEvaluateEquations(t *testing.T) {
	t.Run("behavior", func(t *testing.T) {
		for _, name := range []string{"WarpIntentDoesNotEvaluateEquations"} {
			t.Run(name, func(t *testing.T) {
				input := "[preset00]\nzoom=1.1\nrot=NaN\nwarp=0\nper_frame_1=zoom=1+bass;\nper_pixel_1=rot=rad;\nwarp_1=`shader_body {\ncomp_1=`shader_body {\n[next]\nzoom=9\n"
				intent, err := ReadWarpIntent(strings.NewReader(input))
				if err != nil {
					t.Fatal(err)
				}
				if intent.Source != "preset-intent" || intent.Parameters["zoom"] != 1.1 || !intent.FrameEquations || !intent.PixelEquations || !intent.WarpShader || !intent.CompositeShader {
					t.Fatalf("incorrect intent: %+v", intent)
				}
				if _, ok := intent.Parameters["rot"]; ok {
					t.Fatal("accepted non-finite rotation")
				}
			})
		}
	})
}
func TestWarpFieldConventions(t *testing.T) {
	t.Run("behavior", func(t *testing.T) {
		for _, name := range []string{"WarpFieldConventions"} {
			t.Run(name, func(t *testing.T) {
				field := WarpField{AddressMode: "repeat", Coordinates: "normalized-top-left", Height: 2, Mapping: "destination-to-source", Sampling: "cell-centers", Source: "engine", Stage: "feedback-mesh", UV: [][2]float32{{0, 0}, {1, 0}, {0, 1}, {1.2, 1}}, Width: 2}
				if !field.Valid() {
					t.Fatal("repeat coordinates can exceed one")
				}
				field.Mapping = "source-to-destination"
				if field.Valid() {
					t.Fatal("accepted forward mapping")
				}
				field.Mapping = "destination-to-source"
				field.UV[0][0] = float32(math.NaN())
				if field.Valid() {
					t.Fatal("accepted NaN")
				}
			})
		}
	})
}
