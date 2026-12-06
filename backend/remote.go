package main

import (
	"context"
	"encoding/json"
	"log/slog"
	"net"
	"net/http"
	"net/url"
	"path"
	"reflect"
	"strings"
	"time"

	"github.com/doors-dev/doors"
	"github.com/doors-dev/gox"
	"rsc.io/qr"
)

type RemoteState struct {
	Artist     string
	Candidates int
	Engine     RemoteEngine
	Families   []string
	Favorite   bool
	Preset     string
	Recording  bool
	Settings   Settings
	Title      string
	Total      int
}

type RemoteEngine struct {
	Active    string
	LastError string
	Pending   bool
	Selected  string
}

type Remote struct {
	api   *API
	state doors.Source[RemoteState]
}

func NewRemote(api *API) *Remote {
	return &Remote{
		api: api,
		state: doors.NewSourceEqual(api.remoteState(), func(a, b RemoteState) bool {
			return reflect.DeepEqual(a, b)
		}),
	}
}

func (a *API) remoteState() RemoteState {
	show := a.show.State()
	track := a.onair.State()
	engine := a.r.EngineStatus()
	st := RemoteState{
		Artist:     track.Artist,
		Candidates: show.Candidates,
		Engine:     RemoteEngine{Active: engine.Active, LastError: engine.LastError, Pending: engine.Pending, Selected: engine.Selected},
		Families:   show.Families,
		Recording:  track.Recording,
		Settings:   show.Settings,
		Title:      track.Title,
		Total:      show.Total,
	}
	if show.Current != nil {
		st.Preset = show.Current.Path
		for _, f := range show.Settings.Favorites {
			if f == st.Preset {
				st.Favorite = true
			}
		}
	}
	return st
}

func (r *Remote) Run(ctx context.Context) {
	tick := time.NewTicker(300 * time.Millisecond)
	defer tick.Stop()
	for {
		select {
		case <-ctx.Done():
			return
		case <-tick.C:
			r.refresh(ctx)
		}
	}
}

func (r *Remote) refresh(ctx context.Context) {
	r.state.Update(ctx, r.api.remoteState())
}

func (r *Remote) patch(ctx context.Context, fields map[string]any) {
	b, err := json.Marshal(fields)
	if err == nil {
		err = r.api.show.Patch(b)
	}
	if err != nil {
		slog.Warn("remote settings", "fields", fields, "error", err)
	}
	r.refresh(ctx)
}

func (r *Remote) selectEngine(ctx context.Context, id string) {
	if err := r.api.selectEngine(id); err != nil {
		slog.Warn("remote engine", "id", id, "error", err)
	}
	r.refresh(ctx)
}

func (r *Remote) Handler() http.Handler {
	return doors.NewApp(func(ctx context.Context, _ doors.Request) gox.Comp {
		return &remotePage{dev: doors.NewSource(false), r: r}
	}, doors.WithConf(doors.Conf{ServerSessionCookieNoSecure: true}))
}

func presetName(p string) string {
	return strings.TrimSuffix(path.Base(p), ".milk")
}

func artworkURL(title, artist string) string {
	return "/api/artwork?" + url.Values{"t": {title + "\x00" + artist}}.Encode()
}

func remoteURL(addr string, lan func() net.IP) string {
	host, port, err := net.SplitHostPort(addr)
	if err != nil {
		return ""
	}
	if ip := net.ParseIP(host); host == "" || (ip != nil && ip.IsUnspecified()) {
		ip := lan()
		if ip == nil {
			return ""
		}
		host = ip.String()
	}
	return "http://" + net.JoinHostPort(host, port) + "/"
}

func lanIP() net.IP {
	conn, err := net.Dial("udp4", "192.0.2.1:9")
	if err != nil {
		return nil
	}
	defer conn.Close()
	ip := conn.LocalAddr().(*net.UDPAddr).IP
	if ip.IsLoopback() {
		return nil
	}
	return ip
}

func qrModules(text string) ([]byte, int, error) {
	code, err := qr.Encode(text, qr.M)
	if err != nil {
		return nil, 0, err
	}
	modules := make([]byte, code.Size*code.Size)
	for y := range code.Size {
		for x := range code.Size {
			if code.Black(x, y) {
				modules[y*code.Size+x] = 1
			}
		}
	}
	return modules, code.Size, nil
}

func advertise(ctx context.Context, r *Renderer, addr, override string) {
	last := ""
	for {
		link := override
		if link == "" {
			link = remoteURL(addr, lanIP)
		}
		if link != "" && link != last {
			if modules, size, err := qrModules(link); err == nil {
				r.SetQR(modules, size, strings.TrimSuffix(strings.TrimPrefix(link, "http://"), "/"))
				last = link
				slog.Info("remote", "url", link)
			}
		}
		select {
		case <-ctx.Done():
			return
		case <-time.After(30 * time.Second):
		}
	}
}
