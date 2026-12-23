package library

import (
	"archive/zip"
	"bytes"
	"compress/gzip"
	"context"
	"crypto/sha256"
	"encoding/hex"
	"encoding/json"
	"io"
	"net/http"
	"net/http/httptest"
	"os"
	"path/filepath"
	"slices"
	"sync"
	"sync/atomic"
	"testing"
	"time"
)

type origin struct {
	hits atomic.Int32
	sum  string
	zip  []byte
}

func testOrigin(t *testing.T) (*origin, *httptest.Server) {
	t.Helper()
	var buf bytes.Buffer
	zw := zip.NewWriter(&buf)
	for name, body := range map[string]string{
		"../escape.milk":                     "escape",
		"Presets/! Transition/cut.milk":      "[preset00]\n",
		"Presets/.DS_Store":                  "junk",
		"Presets/Reaction/Feedback/Two.JPG":  "upper jpeg",
		"Presets/Reaction/Feedback/Two.MILK": "upper",
		"Presets/Reaction/Feedback/one.jpg":  "jpeg",
		"Presets/Reaction/Feedback/one.milk": "[preset00]\nzoom=1.01\n",
		"README.txt":                         "readme",
		"Textures/nested/skip.jpg":           "nested",
		"Textures/noise.jpg":                 "texture",
	} {
		w, err := zw.Create(name)
		if err != nil {
			t.Fatal(err)
		}
		_, _ = io.WriteString(w, body)
	}
	if err := zw.Close(); err != nil {
		t.Fatal(err)
	}
	sum := sha256.Sum256(buf.Bytes())
	o := &origin{sum: hex.EncodeToString(sum[:]), zip: buf.Bytes()}
	srv := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		o.hits.Add(1)
		_, _ = w.Write(o.zip)
	}))
	t.Cleanup(srv.Close)
	return o, srv
}

func testLibrary(t *testing.T, dir string, source Source) *Library {
	t.Helper()
	lib := New(dir, source, http.DefaultClient)
	t.Cleanup(func() { lib.Close() })
	return lib
}

func get(t *testing.T, h http.Handler, path string, header ...string) *httptest.ResponseRecorder {
	t.Helper()
	req := httptest.NewRequest(http.MethodGet, path, nil)
	for i := 0; i+1 < len(header); i += 2 {
		req.Header.Set(header[i], header[i+1])
	}
	rec := httptest.NewRecorder()
	h.ServeHTTP(rec, req)
	return rec
}

