package main

import (
	"bufio"
	"bytes"
	"context"
	"encoding/json"
	"fmt"
	"io"
	"log/slog"
	"net/http"
	"strconv"
	"strings"
	"sync"
	"time"

	"github.com/DEADBA5E/L1NK/dbserver"
	"github.com/DEADBA5E/V1Z/backend/nfs"
	"github.com/cockroachdb/errors"
)

type onairDeck struct {
	Artist     string  `json:"artist"`
	ArtworkURL string  `json:"artworkUrl"`
	BPM        float64 `json:"bpm"`
	BeatInBar  int     `json:"beatInBar"`
	Device     int     `json:"device"`
	Master     bool    `json:"master"`
	Name       string  `json:"name"`
	OnAir      bool    `json:"onAir"`
	Playing    bool    `json:"playing"`
	Slot       string  `json:"slot"`
	Source     int     `json:"source"`
	Title      string  `json:"title"`
	TrackID    uint32  `json:"trackId"`
}

type onairState struct {
	Audio struct {
		Recording bool  `json:"recording"`
		StartedAt int64 `json:"startedAt"`
	} `json:"audio"`
	Decks   map[string]onairDeck `json:"decks"`
	Devices map[string]struct {
		IP   string `json:"ip"`
		Name string `json:"name"`
	} `json:"devices"`
	Master          int         `json:"master"`
	MasterBeatInBar int         `json:"masterBeatInBar"`
	NowPlaying      []onairDeck `json:"nowPlaying"`
	Tempo           float64     `json:"tempo"`
}

type Track struct {
	Artist        string  `json:"artist"`
	Artwork       []byte  `json:"-"`
	ArtworkSource string  `json:"-"`
	BPM           float64 `json:"bpm"`
	Deck          int     `json:"deck"`
	File          string  `json:"-"`
	Key           string  `json:"key"`
	Title         string  `json:"title"`
}

// ! Artwork and metadata come from the source player's dbserver, because onair's artwork endpoint only reads USB/SD media over NFS.
type Onair struct {
	base      string
	beatAt    time.Time
	beatInBar int
	cache     map[string]*Track
	client    *http.Client

	connected bool
	detail    string
	idleSince time.Time
	mu        sync.Mutex
	poseAs    byte
	r         *Renderer
	show      *Show
	state     onairState
	track     *Track
	trackKey  string
}

func NewOnair(base string, poseAs int, r *Renderer, show *Show) *Onair {
	return &Onair{
		base:   strings.TrimRight(base, "/"),
		cache:  map[string]*Track{},
		client: &http.Client{Timeout: 5 * time.Second},
		poseAs: byte(poseAs),
		r:      r,
		show:   show,
	}
}

func (o *Onair) Run(ctx context.Context) {
	go o.poll(ctx)
	go o.tick(ctx)
	for ctx.Err() == nil {
		if err := o.stream(ctx); err != nil && ctx.Err() == nil {
			slog.Debug("onair stream ended", "error", err)
		}
		o.mu.Lock()
		o.connected = false
		o.mu.Unlock()
		select {
		case <-ctx.Done():
		case <-time.After(2 * time.Second):
		}
	}
}

// ! The event stream doesn't carry recording changes, so poll the full state too.
func (o *Onair) poll(ctx context.Context) {
	t := time.NewTicker(5 * time.Second)
	defer t.Stop()
	for {
		if st, err := o.fetchState(ctx); err == nil {
			o.apply(st)
		}
		select {
		case <-ctx.Done():
			return
		case <-t.C:
		}
	}
}

func (o *Onair) tick(ctx context.Context) {
	t := time.NewTicker(50 * time.Millisecond)
	defer t.Stop()
	for {
		select {
		case <-ctx.Done():
			return
		case now := <-t.C:
			playing, beat := o.Beat()
			o.show.Tick(now, playing, beat)
		}
	}
}

