package main

import (
	"context"
	"flag"
	"log/slog"
	"net"
	"net/http"
	"os"
	"os/signal"
	"path/filepath"
	"runtime"
	"syscall"
	"time"

	"github.com/cockroachdb/errors"
)

// ! SDL and OpenGL must stay on the main OS thread, macOS in particular.
func init() { runtime.LockOSThread() }

func main() {
	home, _ := os.UserHomeDir()
	d := platformDefaults(home)
	presets := flag.String("presets", d.presets, "preset library root")
	textures := flag.String("textures", "", "projectM texture directory (default: Textures next to -presets)")
	profile := flag.String("profile", filepath.Join(home, "deadviz-preset-pilot/.context/full-suite/summaries.jsonl"), "preset profiling summaries.jsonl")
	reviews := flag.String("reviews", filepath.Join(home, "deadviz-preset-pilot/.context/full-suite/reviews.json"), "preset review ratings")
	onairURL := flag.String("onair", "http://127.0.0.1:57005", "DEADCA7 onair base URL")
	pcm := flag.String("pcm", filepath.Join(home, "Music/DEADCA7/onair/pcm.sock"), "recorder PCM fan-out socket (empty disables)")
	addr := flag.String("addr", ":8790", "HTTP control API and phone remote address")
	remoteURL := flag.String("remote-url", "", "phone remote URL for the on-screen QR code (default: this host's LAN address)")
	stateFile := flag.String("state", filepath.Join(home, ".config/v1z/state.json"), "settings file")
	display := flag.Int("display", -1, "SDL display index (-1 picks the largest)")
	scale := flag.Float64("render-scale", 1, "projectM resolution relative to the display, 0.25 to 1")
	poseAs := flag.Int("db-device", 7, "Pro DJ Link device number to use for dbserver queries")
	fontRegular := flag.String("font", d.font, "HUD font")
	fontBold := flag.String("font-bold", d.fontBold, "HUD title font")
	windowed := flag.Bool("windowed", false, "render in a resizable window instead of fullscreen")
	flag.Parse()

	slog.SetDefault(slog.New(slog.NewTextHandler(os.Stderr, &slog.HandlerOptions{Level: slog.LevelInfo})))
	if *textures == "" {
		*textures = filepath.Join(filepath.Dir(*presets), "Textures")
	}

	lib, err := LoadLibrary(*presets, *profile, *reviews)
	if err != nil || len(lib.Presets) == 0 {
		slog.Error("no presets", "root", *presets, "error", err)
		os.Exit(1)
	}
	slog.Info("library loaded", "presets", len(lib.Presets), "families", len(lib.Families))

	ctx, cancel := context.WithCancel(context.Background())
	defer cancel()

	show := NewShow(lib, renderer, *stateFile)
	onair := NewOnair(*onairURL, *poseAs, renderer, show)
	audio := NewAudio(*pcm, renderer, onair)
	api := &API{audio: audio, lib: lib, onair: onair, r: renderer, show: show}
	remote := NewRemote(api)
	api.remote = remote.Handler()

	listener, err := net.Listen("tcp", *addr)
	if err != nil {
		slog.Error("control API", "addr", *addr, "error", err)
		os.Exit(1)
	}
	server := &http.Server{Handler: api.Handler(), ReadHeaderTimeout: 5 * time.Second}
	go func() {
		slog.Info("control API listening", "addr", *addr)
		if err := server.Serve(listener); err != nil && !errors.Is(err, http.ErrServerClosed) {
			slog.Error("control API", "error", err)
			renderer.Stop()
		}
	}()
	go onair.Run(ctx)
	go audio.Run(ctx)
	go remote.Run(ctx)
	go advertise(ctx, renderer, *addr, *remoteURL)
	show.Start()

	signals := make(chan os.Signal, 1)
	signal.Notify(signals, syscall.SIGINT, syscall.SIGTERM)
	go func() {
		<-signals
		slog.Info("stopping")
		renderer.Stop()
	}()

	code := renderer.Run(RenderConfig{
		Display:     *display,
		FontBold:    *fontBold,
		FontRegular: *fontRegular,
		RenderScale: *scale,
		TextureDir:  *textures,
		Windowed:    *windowed,
	})
	cancel()
	shutdown, done := context.WithTimeout(context.Background(), 2*time.Second)
	defer done()
	_ = server.Shutdown(shutdown)
	os.Exit(code)
}
