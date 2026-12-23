package library

import (
	"archive/zip"
	"bytes"
	"compress/gzip"
	"context"
	"crypto/sha256"
	"encoding/hex"
	"encoding/json"
	"fmt"
	"io"
	"io/fs"
	"log/slog"
	"net/http"
	"os"
	"path"
	"path/filepath"
	"slices"
	"strconv"
	"strings"
	"sync"
	"time"

	"github.com/cockroachdb/errors"
)

const (
	cacheControl = "public, max-age=86400"
	loadTimeout  = 10 * time.Minute
	maxEntry     = 8 << 20
	retryAfter   = 30 * time.Second
)

type Source struct {
	SHA256 string
	URL    string
}

var CreamOfTheCrop = Source{
	SHA256: "14fbb36022a44793ad9fa9d95ca857b017b0c50f14c374618f61ef3596b2f0d5",
	URL:    "https://dammit.nl/images/content/milkdrop/creamofthecrop_20200216.zip",
}

type Index struct {
	Presets  []string `json:"presets"`
	Textures []string `json:"textures"`
}

type Library struct {
	client  *http.Client
	err     error
	failed  time.Time
	loading chan struct{}
	mu      sync.Mutex
	pack    *pack
	path    string
	source  Source
}

type pack struct {
	archive  *zip.ReadCloser
	files    map[string]*zip.File
	gzIndex  []byte
	index    []byte
	modified time.Time
	presets  int
}

func New(dir string, source Source, client *http.Client) *Library {
	return &Library{client: client, path: filepath.Join(dir, path.Base(source.URL)), source: source}
}

func (l *Library) Close() error {
	l.mu.Lock()
	defer l.mu.Unlock()
	if l.pack == nil {
		return nil
	}
	err := l.pack.archive.Close()
	l.pack = nil
	return err
}

func (l *Library) ServeHTTP(w http.ResponseWriter, r *http.Request) {
	p, err := l.open(r.Context())
	if err != nil {
		if r.Context().Err() == nil {
			w.Header().Set("Retry-After", fmt.Sprint(int(retryAfter.Seconds())))
			http.Error(w, "preset library unavailable", http.StatusServiceUnavailable)
		}
		return
	}
	name := strings.TrimPrefix(r.URL.Path, "/")
	if name == "index.json" {
		w.Header().Set("Cache-Control", cacheControl)
		p.serveIndex(w, r)
		return
	}
	f := p.files[name]
	if f == nil {
		http.NotFound(w, r)
		return
	}
	data, err := read(f)
	if err != nil {
		slog.Warn("library entry", "name", f.Name, "error", err)
		http.Error(w, "unreadable library entry", http.StatusInternalServerError)
		return
	}
	w.Header().Set("Cache-Control", cacheControl)
	http.ServeContent(w, r, path.Base(name), f.Modified, bytes.NewReader(data))
}

func (p *pack) serveIndex(w http.ResponseWriter, r *http.Request) {
	w.Header().Set("Content-Type", "application/json")
	w.Header().Set("Vary", "Accept-Encoding")
	body := p.index
	if acceptsGzip(r.Header.Get("Accept-Encoding")) {
		w.Header().Set("Content-Encoding", "gzip")
		body = p.gzIndex
	}
	http.ServeContent(w, r, "", p.modified, bytes.NewReader(body))
}

func acceptsGzip(header string) bool {
	for part := range strings.SplitSeq(header, ",") {
		coding, params, _ := strings.Cut(part, ";")
		if !strings.EqualFold(strings.TrimSpace(coding), "gzip") {
			continue
		}
		q, ok := strings.CutPrefix(strings.ReplaceAll(strings.TrimSpace(params), " ", ""), "q=")
		if !ok {
			return true
		}
		v, err := strconv.ParseFloat(q, 64)
		return err == nil && v > 0
	}
	return false
}

func (l *Library) open(ctx context.Context) (*pack, error) {
	l.mu.Lock()
	if l.pack != nil {
		p := l.pack
		l.mu.Unlock()
		return p, nil
	}
	if l.loading == nil {
		if l.err != nil && time.Since(l.failed) < retryAfter {
			err := l.err
			l.mu.Unlock()
			return nil, err
		}
		l.loading = make(chan struct{})
		go l.load()
	}
	loading := l.loading
	l.mu.Unlock()
	select {
	case <-loading:
	case <-ctx.Done():
		return nil, ctx.Err()
	}
	l.mu.Lock()
	defer l.mu.Unlock()
	if l.pack != nil {
		return l.pack, nil
	}
	if l.err != nil {
		return nil, l.err
	}
	return nil, errors.New("preset library unavailable")
}