func (o *Onair) fetchState(ctx context.Context) (onairState, error) {
	var st onairState
	req, _ := http.NewRequestWithContext(ctx, http.MethodGet, o.base+"/api/state", nil)
	resp, err := o.client.Do(req)
	if err != nil {
		return st, err
	}
	defer resp.Body.Close()
	return st, json.NewDecoder(resp.Body).Decode(&st)
}

func (o *Onair) stream(ctx context.Context) error {
	req, _ := http.NewRequestWithContext(ctx, http.MethodGet, o.base+"/api/events", nil)
	resp, err := (&http.Client{}).Do(req)
	if err != nil {
		return err
	}
	defer resp.Body.Close()
	if resp.StatusCode != http.StatusOK {
		return errors.Newf("onair events: %s", resp.Status)
	}
	o.mu.Lock()
	o.connected = true
	o.mu.Unlock()
	reader := bufio.NewReaderSize(resp.Body, 1<<20)
	var event string
	var data bytes.Buffer
	for {
		line, err := reader.ReadBytes('\n')
		if err != nil {
			if err == io.EOF {
				return nil
			}
			return err
		}
		line = bytes.TrimRight(line, "\r\n")
		switch {
		case len(line) == 0:
			if data.Len() > 0 {
				o.handle(event, data.Bytes())
			}
			event = ""
			data.Reset()
		case bytes.HasPrefix(line, []byte("event:")):
			event = strings.TrimSpace(string(line[6:]))
		case bytes.HasPrefix(line, []byte("data:")):
			data.Write(bytes.TrimSpace(line[5:]))
		}
	}
}

func (o *Onair) handle(event string, payload []byte) {
	if event == "snapshot" {
		var st onairState
		if json.Unmarshal(payload, &st) == nil {
			o.apply(st)
		}
		return
	}
	var change struct {
		Data  json.RawMessage `json:"data"`
		State json.RawMessage `json:"state"`
		Type  string          `json:"type"`
	}
	if json.Unmarshal(payload, &change) != nil {
		return
	}
	switch change.Type {
	case "beatTick":
		var d struct {
			BeatInBar int `json:"beatInBar"`
			Device    int `json:"device"`
		}
		if json.Unmarshal(change.Data, &d) == nil {
			o.mu.Lock()
			if d.Device == o.state.Master {
				o.beatInBar = d.BeatInBar
				o.beatAt = time.Now()
			}
			o.mu.Unlock()
		}
	case "playhead":
	default:
		if len(change.State) > 0 && string(change.State) != "null" {
			var st onairState
			if json.Unmarshal(change.State, &st) == nil && st.Decks != nil {
				o.apply(st)
			}
		}
	}
}

func featured(st onairState) *onairDeck {
	for i := range st.NowPlaying {
		if st.NowPlaying[i].Master {
			return &st.NowPlaying[i]
		}
	}
	if len(st.NowPlaying) > 0 {
		return &st.NowPlaying[0]
	}
	return nil
}

func trackKey(d *onairDeck) string {
	return fmt.Sprintf("%d/%s/%d", d.Source, d.Slot, d.TrackID)
}

func (o *Onair) apply(st onairState) {
	o.mu.Lock()
	defer o.mu.Unlock()
	o.state = st
	if st.MasterBeatInBar > 0 && time.Since(o.beatAt) > time.Second {
		o.beatInBar = st.MasterBeatInBar
	}
	var started float64
	if st.Audio.StartedAt > 0 {
		started = float64(st.Audio.StartedAt) / 1000
	}
	o.r.SetRecording(st.Audio.Recording, started)

	deck := featured(st)
	if deck == nil || deck.TrackID == 0 {
		if o.trackKey != "" {
			if o.idleSince.IsZero() {
				o.idleSince = time.Now()
			} else if time.Since(o.idleSince) > 45*time.Second {
				o.trackKey, o.track, o.detail = "", nil, ""
				o.r.SetTrack(nil, "", "")
			}
		}
		return
	}
	o.idleSince = time.Time{}
	detail := fmt.Sprintf("DECK %d  ·  %s BPM", deck.Device, strconv.FormatFloat(deck.BPM, 'f', -1, 64))
	if detail != o.detail {
		o.detail = detail
		o.r.SetDetail(detail)
	}
	key := trackKey(deck)
	if key == o.trackKey {
		o.renameLocked(deck)
		return
	}
	o.trackKey = key
	d := *deck
	ip := st.Devices[strconv.Itoa(d.Source)].IP
	if cached, ok := o.cache[key]; ok {
		o.showTrackLocked(cached)
		return
	}
	go o.load(key, d, ip)
}