func TestLibrary(t *testing.T) {
	o, srv := testOrigin(t)
	source := Source{SHA256: o.sum, URL: srv.URL + "/pack.zip"}

	t.Run("serves entries", func(t *testing.T) {
		lib := testLibrary(t, t.TempDir(), source)
		tests := []struct {
			body string
			name string
			path string
			want int
		}{
			{body: "[preset00]\nzoom=1.01\n", name: "preset", path: "/presets/Reaction/Feedback/one.milk", want: http.StatusOK},
			{body: "jpeg", name: "thumbnail", path: "/thumbs/Reaction/Feedback/one.jpg", want: http.StatusOK},
			{body: "texture", name: "texture", path: "/textures/noise.jpg", want: http.StatusOK},
			{body: "upper", name: "uppercase preset extension", path: "/presets/Reaction/Feedback/Two.milk", want: http.StatusOK},
			{body: "upper jpeg", name: "uppercase thumbnail extension", path: "/thumbs/Reaction/Feedback/Two.jpg", want: http.StatusOK},
			{name: "nested texture", path: "/textures/nested/skip.jpg", want: http.StatusNotFound},
			{name: "outside presets", path: "/presets/../README.txt", want: http.StatusNotFound},
			{name: "missing", path: "/presets/Reaction/none.milk", want: http.StatusNotFound},
			{name: "escaping entry", path: "/presets/../escape.milk", want: http.StatusNotFound},
		}
		for _, tc := range tests {
			t.Run(tc.name, func(t *testing.T) {
				rec := get(t, lib, tc.path)
				if rec.Code != tc.want {
					t.Fatalf("status = %d; want %d", rec.Code, tc.want)
				}
				if tc.body != "" && rec.Body.String() != tc.body {
					t.Fatalf("body = %q; want %q", rec.Body.String(), tc.body)
				}
				if cached := rec.Header().Get("Cache-Control") != ""; cached != (tc.want == http.StatusOK) {
					t.Fatalf("Cache-Control = %q for status %d", rec.Header().Get("Cache-Control"), rec.Code)
				}
			})
		}
	})

	t.Run("index", func(t *testing.T) {
		lib := testLibrary(t, t.TempDir(), source)
		want := Index{Presets: []string{"! Transition/cut", "Reaction/Feedback/Two", "Reaction/Feedback/one"}, Textures: []string{"noise.jpg"}}
		tests := []struct {
			accept   string
			encoding string
			name     string
		}{
			{name: "plain"},
			{accept: "gzip, br", encoding: "gzip", name: "gzip"},
			{accept: "br, gzip;q=0.5", encoding: "gzip", name: "gzip weighted"},
			{accept: "gzip;q=0, br", name: "gzip refused"},
		}
		for _, tc := range tests {
			t.Run(tc.name, func(t *testing.T) {
				rec := get(t, lib, "/index.json", "Accept-Encoding", tc.accept)
				if got := rec.Header().Get("Content-Encoding"); got != tc.encoding {
					t.Fatalf("Content-Encoding = %q; want %q", got, tc.encoding)
				}
				var body io.Reader = rec.Body
				if tc.encoding == "gzip" {
					zr, err := gzip.NewReader(rec.Body)
					if err != nil {
						t.Fatal(err)
					}
					body = zr
				}
				var got Index
				if err := json.NewDecoder(body).Decode(&got); err != nil {
					t.Fatal(err)
				}
				if !slices.Equal(got.Presets, want.Presets) || !slices.Equal(got.Textures, want.Textures) {
					t.Fatalf("index = %+v; want %+v", got, want)
				}
			})
		}
	})

	t.Run("downloads once", func(t *testing.T) {
		start := o.hits.Load()
		lib := testLibrary(t, t.TempDir(), source)
		var wg sync.WaitGroup
		for range 8 {
			wg.Go(func() {
				if rec := get(t, lib, "/textures/noise.jpg"); rec.Code != http.StatusOK {
					t.Errorf("status = %d", rec.Code)
				}
			})
		}
		wg.Wait()
		if n := o.hits.Load() - start; n != 1 {
			t.Fatalf("downloads = %d; want 1", n)
		}
	})

	t.Run("reuses a verified download", func(t *testing.T) {
		dir := t.TempDir()
		if err := os.WriteFile(filepath.Join(dir, "pack.zip"), o.zip, 0o644); err != nil {
			t.Fatal(err)
		}
		start := o.hits.Load()
		if rec := get(t, testLibrary(t, dir, source), "/index.json"); rec.Code != http.StatusOK {
			t.Fatalf("status = %d", rec.Code)
		}
		if n := o.hits.Load() - start; n != 0 {
			t.Fatalf("downloads = %d; want 0", n)
		}
	})

	t.Run("replaces a corrupt download", func(t *testing.T) {
		dir := t.TempDir()
		if err := os.WriteFile(filepath.Join(dir, "pack.zip"), []byte("truncated"), 0o644); err != nil {
			t.Fatal(err)
		}
		if rec := get(t, testLibrary(t, dir, source), "/index.json"); rec.Code != http.StatusOK {
			t.Fatalf("status = %d", rec.Code)
		}
	})

	t.Run("checksum mismatch", func(t *testing.T) {
		dir := t.TempDir()
		lib := testLibrary(t, dir, Source{SHA256: "00", URL: source.URL})
		start := o.hits.Load()
		for range 2 {
			if rec := get(t, lib, "/index.json"); rec.Code != http.StatusServiceUnavailable || rec.Header().Get("Retry-After") == "" {
				t.Fatalf("status = %d, Retry-After %q", rec.Code, rec.Header().Get("Retry-After"))
			}
		}
		if n := o.hits.Load() - start; n != 1 {
			t.Fatalf("downloads = %d; want 1 until the retry delay passes", n)
		}
		if entries, _ := os.ReadDir(dir); len(entries) != 0 {
			t.Fatalf("left %d files behind", len(entries))
		}
	})

	t.Run("caller gives up while loading", func(t *testing.T) {
		release := make(chan struct{})
		slow := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
			<-release
			_, _ = w.Write(o.zip)
		}))
		t.Cleanup(slow.Close)
		t.Cleanup(func() { close(release) })
		lib := testLibrary(t, t.TempDir(), Source{SHA256: o.sum, URL: slow.URL + "/pack.zip"})
		ctx, cancel := context.WithTimeout(context.Background(), 20*time.Millisecond)
		defer cancel()
		if _, err := lib.open(ctx); err == nil {
			t.Fatal("open succeeded before the download finished")
		}
	})
}
