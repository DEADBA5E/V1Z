package main

import (
	"bufio"
	"encoding/json"
	"io/fs"
	"log/slog"
	"os"
	"path/filepath"
	"sort"
	"strings"
)

type Preset struct {
	Flags  []string `json:"flags,omitempty"`
	P95    float64  `json:"p95,omitempty"`
	Path   string   `json:"path"`
	Rating string   `json:"rating,omitempty"`
	Status string   `json:"status,omitempty"`
}

// ! frame-spikes, slow and dark-interval are common and usually still watchable, so they don't count.
var problemFlags = map[string]bool{
	"invalid-trace":   true,
	"mostly-black":    true,
	"possibly-static": true,
	"render-failure":  true,
}

func (p Preset) Problem() bool {
	if p.Status == "failed" || p.Rating == "reject" {
		return true
	}
	for _, f := range p.Flags {
		if problemFlags[f] {
			return true
		}
	}
	return false
}

func (p Preset) Family() string {
	family, _, nested := strings.Cut(p.Path, "/")
	if !nested {
		return ""
	}
	return family
}

func (p Preset) InScope(scope string) bool {
	return scope == "" || strings.HasPrefix(p.Path, scope+"/")
}

type Library struct {
	Families []string
	Presets  []Preset
	Root     string
	byPath   map[string]int
}

func LoadLibrary(root, profile, reviews string) (*Library, error) {
	lib := &Library{Root: root, byPath: map[string]int{}}
	err := filepath.WalkDir(root, func(path string, d fs.DirEntry, err error) error {
		if err != nil {
			return err
		}
		if d.IsDir() || !strings.EqualFold(filepath.Ext(path), ".milk") {
			return nil
		}
		rel, err := filepath.Rel(root, path)
		if err != nil {
			return err
		}
		lib.Presets = append(lib.Presets, Preset{Path: filepath.ToSlash(rel)})
		return nil
	})
	if err != nil {
		return nil, err
	}
	sort.Slice(lib.Presets, func(i, j int) bool { return lib.Presets[i].Path < lib.Presets[j].Path })
	families := map[string]bool{}
	for i, p := range lib.Presets {
		lib.byPath[p.Path] = i
		if f := p.Family(); f != "" {
			families[f] = true
		}
	}
	for f := range families {
		lib.Families = append(lib.Families, f)
	}
	sort.Strings(lib.Families)

	if profile != "" {
		if n, err := lib.loadProfile(profile); err != nil {
			slog.Warn("preset profile not loaded", "path", profile, "error", err)
		} else {
			slog.Info("preset profile loaded", "records", n)
		}
	}
	if reviews != "" {
		if n, err := lib.loadReviews(reviews); err != nil {
			slog.Warn("preset reviews not loaded", "path", reviews, "error", err)
		} else {
			slog.Info("preset reviews loaded", "ratings", n)
		}
	}
	return lib, nil
}

func (l *Library) loadProfile(path string) (int, error) {
	f, err := os.Open(path)
	if err != nil {
		return 0, err
	}
	defer f.Close()
	scanner := bufio.NewScanner(f)
	scanner.Buffer(make([]byte, 1<<20), 16<<20)
	n := 0
	for scanner.Scan() {
		var r struct {
			Flags  []string `json:"flags"`
			P95    float64  `json:"p95"`
			Path   string   `json:"path"`
			Status string   `json:"status"`
			Timing struct {
				P95 float64 `json:"p95_ms"`
			} `json:"timing"`
		}
		if json.Unmarshal(scanner.Bytes(), &r) != nil {
			continue
		}
		i, ok := l.byPath[r.Path]
		if !ok {
			continue
		}
		p := &l.Presets[i]
		p.Status, p.Flags, p.P95 = r.Status, r.Flags, r.Timing.P95
		if p.P95 == 0 {
			p.P95 = r.P95
		}
		n++
	}
	return n, scanner.Err()
}

func (l *Library) loadReviews(path string) (int, error) {
	b, err := os.ReadFile(path)
	if err != nil {
		return 0, err
	}
	var reviews map[string]struct {
		Path   string `json:"path"`
		Rating string `json:"rating"`
	}
	if err := json.Unmarshal(b, &reviews); err != nil {
		return 0, err
	}
	n := 0
	for _, r := range reviews {
		if i, ok := l.byPath[r.Path]; ok {
			l.Presets[i].Rating = r.Rating
			n++
		}
	}
	return n, nil
}

func (l *Library) Get(path string) (Preset, bool) {
	i, ok := l.byPath[path]
	if !ok {
		return Preset{}, false
	}
	return l.Presets[i], true
}

func (l *Library) Abs(path string) string {
	return filepath.Join(l.Root, filepath.FromSlash(path))
}
