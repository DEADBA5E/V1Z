package main

import (
	"encoding/json"
	"log/slog"
	"math/rand/v2"
	"os"
	"path/filepath"
	"slices"
	"sync"
	"time"
)

type Settings struct {
	ArtEffect       string   `json:"artEffect"`
	ArtKey          float64  `json:"artKey"`
	ArtOpacity      float64  `json:"artOpacity"`
	ArtScale        float64  `json:"artScale"`
	ArtScreen       float64  `json:"artScreen"`
	ArtWarp         float64  `json:"artWarp"`
	Auto            bool     `json:"auto"`
	BeatSensitivity float64  `json:"beatSensitivity"`
	BeatSync        bool     `json:"beatSync"`
	Blackout        bool     `json:"blackout"`
	Favorites       []string `json:"favorites"`
	Grade           float64  `json:"grade"`
	GradeMode       string   `json:"gradeMode"`
	HUD             bool     `json:"hud"`
	Interval        float64  `json:"interval"`
	QR              bool     `json:"qr"`
	Scope           string   `json:"scope"`
	Shuffle         bool     `json:"shuffle"`
	SkipProblems    bool     `json:"skipProblems"`
	Transition      float64  `json:"transition"`
}

func defaultSettings() Settings {
	return Settings{
		ArtEffect:       "off",
		ArtScale:        0.5,
		ArtScreen:       0.35,
		ArtWarp:         0.6,
		Auto:            true,
		BeatSensitivity: 1,
		BeatSync:        true,
		Grade:           0.72,
		GradeMode:       "luma",
		HUD:             true,
		Interval:        12,
		QR:              true,
		Shuffle:         true,
		SkipProblems:    true,
		Transition:      2,
	}
}

const favoritesScope = "@favorites"

var artEffects = []string{"off", "vinyl", "vhs", "dvd", "pixel", "ascii"}

type ArtworkLook struct {
	Effect  int
	Key     float64
	Opacity float64
	Scale   float64
	Screen  float64
	Warp    float64
}

func (s Settings) look() ArtworkLook {
	return ArtworkLook{
		Effect:  max(slices.Index(artEffects, s.ArtEffect), 0),
		Key:     s.ArtKey,
		Opacity: s.ArtOpacity,
		Scale:   s.ArtScale,
		Screen:  s.ArtScreen,
		Warp:    s.ArtWarp,
	}
}

func unit(v float64) float64 { return min(max(v, 0), 1) }

type persisted struct {
	Current  string   `json:"current"`
	Settings Settings `json:"settings"`
}

type Show struct {
	autoLoad  bool
	changedAt time.Time
	current   string
	// ! With BeatSync, auto-advance waits from dueAt for the next downbeat, up to about a bar and a half.
	dueAt time.Time

	failed    map[string]string
	history   []string
	lastError string
	lib       *Library
	loadMS    float64
	mu        sync.Mutex
	r         *Renderer
	settings  Settings
	showing   string
	stateFile string
}

func NewShow(lib *Library, r *Renderer, stateFile string) *Show {
	s := &Show{failed: map[string]string{}, lib: lib, r: r, settings: defaultSettings(), stateFile: stateFile}
	if b, err := os.ReadFile(stateFile); err == nil {
		p := persisted{Settings: defaultSettings()}
		if json.Unmarshal(b, &p) == nil {
			s.settings = p.Settings
			s.current = p.Current
		}
	}
	s.settings.Blackout = false
	s.applyRenderer()
	r.onPreset = s.presetResult
	return s
}

func (s *Show) applyRenderer() {
	s.r.SetTransition(s.settings.Transition)
	s.r.SetBeatSensitivity(s.settings.BeatSensitivity)
	s.r.SetBlackout(s.settings.Blackout)
	s.r.SetHUD(s.settings.HUD)
	s.r.SetQRVisible(s.settings.QR)
	s.r.SetGrade(s.settings.Grade)
	s.r.SetGradeMode(s.settings.GradeMode)
	s.r.SetArtwork(s.settings.look())
}

func (s *Show) Start() {
	s.mu.Lock()
	defer s.mu.Unlock()
	if _, ok := s.lib.Get(s.current); ok {
		s.loadLocked(s.current, false)
		return
	}
	s.randomLocked()
}

