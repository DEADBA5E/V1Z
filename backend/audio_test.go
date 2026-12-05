package main

import (
	"context"
	"testing"
	"time"
)

type capturedAudio struct{ frames chan []float32 }

func (c *capturedAudio) PushPCM(samples []float32) {
	select {
	case c.frames <- append([]float32(nil), samples...):
	default:
	}
}

func TestAudioSilence(t *testing.T) {
	t.Run("source timeout", func(t *testing.T) {
		for _, tc := range []struct {
			age     time.Duration
			name    string
			silence bool
		}{
			{age: time.Hour, name: "idle sends silence", silence: true},
			{age: liveWindow + time.Millisecond, name: "expired PCM sends silence", silence: true},
			{age: 0, name: "recent PCM remains authoritative", silence: false},
		} {
			t.Run(tc.name, func(t *testing.T) {
				sink := &capturedAudio{frames: make(chan []float32, 8)}
				audio := NewAudio("", sink, &Onair{})
				audio.lastPCM = time.Now().Add(-tc.age)
				ctx, cancel := context.WithCancel(context.Background())
				defer cancel()
				done := make(chan struct{})
				go func() { defer close(done); audio.synth(ctx) }()
				defer func() { cancel(); <-done }()
				select {
				case samples := <-sink.frames:
					if !tc.silence {
						t.Fatal("live PCM was overwritten")
					}
					if len(samples) == 0 || len(samples)%2 != 0 {
						t.Fatal("invalid stereo silence")
					}
					for _, sample := range samples {
						if sample != 0 {
							t.Fatal("stale sound remains")
						}
					}
				case <-time.After(70 * time.Millisecond):
					if tc.silence {
						t.Fatal("no silence sent after audio stopped")
					}
				}
			})
		}
	})
}
