package engine

import (
	"context"
	"encoding/binary"
	"math"
	"os"
	"path/filepath"
	"slices"
	"sync"
	"time"

	"github.com/cockroachdb/errors"
)

type Status struct {
	Active       string      `json:"active"`
	DroppedAudio uint64      `json:"droppedAudio"`
	Frames       uint64      `json:"frames"`
	LastError    string      `json:"lastError,omitempty"`
	LastFrame    time.Time   `json:"lastFrame"`
	Pending      bool        `json:"pending"`
	Preset       string      `json:"preset"`
	Request      uint64      `json:"request"`
	Selected     string      `json:"selected"`
	Warp         *WarpIntent `json:"warp,omitempty"`
	WarpStage    string      `json:"warpStage,omitempty"`
}

type Manager struct {
	active       *Session
	cancel       context.CancelFunc
	config       Command
	ctx          context.Context
	generation   uint64
	mu           sync.Mutex
	onFrame      func(Frame, bool)
	onResult     func(string, bool, string, float64)
	pending      *Session
	sampleOffset uint64
	specs        []Spec
	state        Status
}

func NewManager(specs []Spec, config Command, onFrame func(Frame, bool), onResult func(string, bool, string, float64)) *Manager {
	ctx, cancel := context.WithCancel(context.Background())
	return &Manager{cancel: cancel, config: config, ctx: ctx, onFrame: onFrame, onResult: onResult, specs: slices.Clone(specs), state: Status{Selected: "projectm"}}
}
func (m *Manager) Specs() []Spec { return slices.Clone(m.specs) }
func (m *Manager) Status() Status {
	m.mu.Lock()
	defer m.mu.Unlock()
	s := m.state
	if time.Since(s.LastFrame) > 500*time.Millisecond {
		s.WarpStage = ""
	}
	if m.active != nil {
		s.DroppedAudio = m.active.Dropped()
	}
	return s
}
func (m *Manager) Select(id string) error {
	m.mu.Lock()
	spec, ok := m.spec(id)
	if !ok {
		m.mu.Unlock()
		return errors.New("unknown engine")
	}
	if spec.Unavailable != "" {
		m.mu.Unlock()
		return errors.New(spec.Unavailable)
	}
	m.state.Selected = id
	preset := m.state.Preset
	m.mu.Unlock()
	if preset != "" {
		m.Load(preset)
	}
	return nil
}
func (m *Manager) spec(id string) (Spec, bool) {
	for _, s := range m.specs {
		if s.ID == id {
			return s, true
		}
	}
	return Spec{}, false
}
func (m *Manager) Load(preset string) { m.load(preset, 0, 0) }