func (s *Show) save() {
	b, err := json.MarshalIndent(persisted{Current: s.current, Settings: s.settings}, "", "  ")
	if err != nil {
		return
	}
	_ = os.MkdirAll(filepath.Dir(s.stateFile), 0o755)
	tmp := s.stateFile + ".tmp"
	if os.WriteFile(tmp, b, 0o644) == nil {
		_ = os.Rename(tmp, s.stateFile)
	}
}

func (s *Show) candidatesLocked() []Preset {
	var out []Preset
	favorites := s.settings.Scope == favoritesScope
	for _, p := range s.lib.Presets {
		if favorites {
			if !slices.Contains(s.settings.Favorites, p.Path) {
				continue
			}
		} else if !p.InScope(s.settings.Scope) {
			continue
		}
		if s.failed[s.failureKey(p.Path)] != "" || (s.settings.SkipProblems && p.Problem()) {
			continue
		}
		out = append(out, p)
	}
	return out
}

func (s *Show) loadLocked(path string, auto bool) {
	if s.current != "" && s.current != path {
		s.history = append(s.history, s.current)
		if len(s.history) > 200 {
			s.history = s.history[len(s.history)-200:]
		}
	}
	s.current = path
	s.changedAt = time.Now()
	s.dueAt = time.Time{}
	s.autoLoad = auto
	s.r.LoadPreset(s.lib.Abs(path))
	s.save()
	slog.Info("preset", "path", path, "auto", auto)
}

func (s *Show) Load(path string) bool {
	s.mu.Lock()
	defer s.mu.Unlock()
	if _, ok := s.lib.Get(path); !ok {
		return false
	}
	s.loadLocked(path, false)
	return true
}

func (s *Show) Next()   { s.mu.Lock(); defer s.mu.Unlock(); s.nextLocked(false) }
func (s *Show) Random() { s.mu.Lock(); defer s.mu.Unlock(); s.randomLocked() }

func (s *Show) nextLocked(auto bool) {
	if s.settings.Shuffle && auto {
		s.randomLockedAuto(true)
		return
	}
	list := s.candidatesLocked()
	if len(list) == 0 {
		return
	}
	i := slices.IndexFunc(list, func(p Preset) bool { return p.Path == s.current })
	s.loadLocked(list[(i+1)%len(list)].Path, auto)
}

func (s *Show) randomLocked() { s.randomLockedAuto(false) }

func (s *Show) randomLockedAuto(auto bool) {
	list := s.candidatesLocked()
	if len(list) == 0 {
		return
	}
	pick := list[rand.IntN(len(list))].Path
	if pick == s.current && len(list) > 1 {
		pick = list[(slices.IndexFunc(list, func(p Preset) bool { return p.Path == pick })+1)%len(list)].Path
	}
	s.loadLocked(pick, auto)
}

func (s *Show) Prev() {
	s.mu.Lock()
	defer s.mu.Unlock()
	if n := len(s.history); n > 0 {
		path := s.history[n-1]
		s.history = s.history[:n-1]
		s.current = ""
		s.loadLocked(path, false)
		return
	}
	list := s.candidatesLocked()
	if len(list) == 0 {
		return
	}
	i := slices.IndexFunc(list, func(p Preset) bool { return p.Path == s.current })
	if i <= 0 {
		i = len(list)
	}
	s.loadLocked(list[i-1].Path, false)
}

func (s *Show) Tick(now time.Time, playing bool, beatInBar int) {
	s.mu.Lock()
	defer s.mu.Unlock()
	if !s.settings.Auto || s.current == "" {
		return
	}
	interval := time.Duration(max(2, s.settings.Interval) * float64(time.Second))
	if now.Sub(s.changedAt) < interval {
		return
	}
	if !s.settings.BeatSync || !playing || beatInBar == 0 {
		s.nextLocked(true)
		return
	}
	if s.dueAt.IsZero() {
		s.dueAt = now
	}
	if beatInBar == 1 || now.Sub(s.dueAt) > 3*time.Second {
		s.nextLocked(true)
	}
}

