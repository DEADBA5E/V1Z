//go:build !projectm

package main

import "github.com/cockroachdb/errors"
import "github.com/DEADBA5E/V1Z/backend/engine"

var errNoRenderer = errors.New("v1z was built without the projectm tag; build with make backend")

func (r *Renderer) FPS() float64                                 { return 0 }
func (r *Renderer) loadNative(path string)                       {}
func (r *Renderer) Palette() ([][3]uint8, bool)                  { return make([][3]uint8, 9), false }
func (r *Renderer) pushNativePCM(interleaved []float32)          {}
func (r *Renderer) Run(cfg RenderConfig) int                     { println(errNoRenderer.Error()); return 1 }
func (r *Renderer) SetArtwork(l ArtworkLook)                     {}
func (r *Renderer) setNativeBeat(v float64)                      {}
func (r *Renderer) SetBlackout(on bool)                          {}
func (r *Renderer) SetDetail(detail string)                      {}
func (r *Renderer) SetGrade(amount float64)                      {}
func (r *Renderer) SetGradeMode(mode string)                     {}
func (r *Renderer) SetHUD(on bool)                               {}
func (r *Renderer) SetQR(modules []byte, size int, label string) {}
func (r *Renderer) SetQRVisible(on bool)                         {}
func (r *Renderer) SetRecording(on bool, started float64)        {}
func (r *Renderer) SetTrack(jpeg []byte, title, artist string)   {}
func (r *Renderer) SetTransition(seconds float64)                {}
func (r *Renderer) Snapshot(width, height int) ([]byte, bool)    { return nil, false }
func (r *Renderer) stopNative()                                  {}

func (r *Renderer) submitFrame(pixels []byte, width, height int, first bool, warp *engine.WarpField) {
}
