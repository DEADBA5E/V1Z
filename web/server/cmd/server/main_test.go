package main

import (
	"net/http"
	"net/http/httptest"
	"testing"
	"testing/fstest"
)

func TestHandler(t *testing.T) {
	site := fstest.MapFS{
		"acts/a.jpg":         {Data: []byte("act")},
		"assets/app-1234.js": {Data: []byte("js")},
		"index.html":         {Data: []byte("home")},
		"play/index.html":    {Data: []byte("play")},
	}
	lib := http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) { _, _ = w.Write([]byte("library " + r.URL.Path)) })
	h := handler(site, lib)
	t.Run("routes", func(t *testing.T) {
		tests := []struct {
			body  string
			cache string
			name  string
			path  string
			want  int
		}{
			{body: "home", cache: "no-cache", name: "home", path: "/", want: http.StatusOK},
			{body: "play", cache: "no-cache", name: "play page", path: "/play/", want: http.StatusOK},
			{name: "play without slash", path: "/play", want: http.StatusMovedPermanently},
			{body: "js", cache: "public, max-age=31536000, immutable", name: "hashed asset", path: "/assets/app-1234.js", want: http.StatusOK},
			{body: "act", cache: "public, max-age=86400", name: "daily asset", path: "/acts/a.jpg", want: http.StatusOK},
			{cache: "no-cache", name: "no directory listing", path: "/acts/", want: http.StatusNotFound},
			{cache: "no-cache", name: "missing asset", path: "/assets/gone-1234.js", want: http.StatusNotFound},
			{body: "library /index.json", name: "library", path: "/library/index.json", want: http.StatusOK},
		}
		for _, tc := range tests {
			t.Run(tc.name, func(t *testing.T) {
				rec := httptest.NewRecorder()
				h.ServeHTTP(rec, httptest.NewRequest(http.MethodGet, tc.path, nil))
				if rec.Code != tc.want {
					t.Fatalf("status = %d; want %d", rec.Code, tc.want)
				}
				if tc.body != "" && rec.Body.String() != tc.body {
					t.Fatalf("body = %q; want %q", rec.Body.String(), tc.body)
				}
				if tc.cache != "" && rec.Header().Get("Cache-Control") != tc.cache {
					t.Fatalf("Cache-Control = %q; want %q", rec.Header().Get("Cache-Control"), tc.cache)
				}
			})
		}
	})
}
