package main

import (
	"net/http"
	"net/http/httptest"
	"testing"
	"testing/fstest"
	"time"

	"github.com/DEADBA5E/V1Z/web/server/relay"
)

func TestHandler(t *testing.T) {
	site := fstest.MapFS{
		"acts/a.jpg":         {Data: []byte("act")},
		"assets/app-1234.js": {Data: []byte("js")},
		"index.html":         {Data: []byte("home")},
		"play/index.html":    {Data: []byte("play")},
	}
	lib := http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) { _, _ = w.Write([]byte("library " + r.URL.Path)) })
	h := handler(site, lib, relay.New(nil, 1, time.Second))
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
	t.Run("redirect", func(t *testing.T) {
		h := redirect("https://deadv1z.com", []string{"vizlab.app", "www.vizlab.app", "www.deadv1z.com"}, h)
		tests := []struct {
			forwarded string
			host      string
			location  string
			name      string
			path      string
		}{
			{forwarded: "vizlab.app", host: "deadv1z.exe.xyz:8000", location: "https://deadv1z.com/play/?all", name: "old domain behind the proxy", path: "/play/?all"},
			{forwarded: "vizlab.app, deadv1z.exe.xyz", host: "deadv1z.exe.xyz:8000", location: "https://deadv1z.com/", name: "old domain behind two proxies", path: "/"},
			{host: "WWW.vizlab.app:443", location: "https://deadv1z.com/", name: "old www domain", path: "/"},
			{forwarded: "www.deadv1z.com", host: "deadv1z.exe.xyz:8000", location: "https://deadv1z.com/library/index.json", name: "canonical www", path: "/library/index.json"},
			{forwarded: "deadv1z.com", host: "deadv1z.exe.xyz:8000", name: "canonical domain", path: "/"},
			{host: "localhost:8000", name: "local", path: "/"},
		}
		for _, tc := range tests {
			t.Run(tc.name, func(t *testing.T) {
				req := httptest.NewRequest(http.MethodGet, tc.path, nil)
				req.Host = tc.host
				if tc.forwarded != "" {
					req.Header.Set("X-Forwarded-Host", tc.forwarded)
				}
				rec := httptest.NewRecorder()
				h.ServeHTTP(rec, req)
				if tc.location == "" {
					if rec.Code != http.StatusOK {
						t.Fatalf("status = %d; want %d", rec.Code, http.StatusOK)
					}
					return
				}
				if rec.Code != http.StatusMovedPermanently || rec.Header().Get("Location") != tc.location {
					t.Fatalf("got %d %q; want %d %q", rec.Code, rec.Header().Get("Location"), http.StatusMovedPermanently, tc.location)
				}
				if rec.Header().Get("Cache-Control") != "private, max-age=86400" || rec.Header().Get("Vary") != "X-Forwarded-Host" {
					t.Fatalf("Cache-Control %q, Vary %q; want a private response that varies on X-Forwarded-Host", rec.Header().Get("Cache-Control"), rec.Header().Get("Vary"))
				}
			})
		}
	})
}