func (s *Show) presetResult(path string, ok bool, message string, ms float64) {
	s.mu.Lock()
	defer s.mu.Unlock()
	rel, err := filepath.Rel(s.lib.Root, path)
	if err != nil {
		rel = path
	}
	rel = filepath.ToSlash(rel)
	s.loadMS = ms
	if ok {
		s.showing = rel
		s.lastError = ""
		if ms > 250 {
			slog.Warn("slow preset load", "path", rel, "ms", int(ms))
		}
		return
	}
	slog.Warn("preset failed", "path", rel, "error", message)
	s.failed[s.failureKey(rel)] = message
	s.lastError = rel + ": " + message
	if rel != s.current {
		return
	}
	// ! projectM keeps showing the previous preset after a failure: auto-advance moves on, a manual take reverts to it.
	if s.autoLoad {
		s.nextLocked(true)
		return
	}
	if s.showing == "" {
		s.randomLocked()
		return
	}
	if n := len(s.history); n > 0 && s.history[n-1] == s.showing {
		s.history = s.history[:n-1]
	}
	s.current = s.showing
	s.save()
}

func (s *Show) Patch(raw []byte) error {
	s.mu.Lock()
	defer s.mu.Unlock()
	next := s.settings
	next.Favorites = slices.Clone(s.settings.Favorites)
	if err := json.Unmarshal(raw, &next); err != nil {
		return err
	}
	next.Interval = min(max(next.Interval, 2), 600)
	next.Transition = min(max(next.Transition, 0), 20)
	next.BeatSensitivity = min(max(next.BeatSensitivity, 0), 5)
	next.Grade = unit(next.Grade)
	next.ArtKey, next.ArtOpacity, next.ArtScale = unit(next.ArtKey), unit(next.ArtOpacity), unit(next.ArtScale)
	next.ArtScreen, next.ArtWarp = unit(next.ArtScreen), unit(next.ArtWarp)
	if !slices.Contains(artEffects, next.ArtEffect) {
		next.ArtEffect = "off"
	}
	if next.GradeMode != "hue" {
		next.GradeMode = "luma"
	}
	scopeChanged := next.Scope != s.settings.Scope
	s.settings = next
	s.applyRenderer()
	if scopeChanged {
		if p, ok := s.lib.Get(s.current); !ok || !s.inScopeLocked(p) {
			s.randomLocked()
		}
	}
	s.save()
	return nil
}

func (s *Show) inScopeLocked(p Preset) bool {
	if s.settings.Scope == favoritesScope {
		return slices.Contains(s.settings.Favorites, p.Path)
	}
	return p.InScope(s.settings.Scope)
}

func (s *Show) SetFavorite(path string, on bool) bool {
	s.mu.Lock()
	defer s.mu.Unlock()
	if _, ok := s.lib.Get(path); !ok {
		return false
	}
	i := slices.Index(s.settings.Favorites, path)
	switch {
	case on && i < 0:
		s.settings.Favorites = append(s.settings.Favorites, path)
	case !on && i >= 0:
		s.settings.Favorites = slices.Delete(s.settings.Favorites, i, i+1)
	}
	s.save()
	return true
}

type ShowState struct {
	Candidates int      `json:"candidates"`
	ChangedAt  int64    `json:"changedAt"`
	Current    *Preset  `json:"current,omitempty"`
	Families   []string `json:"families"`
	LastError  string   `json:"lastError,omitempty"`
	LoadMS     float64  `json:"loadMs"`
	Settings   Settings `json:"settings"`
	Total      int      `json:"total"`
}

func (s *Show) State() ShowState {
	s.mu.Lock()
	defer s.mu.Unlock()
	st := ShowState{
		Candidates: len(s.candidatesLocked()),
		ChangedAt:  s.changedAt.UnixMilli(),
		Families:   s.lib.Families,
		LastError:  s.lastError,
		LoadMS:     s.loadMS,
		Settings:   s.settings,
		Total:      len(s.lib.Presets),
	}
	st.Settings.Favorites = append([]string{}, s.settings.Favorites...)
	if p, ok := s.lib.Get(s.current); ok {
		st.Current = &p
	}
	return st
}

func (s *Show) failureKey(path string) string {
	if s.r.engines == nil {
		return path
	}
	return s.r.engines.Status().Selected + "\x00" + path
}