// ! onair resolves titles after the load event, so a track first shown as "Track N" picks up its name on a later update.
func (o *Onair) renameLocked(d *onairDeck) {
	if o.track == nil || o.track.Key != o.trackKey || d.Title == "" || (o.track.Title == d.Title && (d.Artist == "" || o.track.Artist == d.Artist)) {
		return
	}
	t := *o.track
	t.Title = d.Title
	if d.Artist != "" {
		t.Artist = d.Artist
	}
	if _, ok := o.cache[o.trackKey]; ok {
		o.cache[o.trackKey] = &t
	}
	o.showTrackLocked(&t)
}

func (o *Onair) showTrackLocked(t *Track) {
	o.track = t
	o.r.SetTrack(t.Artwork, t.Title, t.Artist)
	slog.Info("now playing", "deck", t.Deck, "title", t.Title, "artist", t.Artist, "artwork", len(t.Artwork), "artworkSource", t.ArtworkSource, "artworkSize", imageSize(t.Artwork))
}

func (o *Onair) load(key string, d onairDeck, ip string) {
	t := &Track{Artist: d.Artist, BPM: d.BPM, Deck: d.Device, Key: key, Title: d.Title}
	onairArtwork := func() {
		if len(t.Artwork) > 0 || d.ArtworkURL == "" {
			return
		}
		if b, err := o.get(o.base + d.ArtworkURL); err == nil {
			t.Artwork, t.ArtworkSource = b, "onair"
		}
	}
	// ! onair reads USB and SD media itself, and CDJs may not answer dbserver queries from our device number.
	if d.Slot != "rekordbox" {
		onairArtwork()
	}
	if len(t.Artwork) == 0 && ip != "" {
		if err := o.fromDBServerWithin(t, ip, d, 5*time.Second); err != nil {
			slog.Warn("dbserver metadata failed", "source", d.Source, "ip", ip, "track", d.TrackID, "error", err)
		}
	}
	if d.Slot == "rekordbox" && t.File != "" {
		o.tagArtwork(t, ip)
	}
	onairArtwork()
	if t.Title == "" {
		t.Title = fmt.Sprintf("Track %d", d.TrackID)
	}
	o.mu.Lock()
	defer o.mu.Unlock()
	if len(t.Artwork) > 0 {
		o.cache[key] = t
	}
	if len(o.cache) > 256 {
		for k := range o.cache {
			if k != key {
				delete(o.cache, k)
				break
			}
		}
	}
	if o.trackKey == key {
		o.showTrackLocked(t)
	}
}

var slots = map[string]byte{"rekordbox": 4, "sd": 2, "usb": 3}

const (
	itemArtist = 0x07
	itemPath   = 0x00
	itemTitle  = 0x04
)

func (o *Onair) tagArtwork(t *Track, ip string) {
	ctx, cancel := context.WithTimeout(context.Background(), 5*time.Second)
	defer cancel()
	b, err := nfsTagArtwork(ctx, ip, t.File, nfs.PortmapPorts...)
	if err != nil {
		slog.Info("tag artwork unavailable", "ip", ip, "file", t.File, "error", err)
		return
	}
	t.Artwork, t.ArtworkSource = b, "tag"
}

func (o *Onair) fromDBServerWithin(t *Track, ip string, d onairDeck, timeout time.Duration) error {
	type result struct {
		err   error
		track Track
	}
	done := make(chan result, 1)
	go func() {
		local := *t
		err := o.fromDBServer(&local, ip, d)
		done <- result{err: err, track: local}
	}()
	select {
	case r := <-done:
		if r.err == nil {
			*t = r.track
		}
		return r.err
	case <-time.After(timeout):
		return errors.Newf("no dbserver reply within %s", timeout)
	}
}

