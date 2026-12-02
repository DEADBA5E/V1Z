package main

import (
	"os"
	"path/filepath"
	"testing"
)

func TestPreset(t *testing.T) {
	t.Run("problem", func(t *testing.T) {
		tests := []struct {
			name   string
			preset Preset
			want   bool
		}{
			{name: "clean", preset: Preset{Path: "a/b.milk"}, want: false},
			{name: "frame spikes", preset: Preset{Flags: []string{"frame-spikes", "slow"}}, want: false},
			{name: "mostly black", preset: Preset{Flags: []string{"mostly-black"}}, want: true},
			{name: "render failure", preset: Preset{Flags: []string{"render-failure"}}, want: true},
			{name: "failed", preset: Preset{Status: "failed"}, want: true},
			{name: "rejected", preset: Preset{Rating: "reject"}, want: true},
			{name: "kept", preset: Preset{Rating: "keep"}, want: false},
		}
		for _, tc := range tests {
			t.Run(tc.name, func(t *testing.T) {
				if got := tc.preset.Problem(); got != tc.want {
					t.Fatalf("Problem() = %v; want %v", got, tc.want)
				}
			})
		}
	})

	t.Run("scope", func(t *testing.T) {
		p := Preset{Path: "Reaction/Feedback/x.milk"}
		tests := []struct {
			name  string
			scope string
			want  bool
		}{
			{name: "everything", scope: "", want: true},
			{name: "family", scope: "Reaction", want: true},
			{name: "subfamily", scope: "Reaction/Feedback", want: true},
			{name: "other family", scope: "Drawing", want: false},
			{name: "name prefix", scope: "React", want: false},
		}
		for _, tc := range tests {
			t.Run(tc.name, func(t *testing.T) {
				if got := p.InScope(tc.scope); got != tc.want {
					t.Fatalf("InScope(%q) = %v; want %v", tc.scope, got, tc.want)
				}
			})
		}
	})

	t.Run("family", func(t *testing.T) {
		tests := []struct {
			name string
			path string
			want string
		}{
			{name: "family", path: "! Transition/x.milk", want: "! Transition"},
			{name: "subfamily", path: "Reaction/Feedback/x.milk", want: "Reaction"},
			{name: "library root", path: "top.milk", want: ""},
		}
		for _, tc := range tests {
			t.Run(tc.name, func(t *testing.T) {
				if got := (Preset{Path: tc.path}).Family(); got != tc.want {
					t.Fatalf("Family(%q) = %q; want %q", tc.path, got, tc.want)
				}
			})
		}
	})
}

func TestLoadLibrary(t *testing.T) {
	t.Run("profile and reviews", func(t *testing.T) {
		lib := testLibrary(t)
		if len(lib.Presets) != 4 {
			t.Fatalf("presets = %d; want 4", len(lib.Presets))
		}
		if got := lib.Families; len(got) != 2 || got[0] != "Drawing" || got[1] != "Reaction" {
			t.Fatalf("families = %v; want [Drawing Reaction]", got)
		}
		black, _ := lib.Get("Drawing/Trails/black.milk")
		if !black.Problem() || black.P95 != 5.5 {
			t.Fatalf("black = %+v; want a problem with p95 5.5", black)
		}
		rejected, _ := lib.Get("Reaction/Feedback/rejected.milk")
		if rejected.Rating != "reject" {
			t.Fatalf("rejected rating = %q; want reject", rejected.Rating)
		}
		if _, ok := lib.Get("Drawing/notes.txt"); ok {
			t.Fatal("non-preset file was loaded")
		}
	})
}

func testLibrary(t *testing.T) *Library {
	t.Helper()
	dir := t.TempDir()
	root := filepath.Join(dir, "Presets")
	for _, path := range []string{
		"Drawing/Trails/black.milk",
		"Drawing/Trails/good.milk",
		"Drawing/notes.txt",
		"Reaction/Feedback/good.milk",
		"Reaction/Feedback/rejected.milk",
	} {
		full := filepath.Join(root, path)
		if err := os.MkdirAll(filepath.Dir(full), 0o755); err != nil {
			t.Fatal(err)
		}
		if err := os.WriteFile(full, []byte("[preset00]\n"), 0o644); err != nil {
			t.Fatal(err)
		}
	}
	profile := filepath.Join(dir, "summaries.jsonl")
	summaries := `{"path":"Drawing/Trails/black.milk","status":"complete","flags":["mostly-black"],"timing":{"p95_ms":5.5}}
not json
{"path":"Drawing/Trails/good.milk","status":"complete","flags":[],"timing":{"p95_ms":8}}
`
	if err := os.WriteFile(profile, []byte(summaries), 0o644); err != nil {
		t.Fatal(err)
	}
	reviews := filepath.Join(dir, "reviews.json")
	if err := os.WriteFile(reviews, []byte(`{"abc":{"path":"Reaction/Feedback/rejected.milk","rating":"reject"}}`), 0o644); err != nil {
		t.Fatal(err)
	}
	lib, err := LoadLibrary(root, profile, reviews)
	if err != nil {
		t.Fatal(err)
	}
	return lib
}
