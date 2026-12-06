package main

import (
	"encoding/json"
	"fmt"
	"io"
	"mime"
	"net/http"
	"strconv"

	"github.com/DEADBA5E/V1Z/backend/engine"
	"github.com/cockroachdb/errors"
)

type API struct {
	audio  *Audio
	lib    *Library
	onair  *Onair
	r      *Renderer
	remote http.Handler
	show   *Show
}

type State struct {
	ShowState
	Audio   AudioState    `json:"audio"`
	Engine  engine.Status `json:"engine"`
	FPS     float64       `json:"fps"`
	Graded  bool          `json:"graded"`
	Palette []string      `json:"palette"`
	Track   TrackState    `json:"track"`
}

func (a *API) snapshot() State {
	st := State{Audio: a.audio.State(), Engine: a.r.EngineStatus(), FPS: a.r.FPS(), ShowState: a.show.State(), Track: a.onair.State()}
	colors, active := a.r.Palette()
	for _, c := range colors {
		st.Palette = append(st.Palette, fmt.Sprintf("#%02x%02x%02x", c[0], c[1], c[2]))
	}
	st.Graded = active
	return st
}

func (a *API) Handler() http.Handler {
	mux := http.NewServeMux()
	mux.HandleFunc("GET /api/engines", func(w http.ResponseWriter, r *http.Request) {
		writeJSON(w, a.engines())
	})
	mux.HandleFunc("POST /api/engine", func(w http.ResponseWriter, r *http.Request) {
		var body struct {
			ID string `json:"id"`
		}
		if err := json.NewDecoder(io.LimitReader(r.Body, 4096)).Decode(&body); err != nil {
			http.Error(w, err.Error(), 400)
			return
		}
		if err := a.selectEngine(body.ID); errors.Is(err, errNoEngines) {
			http.Error(w, err.Error(), 503)
			return
		} else if err != nil {
			http.Error(w, err.Error(), 400)
			return
		}
		a.state(w)
	})
	mux.HandleFunc("GET /api/state", func(w http.ResponseWriter, r *http.Request) {
		writeJSON(w, a.snapshot())
	})
	mux.HandleFunc("GET /api/snapshot.jpg", func(w http.ResponseWriter, r *http.Request) {
		width := snapshotWidth(r.URL.Query().Get("w"))
		b, ok := a.r.Snapshot(width, width*9/16)
		if !ok {
			http.Error(w, "no frame", http.StatusServiceUnavailable)
			return
		}
		w.Header().Set("Content-Type", "image/jpeg")
		w.Header().Set("Cache-Control", "no-store")
		_, _ = w.Write(b)
	})
	mux.HandleFunc("GET /api/presets", func(w http.ResponseWriter, r *http.Request) {
		writeJSON(w, a.lib.Presets)
	})
	mux.HandleFunc("GET /api/artwork", func(w http.ResponseWriter, r *http.Request) {
		b := a.onair.Artwork()
		if len(b) == 0 {
			http.NotFound(w, r)
			return
		}
		w.Header().Set("Content-Type", http.DetectContentType(b))
		w.Header().Set("Cache-Control", "no-store")
		_, _ = w.Write(b)
	})
	mux.HandleFunc("POST /api/preset", func(w http.ResponseWriter, r *http.Request) {
		var body struct {
			Path string `json:"path"`
		}
		if err := json.NewDecoder(io.LimitReader(r.Body, 1<<16)).Decode(&body); err != nil {
			http.Error(w, err.Error(), http.StatusBadRequest)
			return
		}
		if !a.show.Load(body.Path) {
			http.Error(w, "unknown preset", http.StatusNotFound)
			return
		}
		a.state(w)
	})
	mux.HandleFunc("POST /api/next", func(w http.ResponseWriter, r *http.Request) { a.show.Next(); a.state(w) })
	mux.HandleFunc("POST /api/prev", func(w http.ResponseWriter, r *http.Request) { a.show.Prev(); a.state(w) })
	mux.HandleFunc("POST /api/random", func(w http.ResponseWriter, r *http.Request) { a.show.Random(); a.state(w) })
	mux.HandleFunc("POST /api/settings", func(w http.ResponseWriter, r *http.Request) {
		b, err := io.ReadAll(io.LimitReader(r.Body, 1<<20))
		if err == nil {
			err = a.show.Patch(b)
		}
		if err != nil {
			http.Error(w, err.Error(), http.StatusBadRequest)
			return
		}
		a.state(w)
	})
	mux.HandleFunc("POST /api/favorite", func(w http.ResponseWriter, r *http.Request) {
		var body struct {
			On   bool   `json:"on"`
			Path string `json:"path"`
		}
		if err := json.NewDecoder(io.LimitReader(r.Body, 1<<16)).Decode(&body); err != nil {
			http.Error(w, err.Error(), http.StatusBadRequest)
			return
		}
		if !a.show.SetFavorite(body.Path, body.On) {
			http.Error(w, "unknown preset", http.StatusNotFound)
			return
		}
		a.state(w)
	})
	mux.HandleFunc("GET /healthz", func(w http.ResponseWriter, r *http.Request) { _, _ = io.WriteString(w, "ok\n") })
	if a.remote == nil {
		return jsonPosts(mux)
	}
	root := http.NewServeMux()
	root.Handle("/api/", jsonPosts(mux))
	root.Handle("/healthz", mux)
	root.Handle("/", a.remote)
	return root
}

// ! Browsers send text/plain and form POSTs cross-site without a preflight; requiring JSON stops those, though not DNS rebinding, since the API has no auth.

func snapshotWidth(query string) int {
	width, err := strconv.Atoi(query)
	if err != nil {
		width = 960
	}
	return min(max(width, 64), 3840)
}

func jsonPosts(next http.Handler) http.Handler {
	return http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		if r.Method == http.MethodPost {
			if mediaType, _, err := mime.ParseMediaType(r.Header.Get("Content-Type")); err != nil || mediaType != "application/json" {
				http.Error(w, "Content-Type must be application/json", http.StatusUnsupportedMediaType)
				return
			}
		}
		next.ServeHTTP(w, r)
	})
}

var errNoEngines = errors.New("engine control unavailable")

func (a *API) engines() []engine.Spec {
	if a.r.engines == nil {
		return []engine.Spec{}
	}
	specs := a.r.engines.Specs()
	for i := range specs {
		specs[i].Command = nil
		specs[i].Env = nil
	}
	return specs
}

func (a *API) selectEngine(id string) error {
	if a.r.engines == nil {
		return errNoEngines
	}
	return a.r.engines.Select(id)
}

func (a *API) state(w http.ResponseWriter) {
	writeJSON(w, a.snapshot())
}

func writeJSON(w http.ResponseWriter, v any) {
	w.Header().Set("Content-Type", "application/json")
	w.Header().Set("Cache-Control", "no-store")
	_ = json.NewEncoder(w).Encode(v)
}
