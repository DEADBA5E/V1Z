package main

import (
	"context"
	"net"
	"testing"
	"time"

	"github.com/DEADBA5E/L1NK/dbserver"
	"github.com/cockroachdb/errors"
)

type trackInfoHandler []dbserver.Item

func (h trackInfoHandler) Handle(_ context.Context, req dbserver.Message) (dbserver.Reply, error) {
	if req.Type != dbserver.TypeTrackInfo || h == nil {
		return dbserver.Reply{Menu: []dbserver.Item{}}, errors.New("no such track")
	}
	return dbserver.Reply{Menu: h}, nil
}

func dialDBServer(t *testing.T, h dbserver.Handler) *dbserver.Client {
	t.Helper()
	query, err := net.Listen("tcp4", "127.0.0.1:0")
	if err != nil {
		t.Fatal(err)
	}
	db, err := net.Listen("tcp4", "127.0.0.1:0")
	if err != nil {
		t.Fatal(err)
	}
	ctx, cancel := context.WithCancel(context.Background())
	done := make(chan error, 1)
	go func() { done <- (&dbserver.Server{Device: 17, Handler: h}).Serve(ctx, query, db) }()
	c, err := dbserver.DialQuery("127.0.0.1", query.Addr().(*net.TCPAddr).Port, 7, time.Second)
	if err != nil {
		cancel()
		t.Fatal(err)
	}
	t.Cleanup(func() {
		_ = c.Close()
		cancel()
		<-done
	})
	return c
}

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

	t.Run("late title", func(t *testing.T) {
		o := NewOnair("http://127.0.0.1:1", 7, &Renderer{}, nil)
		deck := onairDeck{Device: 4, Master: true, Slot: "sd", Source: 4, TrackID: 3056}
		o.trackKey = trackKey(&deck)
		o.track = &Track{Artwork: []byte{1}, Key: o.trackKey, Title: "Track 3056"}
		o.cache[o.trackKey] = o.track
		deck.Title, deck.Artist = "Goodbye", "Erol Alkan"
		o.apply(onairState{NowPlaying: []onairDeck{deck}})
		if o.track.Title != "Goodbye" || o.track.Artist != "Erol Alkan" || len(o.track.Artwork) != 1 {
			t.Fatalf("track = %+v; want the late title with the artwork kept", o.track)
		}
		if o.cache[o.trackKey] != o.track {
			t.Fatal("cache still holds the placeholder title")
		}
	})

	t.Run("late title while loading", func(t *testing.T) {
		o := NewOnair("http://127.0.0.1:1", 7, &Renderer{}, nil)
		previous := &Track{Artwork: []byte{1}, Key: "4/sd/1", Title: "Previous"}
		o.track = previous
		deck := onairDeck{Artist: "Erol Alkan", Device: 4, Master: true, Slot: "sd", Source: 4, Title: "Goodbye", TrackID: 3056}
		o.trackKey = trackKey(&deck)
		o.apply(onairState{NowPlaying: []onairDeck{deck}})
		if o.track != previous || previous.Title != "Previous" {
			t.Fatalf("track = %+v; want the previous track untouched until the new one loads", o.track)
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

	t.Run("track file", func(t *testing.T) {
		tests := []struct {
			handler trackInfoHandler
			name    string
			want    string
		}{
			{handler: trackInfoHandler{{ID: 1, Type: itemTitle}, {ID: 9, Label: "/Users/dj/Music/Cover Song.mp3", Number: 1234, Type: itemPath}}, name: "path", want: "/Users/dj/Music/Cover Song.mp3"},
			{handler: trackInfoHandler{{ID: 1, Type: itemTitle}, {ID: 9, Label: "Contents/relative.mp3", Type: itemPath}}, name: "relative path"},
			{handler: trackInfoHandler{{ID: 1, Type: itemTitle}}, name: "no path"},
			{name: "unknown track"},
		}
		for _, tc := range tests {
			t.Run(tc.name, func(t *testing.T) {
				c := dialDBServer(t, tc.handler)
				if got := trackFile(c, dbserver.Rmst(7, 2, 4, 1), 42); got != tc.want {
					t.Fatalf("trackFile = %q; want %q", got, tc.want)
				}
			})
		}
	})
}
