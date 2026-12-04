package main

import (
	"os"
	"path/filepath"
	"slices"
	"testing"
	"time"
)

func testShow(t *testing.T) *Show {
	t.Helper()
	return NewShow(testLibrary(t), &Renderer{}, filepath.Join(t.TempDir(), "state.json"))
}

func paths(presets []Preset) []string {
	var out []string
	for _, p := range presets {
		out = append(out, p.Path)
	}
	return out
}

func TestShow(t *testing.T) {
	t.Run("candidates", func(t *testing.T) {
		tests := []struct {
			name  string
			patch string
			want  []string
		}{
			{name: "skip problems", patch: `{}`, want: []string{"Drawing/Trails/good.milk", "Reaction/Feedback/good.milk"}},
			{name: "everything", patch: `{"skipProblems":false}`, want: []string{"Drawing/Trails/black.milk", "Drawing/Trails/good.milk", "Reaction/Feedback/good.milk", "Reaction/Feedback/rejected.milk"}},
			{name: "family", patch: `{"scope":"Reaction"}`, want: []string{"Reaction/Feedback/good.milk"}},
			{name: "favorites", patch: `{"scope":"@favorites","favorites":["Drawing/Trails/good.milk"]}`, want: []string{"Drawing/Trails/good.milk"}},
		}
		for _, tc := range tests {
			t.Run(tc.name, func(t *testing.T) {
				s := testShow(t)
				if err := s.Patch([]byte(tc.patch)); err != nil {
					t.Fatal(err)
				}
				if got := paths(s.candidatesLocked()); !slices.Equal(got, tc.want) {
					t.Fatalf("candidates = %v; want %v", got, tc.want)
				}
			})
		}
	})

	t.Run("patch limits", func(t *testing.T) {
		tests := []struct {
			check func(Settings) bool
			name  string
			patch string
		}{
			{check: func(s Settings) bool { return s.ArtEffect == "vinyl" }, name: "artwork effect", patch: `{"artEffect":"vinyl"}`},
			{check: func(s Settings) bool { return s.ArtOpacity == 1 && s.ArtWarp == 0 }, name: "artwork limits", patch: `{"artOpacity":4,"artWarp":-1}`},
			{check: func(s Settings) bool { return s.ArtEffect == "off" }, name: "unknown artwork effect", patch: `{"artEffect":"lava"}`},
			{check: func(s Settings) bool { return s.Interval == 2 }, name: "interval floor", patch: `{"interval":0}`},
			{check: func(s Settings) bool { return s.Grade == 1 }, name: "grade ceiling", patch: `{"grade":3}`},
			{check: func(s Settings) bool { return s.GradeMode == "luma" }, name: "unknown grade mode", patch: `{"gradeMode":"sepia"}`},
			{check: func(s Settings) bool { return s.GradeMode == "hue" }, name: "hue grade mode", patch: `{"gradeMode":"hue"}`},
			{check: func(s Settings) bool { return s.Transition == 20 }, name: "transition ceiling", patch: `{"transition":99}`},
		}
		for _, tc := range tests {
			t.Run(tc.name, func(t *testing.T) {
				s := testShow(t)
				if err := s.Patch([]byte(tc.patch)); err != nil {
					t.Fatal(err)
				}
				if got := s.State().Settings; !tc.check(got) {
					t.Fatalf("settings after %s = %+v", tc.patch, got)
				}
			})
		}
	})

	t.Run("look", func(t *testing.T) {
		tests := []struct {
			effect string
			name   string
			want   int
		}{
			{effect: "off", name: "off", want: 0},
			{effect: "dvd", name: "dvd", want: 3},
			{effect: "ascii", name: "ascii", want: 5},
			{effect: "", name: "missing", want: 0},
		}
		for _, tc := range tests {
			t.Run(tc.name, func(t *testing.T) {
				if got := (Settings{ArtEffect: tc.effect}).look().Effect; got != tc.want {
					t.Fatalf("look(%q).Effect = %d; want %d", tc.effect, got, tc.want)
				}
			})
		}
	})

	t.Run("persist", func(t *testing.T) {
		s := testShow(t)
		if !s.Load("Reaction/Feedback/good.milk") {
			t.Fatal("Load failed")
		}
		if err := s.Patch([]byte(`{"blackout":true,"interval":30}`)); err != nil {
			t.Fatal(err)
		}
		again := NewShow(s.lib, &Renderer{}, s.stateFile)
		st := again.State()
		if st.Settings.Interval != 30 || st.Settings.Blackout {
			t.Fatalf("restored settings = %+v; want interval 30 and no blackout", st.Settings)
		}
		if _, err := os.Stat(s.stateFile); err != nil {
			t.Fatal(err)
		}
		again.Start()
		if st := again.State(); st.Current == nil || st.Current.Path != "Reaction/Feedback/good.milk" {
			t.Fatalf("current = %+v; want the saved preset", st.Current)
		}
	})

	t.Run("prev", func(t *testing.T) {
		s := testShow(t)
		s.Load("Drawing/Trails/good.milk")
		s.Load("Reaction/Feedback/good.milk")
		s.Prev()
		if got := s.State().Current.Path; got != "Drawing/Trails/good.milk" {
			t.Fatalf("after Prev current = %q; want Drawing/Trails/good.milk", got)
		}
	})

	t.Run("unknown preset", func(t *testing.T) {
		if testShow(t).Load("Nope/x.milk") {
			t.Fatal("Load accepted an unknown preset")
		}
	})

	t.Run("tick", func(t *testing.T) {
		tests := []struct {
			beatInBar int
			name      string
			playing   bool
			wait      time.Duration
			want      bool
		}{
			{beatInBar: 1, name: "too soon", playing: true, wait: time.Second, want: false},
			{beatInBar: 3, name: "stopped", playing: false, wait: time.Minute, want: true},
			{beatInBar: 3, name: "waits for downbeat", playing: true, wait: time.Minute, want: false},
			{beatInBar: 1, name: "downbeat", playing: true, wait: time.Minute, want: true},
		}
		for _, tc := range tests {
			t.Run(tc.name, func(t *testing.T) {
				s := testShow(t)
				s.Load("Drawing/Trails/good.milk")
				s.Tick(s.changedAt.Add(tc.wait), tc.playing, tc.beatInBar)
				if got := s.State().Current.Path != "Drawing/Trails/good.milk"; got != tc.want {
					t.Fatalf("advanced = %v; want %v", got, tc.want)
				}
			})
		}
	})

	t.Run("failed take", func(t *testing.T) {
		tests := []struct {
			name string
			take func(*Show)
		}{
			{name: "load", take: func(s *Show) { s.Load("Reaction/Feedback/good.milk") }},
			{name: "prev", take: func(s *Show) { s.Load("Reaction/Feedback/good.milk"); s.Prev() }},
		}
		for _, tc := range tests {
			t.Run(tc.name, func(t *testing.T) {
				s := testShow(t)
				s.Load("Drawing/Trails/black.milk")
				s.presetResult(s.lib.Abs("Drawing/Trails/black.milk"), true, "", 3)
				tc.take(s)
				failed := s.State().Current.Path
				s.presetResult(s.lib.Abs(failed), false, "bad shader", 3)
				if got := s.State().Current.Path; got != "Drawing/Trails/black.milk" {
					t.Fatalf("after a failed take current = %q; want the preset on screen", got)
				}
				if slices.Contains(s.history, "Drawing/Trails/black.milk") {
					t.Fatal("the preset on screen is still in history, so Prev would reload it")
				}
			})
		}
	})

	t.Run("failed start", func(t *testing.T) {
		s := testShow(t)
		s.Load("Drawing/Trails/good.milk")
		s.presetResult(s.lib.Abs("Drawing/Trails/good.milk"), false, "bad shader", 3)
		if got := s.State().Current.Path; got == "Drawing/Trails/good.milk" {
			t.Fatal("current still names the preset that failed with nothing on screen")
		}
	})

	t.Run("failed skipped without skip problems", func(t *testing.T) {
		s := testShow(t)
		if err := s.Patch([]byte(`{"skipProblems":false}`)); err != nil {
			t.Fatal(err)
		}
		s.presetResult(s.lib.Abs("Drawing/Trails/black.milk"), false, "bad shader", 3)
		if slices.Contains(paths(s.candidatesLocked()), "Drawing/Trails/black.milk") {
			t.Fatal("failed preset is still a candidate")
		}
	})

	t.Run("failed preset", func(t *testing.T) {
		s := testShow(t)
		if err := s.Patch([]byte(`{"shuffle":false}`)); err != nil {
			t.Fatal(err)
		}
		s.Load("Drawing/Trails/good.milk")
		s.Tick(s.changedAt.Add(time.Minute), false, 0)
		failed := s.State().Current.Path
		s.presetResult(s.lib.Abs(failed), false, "bad shader", 3)
		st := s.State()
		if st.Current.Path == failed || st.LastError == "" {
			t.Fatalf("after failure current = %q, error %q; want a different preset and an error", st.Current.Path, st.LastError)
		}
		if slices.Contains(paths(s.candidatesLocked()), failed) {
			t.Fatal("failed preset is still a candidate")
		}
	})
}
