package main

import (
	"context"
	"flag"
	"io/fs"
	"log/slog"
	"net/http"
	"os"
	"os/signal"
	"path"
	"path/filepath"
	"regexp"
	"syscall"
	"time"

	"github.com/DEADBA5E/V1Z/web/server/library"
	"github.com/cockroachdb/errors"
)

var (
	daily     = regexp.MustCompile(`^/(acts|posters|presets|milkdrop|viz)/|^/(favicon-\d+|apple-touch-icon)\.png$`)
	immutable = regexp.MustCompile(`^/assets/`)
)

func main() {
	home, _ := os.UserHomeDir()
	addr := flag.String("addr", ":8000", "HTTP listen address")
	site := flag.String("site", "web/site/dist", "built site directory")
	data := flag.String("data", filepath.Join(home, ".local/share/deadv1z"), "directory for the downloaded preset library")
	libraryURL := flag.String("library-url", library.CreamOfTheCrop.URL, "preset library zip")
	librarySum := flag.String("library-sha256", library.CreamOfTheCrop.SHA256, "preset library zip checksum")
	flag.Parse()

	lib := library.New(*data, library.Source{SHA256: *librarySum, URL: *libraryURL}, &http.Client{Timeout: 10 * time.Minute})
	defer lib.Close()
	server := &http.Server{Addr: *addr, Handler: handler(os.DirFS(*site), lib), ReadHeaderTimeout: 10 * time.Second}

	ctx, stop := signal.NotifyContext(context.Background(), os.Interrupt, syscall.SIGTERM)
	defer stop()
	stopped := make(chan struct{})
	go func() {
		defer close(stopped)
		<-ctx.Done()
		shutdown, cancel := context.WithTimeout(context.Background(), 5*time.Second)
		defer cancel()
		_ = server.Shutdown(shutdown)
	}()
	slog.Info("deadv1z", "addr", *addr, "site", *site, "data", *data)
	if err := server.ListenAndServe(); err != nil && !errors.Is(err, http.ErrServerClosed) {
		slog.Error("deadv1z", "error", err)
		os.Exit(1)
	}
	<-stopped
}

func handler(site fs.FS, lib http.Handler) http.Handler {
	mux := http.NewServeMux()
	mux.Handle("GET /library/", http.StripPrefix("/library", lib))
	files := http.FileServerFS(pages{site})
	mux.Handle("GET /", http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		files.ServeHTTP(&cacheWriter{ResponseWriter: w, value: cacheControl(r.URL.Path)}, r)
	}))
	return mux
}

func cacheControl(p string) string {
	switch {
	case immutable.MatchString(p):
		return "public, max-age=31536000, immutable"
	case daily.MatchString(p):
		return "public, max-age=86400"
	default:
		return "no-cache"
	}
}

type cacheWriter struct {
	http.ResponseWriter
	value       string
	wroteHeader bool
}

func (w *cacheWriter) WriteHeader(code int) {
	if !w.wroteHeader {
		w.wroteHeader = true
		value := w.value
		if code >= http.StatusBadRequest {
			value = "no-cache"
		}
		w.Header().Set("Cache-Control", value)
	}
	w.ResponseWriter.WriteHeader(code)
}

func (w *cacheWriter) Write(b []byte) (int, error) {
	if !w.wroteHeader {
		w.WriteHeader(http.StatusOK)
	}
	return w.ResponseWriter.Write(b)
}

func (w *cacheWriter) Unwrap() http.ResponseWriter {
	return w.ResponseWriter
}

type pages struct{ fs.FS }

func (p pages) Open(name string) (fs.File, error) {
	f, err := p.FS.Open(name)
	if err != nil {
		return nil, err
	}
	info, err := f.Stat()
	if err != nil {
		f.Close()
		return nil, err
	}
	if !info.IsDir() {
		return f, nil
	}
	if _, err := fs.Stat(p.FS, path.Join(name, "index.html")); err != nil {
		f.Close()
		return nil, fs.ErrNotExist
	}
	return f, nil
}