func (m *Manager) load(preset string, expected uint64, attempt int) {
	m.mu.Lock()
	if m.ctx.Err() != nil || (expected != 0 && expected != m.generation) {
		m.mu.Unlock()
		return
	}
	m.generation++
	generation := m.generation
	if m.pending != nil {
		m.pending.Close()
		m.pending = nil
	}
	id := m.state.Selected
	spec, ok := m.spec(id)
	m.state.Pending = true
	m.state.Request = generation
	m.state.Preset = preset
	m.state.LastError = ""
	init := m.config
	init.Request = generation
	init.Preset = preset
	m.mu.Unlock()
	go func() {
		begin := time.Now()
		var intent *WarpIntent
		if file, err := os.Open(preset); err == nil {
			value, err := ReadWarpIntent(file)
			file.Close()
			if err == nil {
				intent = &value
			}
		}
		if !ok || !slices.Contains(spec.Capabilities.Formats, filepath.Ext(preset)) {
			m.fail(generation, preset, errors.New("preset format unsupported by engine"), begin)
			return
		}
		session, err := Start(m.ctx, spec, init)
		if err != nil {
			m.workerFailed(generation, preset, err, begin, attempt, attempt > 0, nil)
			return
		}
		m.mu.Lock()
		if generation != m.generation {
			m.mu.Unlock()
			session.Close()
			return
		}
		m.pending = session
		m.mu.Unlock()
		timer := time.NewTimer(30 * time.Second)
		defer timer.Stop()
		ready := false
		var readySince time.Time
		for {
			select {
			case <-m.ctx.Done():
				session.Close()
				return
			case <-timer.C:
				session.Close()
				m.workerFailed(generation, preset, errors.New("engine stopped producing frames"), begin, attempt, ready || attempt > 0, session)
				return
			case frame, open := <-session.Frames:
				if !open {
					err := session.Err()
					if err == nil {
						err = errors.New("engine stopped")
					}
					m.workerFailed(generation, preset, err, begin, attempt, ready || attempt > 0, session)
					return
				}
				m.mu.Lock()
				if generation != m.generation && m.active != session {
					m.mu.Unlock()
					session.Close()
					return
				}
				first := !ready
				if first {
					if generation != m.generation {
						m.mu.Unlock()
						session.Close()
						return
					}
					old := m.active
					m.active = session
					m.pending = nil
					m.state.Active = id
					m.state.Warp = intent
					m.state.Pending = false
					m.state.LastError = ""
					ready = true
					readySince = time.Now()
					if old != nil {
						old.Close()
					}
				}
				if time.Since(readySince) >= 10*time.Second {
					attempt = 0
				}
				m.state.Frames++
				m.state.LastFrame = time.Now()
				m.state.WarpStage = ""
				if frame.Warp != nil {
					m.state.WarpStage = frame.Warp.Stage
				}
				if m.onFrame != nil {
					m.onFrame(frame, first)
				}
				m.mu.Unlock()
				if first && m.onResult != nil {
					m.onResult(preset, true, "", float64(time.Since(begin).Microseconds())/1000)
				}
				if !timer.Stop() {
					select {
					case <-timer.C:
					default:
					}
				}
				timer.Reset(10 * time.Second)
			}
		}
	}()
}
func (m *Manager) workerFailed(generation uint64, preset string, err error, begin time.Time, attempt int, loaded bool, session *Session) {
	if !loaded {
		m.fail(generation, preset, err, begin)
		return
	}
	m.mu.Lock()
	if m.active == session && session != nil {
		m.active = nil
		m.state.Active = ""
		m.state.WarpStage = ""
	}
	if generation != m.generation || m.ctx.Err() != nil {
		m.mu.Unlock()
		return
	}
	if m.active == session {
		m.active = nil
		m.state.Active = ""
	}
	m.pending = nil
	m.state.Pending = attempt < 2
	m.state.LastError = err.Error()
	m.state.WarpStage = ""
	m.mu.Unlock()
	if attempt >= 2 {
		if m.onResult != nil {
			m.onResult(preset, false, "engine recovery exhausted: "+err.Error(), float64(time.Since(begin).Microseconds())/1000)
		}
		return
	}
	select {
	case <-m.ctx.Done():
	case <-time.After(250 * time.Millisecond):
		m.load(preset, generation, attempt+1)
	}
}

func (m *Manager) fail(generation uint64, preset string, err error, begin time.Time) {
	m.mu.Lock()
	if generation != m.generation || m.ctx.Err() != nil {
		m.mu.Unlock()
		return
	}
	m.state.Pending = false
	m.state.LastError = err.Error()
	m.pending = nil
	m.mu.Unlock()
	if m.onResult != nil {
		m.onResult(preset, false, err.Error(), float64(time.Since(begin).Microseconds())/1000)
	}
}
func (m *Manager) PushPCM(samples []float32) {
	if len(samples)%2 != 0 {
		return
	}
	data := make([]byte, len(samples)*4)
	for i, v := range samples {
		binary.LittleEndian.PutUint32(data[i*4:], math.Float32bits(v))
	}
	m.mu.Lock()
	defer m.mu.Unlock()
	c := Command{PCM: data, SampleOffset: m.sampleOffset, SampleRate: 48000, Type: "audio"}
	m.sampleOffset += uint64(len(samples) / 2)
	if m.active != nil {
		m.active.Send(c)
	}
	if m.pending != nil && m.pending != m.active {
		m.pending.Send(c)
	}
}
func (m *Manager) SetBeatSensitivity(v float64) {
	m.mu.Lock()
	defer m.mu.Unlock()
	m.config.BeatSensitivity = v
	if m.active != nil {
		m.active.Send(Command{BeatSensitivity: v, Type: "settings"})
	}
}
func (m *Manager) Close() {
	m.cancel()
	m.mu.Lock()
	defer m.mu.Unlock()
	if m.active != nil {
		m.active.Close()
	}
	if m.pending != nil {
		m.pending.Close()
	}
}
