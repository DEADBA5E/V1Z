package main

import (
	"context"
	"flag"
	"io/fs"
	"log/slog"
	"net"
	"net/http"
	"os"
	"os/signal"
	"path"
	"path/filepath"
	"regexp"
	"strings"
	"syscall"
	"time"

	"github.com/DEADBA5E/V1Z/web/server/library"
	"github.com/DEADBA5E/V1Z/web/server/relay"
	"github.com/cockroachdb/errors"
)

var (
	daily     = regexp.MustCompile(`^/(acts|milkdrop|native|posters|presets|viz)/|^/(favicon-\d+|apple-touch-icon)\.png$`)
	immutable = regexp.MustCompile(`^/assets/`)
)

func main() {
	home, _ := os.UserHomeDir()
	addr := flag.String("addr", ":8000", "HTTP listen address")
	site := flag.String("site", "web/site/dist", "built site directory")
	data := flag.String("data", filepath.Join(home, ".local/share/deadv1z"), "directory for the downloaded preset library")
	libraryURL := flag.String("library-url", library.CreamOfTheCrop.URL, "preset library zip")
	librarySum := flag.String("library-sha256", library.CreamOfTheCrop.SHA256, "preset library zip checksum")
	canonical := flag.String("canonical", "https://deadv1z.com", "origin that -redirect-from hosts are sent to")
	from := flag.String("redirect-from", "vizlab.app,www.vizlab.app,www.deadv1z.com", "comma-separated hosts to redirect to -canonical")
	origins := flag.String("remote-origins", "deadv1z.com,localhost:*,127.0.0.1:*", "comma-separated page hosts allowed to open phone remote rooms")
	rooms := flag.Int("remote-rooms", 1000, "most phone remote rooms open at once")
	flag.Parse()

	lib := library.New(*data, library.Source{SHA256: *librarySum, URL: *libraryURL}, &http.Client{Timeout: 10 * time.Minute})
	defer lib.Close()
	remote := relay.New(strings.Split(*origins, ","), *rooms, 2*time.Minute)
	server := &http.Server{Addr: *addr, Handler: redirect(*canonical, strings.Split(*from, ","), handler(os.DirFS(*site), lib, remote)), ReadHeaderTimeout: 10 * time.Second}
	server.RegisterOnShutdown(remote.Close)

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

func handler(site fs.FS, lib http.Handler, remote *relay.Relay) http.Handler {
	mux := http.NewServeMux()
	mux.Handle("GET /library/", http.StripPrefix("/library", lib))
	mux.HandleFunc("GET /relay/host", remote.Host)
	mux.HandleFunc("GET /relay/join/{room}", remote.Join)
	files := http.FileServerFS(pages{site})
	mux.Handle("GET /", http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		files.ServeHTTP(&cacheWriter{ResponseWriter: w, value: cacheControl(r.URL.Path)}, r)
	}))
	return mux
}

func redirect(origin string, hosts []string, next http.Handler) http.Handler {
	moved := map[string]bool{}
	for _, h := range hosts {
		if h = strings.ToLower(strings.TrimSpace(h)); h != "" {
			moved[h] = true
		}
	}
	return http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		if !moved[requestHost(r)] {
			next.ServeHTTP(w, r)
			return
		}
		w.Header().Set("Cache-Control", "private, max-age=86400")
		w.Header().Add("Vary", "X-Forwarded-Host")
		http.Redirect(w, r, strings.TrimSuffix(origin, "/")+r.URL.RequestURI(), http.StatusMovedPermanently)
	})
}

func requestHost(r *http.Request) string {
	host, _, _ := strings.Cut(r.Header.Get("X-Forwarded-Host"), ",")
	if host = strings.TrimSpace(host); host == "" {
		host = r.Host
	}
	if h, _, err := net.SplitHostPort(host); err == nil {
		host = h
	}
	return strings.ToLower(host)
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
