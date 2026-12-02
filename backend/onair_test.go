package main

import "testing"

func TestOnair(t *testing.T) {
	t.Run("featured", func(t *testing.T) {
		tests := []struct {
			name  string
			state onairState
			want  int
		}{
			{name: "nothing playing", state: onairState{}, want: 0},
			{name: "master", state: onairState{NowPlaying: []onairDeck{{Device: 2}, {Device: 3, Master: true}}}, want: 3},
			{name: "first", state: onairState{NowPlaying: []onairDeck{{Device: 4}, {Device: 1}}}, want: 4},
		}
		for _, tc := range tests {
			t.Run(tc.name, func(t *testing.T) {
				got := 0
				if d := featured(tc.state); d != nil {
					got = d.Device
				}
				if got != tc.want {
					t.Fatalf("featured deck = %d; want %d", got, tc.want)
				}
			})
		}
	})

	t.Run("track key", func(t *testing.T) {
		if got := trackKey(&onairDeck{Slot: "rekordbox", Source: 17, TrackID: 42}); got != "17/rekordbox/42" {
			t.Fatalf("trackKey = %q", got)
		}
	})

	t.Run("events", func(t *testing.T) {
		tests := []struct {
			event   string
			name    string
			payload string
			want    int
		}{
			{event: "change", name: "master beat", payload: `{"type":"beatTick","data":{"beatInBar":3,"device":3}}`, want: 3},
			{event: "change", name: "other deck beat", payload: `{"type":"beatTick","data":{"beatInBar":2,"device":4}}`, want: 0},
			{event: "change", name: "playhead", payload: `{"type":"playhead","data":{"beat":9,"device":3}}`, want: 0},
			{event: "change", name: "garbage", payload: `not json`, want: 0},
		}
		for _, tc := range tests {
			t.Run(tc.name, func(t *testing.T) {
				o := NewOnair("http://127.0.0.1:1", 7, &Renderer{}, nil)
				o.state.Master = 3
				o.state.NowPlaying = []onairDeck{{Device: 3, Master: true}}
				o.handle(tc.event, []byte(tc.payload))
				if _, got := o.Beat(); got != tc.want {
					t.Fatalf("beatInBar = %d; want %d", got, tc.want)
				}
			})
		}
	})

	t.Run("snapshot", func(t *testing.T) {
		o := NewOnair("http://127.0.0.1:1", 7, &Renderer{}, nil)
		o.handle("snapshot", []byte(`{"audio":{"recording":true,"startedAt":1000},"master":3,"masterBeatInBar":2,"nowPlaying":[{"device":3,"master":true,"bpm":128}],"tempo":128}`))
		st := o.State()
		if !st.Recording || !st.Playing || st.Tempo != 128 {
			t.Fatalf("state = %+v; want recording and playing at 128", st)
		}
		if _, beat := o.Beat(); beat != 2 {
			t.Fatalf("beatInBar = %d; want 2", beat)
		}
	})
}