func (o *Onair) fromDBServer(t *Track, ip string, d onairDeck) error {
	slot, ok := slots[d.Slot]
	if !ok {
		return errors.Newf("slot %q has no dbserver", d.Slot)
	}
	c, err := dbserver.Dial(ip, o.poseAs, 3*time.Second)
	if err != nil {
		return err
	}
	defer c.Close()
	items, err := c.Menu(dbserver.TypeMetadata, dbserver.Rmst(o.poseAs, 2, slot, 1), d.TrackID)
	if err != nil {
		return err
	}
	if d.Slot == "rekordbox" {
		t.File = trackFile(c, dbserver.Rmst(o.poseAs, 2, slot, 1), d.TrackID)
	}
	var art uint32
	for _, it := range items {
		if len(it.Args) < 9 {
			continue
		}
		switch it.Arg(6) {
		case itemTitle:
			t.Title = it.Args[3].String
			art = it.Arg(8)
		case itemArtist:
			t.Artist = it.Args[3].String
		}
	}
	if art == 0 {
		return nil
	}
	msgs, err := c.Request(dbserver.TypeArtwork, dbserver.Number(dbserver.Rmst(o.poseAs, 8, slot, 1)), dbserver.Number(art))
	if err != nil {
		return err
	}
	for _, m := range msgs {
		if m.Type == dbserver.TypeArtworkReply && len(m.Args) > 3 && len(m.Args[3].Blob) > 0 {
			t.Artwork, t.ArtworkSource = m.Args[3].Blob, "dbserver"
		}
	}
	return nil
}

func trackFile(c *dbserver.Client, rmst, track uint32) string {
	items, err := c.Menu(dbserver.TypeTrackInfo, rmst, track)
	if err != nil {
		return ""
	}
	for _, it := range items {
		if len(it.Args) > 6 && it.Arg(6) == itemPath && strings.HasPrefix(it.Args[3].String, "/") {
			return it.Args[3].String
		}
	}
	return ""
}

func (o *Onair) get(url string) ([]byte, error) {
	resp, err := o.client.Get(url)
	if err != nil {
		return nil, err
	}
	defer resp.Body.Close()
	if resp.StatusCode != http.StatusOK {
		return nil, errors.Newf("%s: %s", url, resp.Status)
	}
	return io.ReadAll(io.LimitReader(resp.Body, 8<<20))
}

func (o *Onair) Beat() (playing bool, beatInBar int) {
	o.mu.Lock()
	defer o.mu.Unlock()
	return len(o.state.NowPlaying) > 0, o.beatInBar
}

func (o *Onair) Clock() (bpm float64, beatInBar int, at time.Time, playing bool) {
	o.mu.Lock()
	defer o.mu.Unlock()
	return o.state.Tempo, o.beatInBar, o.beatAt, len(o.state.NowPlaying) > 0
}

type TrackState struct {
	Artist    string  `json:"artist,omitempty"`
	Artwork   bool    `json:"artwork"`
	Connected bool    `json:"connected"`
	Deck      int     `json:"deck,omitempty"`
	Playing   bool    `json:"playing"`
	Recording bool    `json:"recording"`
	Tempo     float64 `json:"tempo"`
	Title     string  `json:"title,omitempty"`
}

func (o *Onair) State() TrackState {
	o.mu.Lock()
	defer o.mu.Unlock()
	ts := TrackState{
		Connected: o.connected,
		Playing:   len(o.state.NowPlaying) > 0,
		Recording: o.state.Audio.Recording,
		Tempo:     o.state.Tempo,
	}
	if o.track != nil {
		ts.Deck, ts.Title, ts.Artist, ts.Artwork = o.track.Deck, o.track.Title, o.track.Artist, len(o.track.Artwork) > 0
	}
	return ts
}

func (o *Onair) Artwork() []byte {
	o.mu.Lock()
	defer o.mu.Unlock()
	if o.track == nil {
		return nil
	}
	return o.track.Artwork
}
