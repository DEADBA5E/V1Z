package main

import (
	"net/http"
	"net/http/httptest"
	"strings"
	"testing"
)

func testAPI(t *testing.T) http.Handler {
	t.Helper()
	show := testShow(t)
	onair := NewOnair("http://127.0.0.1:1", 7, &Renderer{}, show)
	api := &API{audio: NewAudio("", &Renderer{}, onair), lib: show.lib, onair: onair, r: &Renderer{}, show: show}
	return api.Handler()
}

func TestAPI(t *testing.T) {
	t.Run("post content type", func(t *testing.T) {
		tests := []struct {
			contentType string
			name        string
			want        int
		}{
			{contentType: "application/json", name: "json", want: http.StatusOK},
			{contentType: "application/json; charset=utf-8", name: "json with charset", want: http.StatusOK},
			{contentType: "text/plain", name: "text", want: http.StatusUnsupportedMediaType},
			{contentType: "", name: "missing", want: http.StatusUnsupportedMediaType},
		}
		for _, tc := range tests {
			t.Run(tc.name, func(t *testing.T) {
				req := httptest.NewRequest(http.MethodPost, "/api/settings", strings.NewReader(`{"blackout":true}`))
				if tc.contentType != "" {
					req.Header.Set("Content-Type", tc.contentType)
				}
				rec := httptest.NewRecorder()
				testAPI(t).ServeHTTP(rec, req)
				if rec.Code != tc.want {
					t.Fatalf("status = %d; want %d", rec.Code, tc.want)
				}
			})
		}
	})

	t.Run("snapshot width", func(t *testing.T) {
		tests := []struct {
			name  string
			query string
			want  int
		}{
			{name: "huge", query: "99999", want: 3840},
			{name: "missing", query: "", want: 960},
			{name: "negative", query: "-5", want: 64},
			{name: "normal", query: "1280", want: 1280},
			{name: "not a number", query: "abc", want: 960},
			{name: "tiny", query: "1", want: 64},
		}
		for _, tc := range tests {
			t.Run(tc.name, func(t *testing.T) {
				if got := snapshotWidth(tc.query); got != tc.want {
					t.Fatalf("snapshotWidth(%q) = %d; want %d", tc.query, got, tc.want)
				}
			})
		}
	})

	t.Run("snapshot without frame", func(t *testing.T) {
		rec := httptest.NewRecorder()
		testAPI(t).ServeHTTP(rec, httptest.NewRequest(http.MethodGet, "/api/snapshot.jpg?w=1", nil))
		if rec.Code != http.StatusServiceUnavailable {
			t.Fatalf("status = %d; want 503 from the stub renderer", rec.Code)
		}
	})

	t.Run("unknown favorite", func(t *testing.T) {
		req := httptest.NewRequest(http.MethodPost, "/api/favorite", strings.NewReader(`{"path":"Nope/x.milk","on":true}`))
		req.Header.Set("Content-Type", "application/json")
		rec := httptest.NewRecorder()
		testAPI(t).ServeHTTP(rec, req)
		if rec.Code != http.StatusNotFound {
			t.Fatalf("status = %d; want 404", rec.Code)
		}
	})

	t.Run("unknown preset", func(t *testing.T) {
		req := httptest.NewRequest(http.MethodPost, "/api/preset", strings.NewReader(`{"path":"Nope/x.milk"}`))
		req.Header.Set("Content-Type", "application/json")
		rec := httptest.NewRecorder()
		testAPI(t).ServeHTTP(rec, req)
		if rec.Code != http.StatusNotFound {
			t.Fatalf("status = %d; want 404", rec.Code)
		}
	})
}
