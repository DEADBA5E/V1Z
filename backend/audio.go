package main

import (
	"context"
	"encoding/binary"
	"io"
	"log/slog"
	"math"
	"net"
	"sync"
	"time"
)

// ! Prefers the recorder's PCM fan-out (s16le stereo 48 kHz); when that is silent but a deck plays, a kick locked to the Pro DJ Link tempo keeps presets moving.
type Audio struct {
	lastPCM time.Time
	level   float64
	mu      sync.Mutex

	onair  *Onair
	r      audioOutput
	socket string
	source string
}

const (
	liveWindow = 1500 * time.Millisecond
	pcmRate    = 48000
)

type audioOutput interface{ PushPCM([]float32) }

func NewAudio(socket string, r audioOutput, onair *Onair) *Audio {
	return &Audio{onair: onair, r: r, socket: socket, source: "none"}
}

func (a *Audio) Run(ctx context.Context) {
	if a.socket != "" {
		go a.readSocket(ctx)
	}
	a.synth(ctx)
}

func (a *Audio) readSocket(ctx context.Context) {
	buf := make([]byte, 4096*4)
	samples := make([]float32, 0, 4096*2)
	logged := false
	for ctx.Err() == nil {
		conn, err := (&net.Dialer{Timeout: 2 * time.Second}).DialContext(ctx, "unix", a.socket)
		if err != nil {
			if !logged {
				slog.Info("waiting for recorder PCM", "socket", a.socket)
				logged = true
			}
			sleep(ctx, time.Second)
			continue
		}
		slog.Info("recorder PCM connected", "socket", a.socket)
		logged = false
		stop := context.AfterFunc(ctx, func() { conn.Close() })
		var carry []byte
		for {
			n, err := conn.Read(buf)
			if n > 0 {
				data := append(carry, buf[:n]...)
				frames := len(data) / 4
				samples = samples[:0]
				var sum float64
				for i := 0; i < frames; i++ {
					l := float32(int16(binary.LittleEndian.Uint16(data[i*4:]))) / 32768
					r := float32(int16(binary.LittleEndian.Uint16(data[i*4+2:]))) / 32768
					samples = append(samples, l, r)
					sum += float64(l*l + r*r)
				}
				carry = append(carry[:0], data[frames*4:]...)
				if frames > 0 {
					rms := math.Sqrt(sum / float64(frames*2))
					a.mu.Lock()
					if rms > 0.0005 {
						a.lastPCM = time.Now()
					}
					live := time.Since(a.lastPCM) < liveWindow
					if live {
						a.level = rms
					}
					a.mu.Unlock()
					if live {
						a.r.PushPCM(samples)
					}
				}
			}
			if err != nil {
				if err != io.EOF && ctx.Err() == nil {
					slog.Info("recorder PCM disconnected", "error", err)
				}
				break
			}
		}
		stop()
		conn.Close()
		sleep(ctx, time.Second)
	}
}

func (a *Audio) synth(ctx context.Context) {
	t := time.NewTicker(time.Second / 60)
	defer t.Stop()
	last := time.Now()
	var phase, kickPhase float64
	var noise uint32 = 0x9e3779b9
	buf := make([]float32, 0, 4096)
	for {
		select {
		case <-ctx.Done():
			return
		case now := <-t.C:
			dt := min(now.Sub(last).Seconds(), 0.1)
			last = now
			a.mu.Lock()
			live := time.Since(a.lastPCM) < liveWindow
			a.mu.Unlock()
			bpm, beatInBar, beatAt, playing := a.onair.Clock()
			if live {
				a.setSource("pcm")
				continue
			}
			if !playing || bpm <= 0 {
				frames := max(1, int(dt*pcmRate))
				buf = buf[:0]
				for range frames {
					buf = append(buf, 0, 0)
				}
				a.r.PushPCM(buf)
				a.setSource("none")
				a.mu.Lock()
				a.level = 0
				a.mu.Unlock()
				continue
			}
			a.setSource("beat")
			beatLen := 60 / bpm
			if !beatAt.IsZero() && beatInBar > 0 && time.Since(beatAt) < 2*time.Second {
				phase = math.Mod(time.Since(beatAt).Seconds()/beatLen, 1)
			}
			frames := int(dt * pcmRate)
			buf = buf[:0]
			var sum float64
			for i := 0; i < frames; i++ {
				phase += 1 / (beatLen * pcmRate)
				if phase >= 1 {
					phase -= 1
				}
				tb := phase * beatLen
				freq := 45 + 140*math.Exp(-tb*35)
				kickPhase += 2 * math.Pi * freq / pcmRate
				kick := math.Sin(kickPhase) * math.Exp(-tb*7)
				noise ^= noise << 13
				noise ^= noise >> 17
				noise ^= noise << 5
				n := float64(noise&0xffff)/32767.5 - 1
				off := math.Mod(phase+0.5, 1) * beatLen
				hat := n * math.Exp(-off*70) * 0.25
				s := float32(kick*0.7 + hat)
				buf = append(buf, s, s)
				sum += float64(s * s)
			}
			if frames > 0 {
				a.r.PushPCM(buf)
				a.mu.Lock()
				a.level = math.Sqrt(sum / float64(frames))
				a.mu.Unlock()
			}
		}
	}
}

func (a *Audio) setSource(s string) {
	a.mu.Lock()
	changed := a.source != s
	a.source = s
	a.mu.Unlock()
	if changed {
		slog.Info("audio source", "source", s)
	}
}

type AudioState struct {
	Level  float64 `json:"level"`
	Source string  `json:"source"`
}

func (a *Audio) State() AudioState {
	a.mu.Lock()
	defer a.mu.Unlock()
	return AudioState{Level: a.level, Source: a.source}
}

func sleep(ctx context.Context, d time.Duration) {
	select {
	case <-ctx.Done():
	case <-time.After(d):
	}
}