func (l *Library) load() {
	ctx, cancel := context.WithTimeout(context.Background(), loadTimeout)
	defer cancel()
	started := time.Now()
	var p *pack
	err := l.fetch(ctx)
	if err == nil {
		p, err = openPack(l.path)
	}
	l.mu.Lock()
	defer l.mu.Unlock()
	l.pack, l.err = p, err
	if err != nil {
		l.failed = time.Now()
		slog.Warn("preset library", "source", l.source.URL, "error", err)
	} else {
		slog.Info("preset library", "path", l.path, "presets", p.presets, "took", time.Since(started).Round(time.Millisecond))
	}
	close(l.loading)
	l.loading = nil
}

func (l *Library) fetch(ctx context.Context) error {
	if sum, err := fileSum(l.path); err == nil && sum == l.source.SHA256 {
		return nil
	}
	if err := os.MkdirAll(filepath.Dir(l.path), 0o755); err != nil {
		return err
	}
	req, err := http.NewRequestWithContext(ctx, http.MethodGet, l.source.URL, nil)
	if err != nil {
		return errors.Wrap(err, "library request")
	}
	resp, err := l.client.Do(req)
	if err != nil {
		return err
	}
	defer resp.Body.Close()
	if resp.StatusCode != http.StatusOK {
		return errors.Newf("download %s: %s", l.source.URL, resp.Status)
	}
	part, err := os.CreateTemp(filepath.Dir(l.path), filepath.Base(l.path)+".*.part")
	if err != nil {
		return err
	}
	defer os.Remove(part.Name())
	hash := sha256.New()
	_, err = io.Copy(io.MultiWriter(part, hash), resp.Body)
	if closeErr := part.Close(); err == nil {
		err = closeErr
	}
	if err != nil {
		return errors.Wrapf(err, "download %s", l.source.URL)
	}
	if sum := hex.EncodeToString(hash.Sum(nil)); sum != l.source.SHA256 {
		return errors.Newf("download %s: sha256 %s, want %s", l.source.URL, sum, l.source.SHA256)
	}
	return os.Rename(part.Name(), l.path)
}

func fileSum(name string) (string, error) {
	f, err := os.Open(name)
	if err != nil {
		return "", err
	}
	defer f.Close()
	hash := sha256.New()
	if _, err := io.Copy(hash, f); err != nil {
		return "", err
	}
	return hex.EncodeToString(hash.Sum(nil)), nil
}

func openPack(name string) (*pack, error) {
	archive, err := zip.OpenReader(name)
	if err != nil {
		return nil, err
	}
	info, err := os.Stat(name)
	if err != nil {
		archive.Close()
		return nil, err
	}
	p := &pack{archive: archive, files: map[string]*zip.File{}, modified: info.ModTime()}
	var index Index
	for _, f := range archive.File {
		if f.FileInfo().IsDir() || !fs.ValidPath(f.Name) || f.UncompressedSize64 > maxEntry {
			continue
		}
		ext := strings.ToLower(path.Ext(f.Name))
		if rel, ok := strings.CutPrefix(f.Name, "Presets/"); ok {
			name := strings.TrimSuffix(rel, path.Ext(rel))
			switch ext {
			case ".milk":
				p.files["presets/"+name+ext] = f
				index.Presets = append(index.Presets, name)
			case ".jpg":
				p.files["thumbs/"+name+ext] = f
			}
		} else if rel, ok := strings.CutPrefix(f.Name, "Textures/"); ok && !strings.Contains(rel, "/") && !strings.HasPrefix(rel, ".") {
			p.files["textures/"+rel] = f
			index.Textures = append(index.Textures, rel)
		}
	}
	slices.Sort(index.Presets)
	p.presets = len(index.Presets)
	slices.Sort(index.Textures)
	if p.index, err = json.Marshal(index); err != nil {
		archive.Close()
		return nil, err
	}
	var gz bytes.Buffer
	zw := gzip.NewWriter(&gz)
	_, _ = zw.Write(p.index)
	_ = zw.Close()
	p.gzIndex = gz.Bytes()
	return p, nil
}

func read(f *zip.File) ([]byte, error) {
	rc, err := f.Open()
	if err != nil {
		return nil, err
	}
	defer rc.Close()
	return io.ReadAll(io.LimitReader(rc, maxEntry))
}
