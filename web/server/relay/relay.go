package relay

import (
	"context"
	"crypto/rand"
	"crypto/subtle"
	"encoding/base32"
	"encoding/base64"
	"encoding/json"
	"fmt"
	"net/http"
	"net/url"
	"regexp"
	"strings"
	"sync"
	"sync/atomic"
	"time"

	"github.com/cockroachdb/errors"
	"github.com/coder/websocket"
	"rsc.io/qr"
)

const (
	StatusBadKey websocket.StatusCode = 4403
	StatusFull   websocket.StatusCode = 4429
	StatusMoved  websocket.StatusCode = 4409
	StatusNoRoom websocket.StatusCode = 4404
)

const (
	fairBytes    = 64 << 10
	helloTimeout = 10 * time.Second
	hostLimit    = 256 << 10
	maxRemotes   = 8
	peerBytes    = 1 << 20
	pingEvery    = 30 * time.Second
	queue        = 256
	remoteLimit  = 64 << 10
	totalBytes   = 64 << 20
	writeTimeout = 10 * time.Second
)

var (
	roomID  = regexp.MustCompile(`^[a-z2-7]{16}$`)
	roomKey = regexp.MustCompile(`^[A-Za-z0-9_-]{22}$`)
)

type Relay struct {
	grace    time.Duration
	maxRooms int
	mu       sync.Mutex
	origins  []string
	queued   atomic.Int64
	rooms    map[string]*room
}

func New(origins []string, maxRooms int, grace time.Duration) *Relay {
	return &Relay{grace: grace, maxRooms: maxRooms, origins: origins, rooms: map[string]*room{}}
}

type Hello struct {
	Key  string `json:"key"`
	QR   string `json:"qr,omitempty"`
	Room string `json:"room"`
	URL  string `json:"url,omitempty"`
}

type Count struct {
	Joined  bool `json:"joined,omitempty"`
	Remotes int  `json:"remotes"`
}

type room struct {
	expire  *time.Timer
	host    *peer
	id      string
	key     string
	remotes map[*peer]struct{}
}

type message struct {
	data []byte
	kind websocket.MessageType
}

type peer struct {
	conn   *websocket.Conn
	done   chan struct{}
	mu     sync.Mutex
	once   sync.Once
	out    chan message
	queued int64
	shut   bool
	total  *atomic.Int64
}

func newPeer(conn *websocket.Conn, total *atomic.Int64) *peer {
	return &peer{conn: conn, done: make(chan struct{}), out: make(chan message, queue), total: total}
}

func (p *peer) send(kind websocket.MessageType, data []byte) {
	n := int64(len(data))
	p.mu.Lock()
	defer p.mu.Unlock()
	if p.shut {
		return
	}
	total := p.total.Load() + n
	if p.queued+n > peerBytes || total > 2*totalBytes || (total > totalBytes && p.queued+n > fairBytes) {
		p.close(websocket.StatusTryAgainLater, "too slow")
		return
	}
	select {
	case p.out <- message{data: data, kind: kind}:
		p.queued += n
		p.total.Add(n)
	default:
		p.close(websocket.StatusTryAgainLater, "too slow")
	}
}

func (p *peer) sent(n int64) {
	p.mu.Lock()
	defer p.mu.Unlock()
	p.queued -= n
	p.total.Add(-n)
}

func (p *peer) drain() {
	p.mu.Lock()
	defer p.mu.Unlock()
	p.shut = true
	for {
		select {
		case m := <-p.out:
			p.queued -= int64(len(m.data))
			p.total.Add(-int64(len(m.data)))
		default:
			return
		}
	}
}

func (p *peer) close(code websocket.StatusCode, reason string) {
	p.once.Do(func() {
		close(p.done)
		go p.conn.Close(code, reason)
	})
}

func (p *peer) write(ctx context.Context) {
	ping := time.NewTicker(pingEvery)
	defer ping.Stop()
	defer p.drain()
	for {
		select {
		case <-ctx.Done():
			return
		case <-p.done:
			return
		case m := <-p.out:
			wctx, cancel := context.WithTimeout(ctx, writeTimeout)
			err := p.conn.Write(wctx, m.kind, m.data)
			cancel()
			p.sent(int64(len(m.data)))
			if err != nil {
				p.close(websocket.StatusGoingAway, "write failed")
				return
			}
		case <-ping.C:
			go func() {
				pctx, cancel := context.WithTimeout(ctx, writeTimeout)
				defer cancel()
				if p.conn.Ping(pctx) != nil {
					p.close(websocket.StatusGoingAway, "no pong")
				}
			}()
		}
	}
}

func (r *Relay) accept(w http.ResponseWriter, req *http.Request, limit int64) (*websocket.Conn, *peer, context.Context, bool) {
	conn, err := websocket.Accept(w, req, &websocket.AcceptOptions{OriginPatterns: r.origins})
	if err != nil {
		return nil, nil, nil, false
	}
	conn.SetReadLimit(limit)
	p := newPeer(conn, &r.queued)
	ctx := req.Context()
	go p.write(ctx)
	return conn, p, ctx, true
}

func readHello(ctx context.Context, conn *websocket.Conn) (Hello, error) {
	hctx, cancel := context.WithTimeout(ctx, helloTimeout)
	defer cancel()
	kind, data, err := conn.Read(hctx)
	if err != nil {
		return Hello{}, err
	}
	var h Hello
	if kind != websocket.MessageText || json.Unmarshal(data, &h) != nil {
		return Hello{}, errors.New("bad hello")
	}
	return h, nil
}

func (r *Relay) Host(w http.ResponseWriter, req *http.Request) {
	origin := req.Header.Get("Origin")
	if _, err := url.Parse(origin); origin == "" || err != nil {
		http.Error(w, "missing origin", http.StatusBadRequest)
		return
	}
	conn, host, ctx, ok := r.accept(w, req, hostLimit)
	if !ok {
		return
	}
	defer host.close(websocket.StatusNormalClosure, "")
	asked, err := readHello(ctx, conn)
	if err != nil {
		host.close(websocket.StatusPolicyViolation, "send a hello first")
		return
	}
	rm, code := r.attach(asked, host)
	if rm == nil {
		host.close(code, "no room")
		return
	}
	defer r.detach(rm, host)
	link := strings.TrimSuffix(origin, "/") + "/remote/#" + rm.id + "." + rm.key
	hello, _ := json.Marshal(Hello{Key: rm.key, QR: svg(link), Room: rm.id, URL: link})
	host.send(websocket.MessageText, hello)
	r.mu.Lock()
	r.count(rm, len(rm.remotes) > 0)
	r.mu.Unlock()
	for {
		kind, data, err := conn.Read(ctx)
		if err != nil {
			return
		}
		if kind != websocket.MessageBinary {
			continue
		}
		r.mu.Lock()
		for p := range rm.remotes {
			p.send(websocket.MessageBinary, data)
		}
		r.mu.Unlock()
	}
}

func (r *Relay) Join(w http.ResponseWriter, req *http.Request) {
	id := req.PathValue("room")
	conn, remote, ctx, ok := r.accept(w, req, remoteLimit)
	if !ok {
		return
	}
	defer remote.close(websocket.StatusNormalClosure, "")
	asked, err := readHello(ctx, conn)
	if err != nil {
		remote.close(websocket.StatusPolicyViolation, "send a hello first")
		return
	}
	r.mu.Lock()
	rm := r.rooms[id]
	switch {
	case rm == nil:
		r.mu.Unlock()
		remote.close(StatusNoRoom, "no such room")
		return
	case subtle.ConstantTimeCompare([]byte(asked.Key), []byte(rm.key)) != 1:
		r.mu.Unlock()
		remote.close(StatusBadKey, "wrong key")
		return
	case len(rm.remotes) >= maxRemotes:
		r.mu.Unlock()
		remote.close(StatusFull, "room is full")
		return
	}
	rm.remotes[remote] = struct{}{}
	r.count(rm, true)
	r.mu.Unlock()
	defer func() {
		r.mu.Lock()
		delete(rm.remotes, remote)
		r.count(rm, false)
		if rm.host == nil && len(rm.remotes) == 0 && r.rooms[rm.id] == rm {
			if rm.expire != nil {
				rm.expire.Stop()
			}
			delete(r.rooms, rm.id)
		}
		r.mu.Unlock()
	}()
	for {
		kind, data, err := conn.Read(ctx)
		if err != nil {
			return
		}
		if kind != websocket.MessageBinary {
			continue
		}
		r.mu.Lock()
		if rm.host != nil {
			rm.host.send(websocket.MessageBinary, data)
		}
		r.mu.Unlock()
	}
}

func (r *Relay) attach(asked Hello, host *peer) (*room, websocket.StatusCode) {
	r.mu.Lock()
	defer r.mu.Unlock()
	if rm := r.rooms[asked.Room]; rm != nil && subtle.ConstantTimeCompare([]byte(asked.Key), []byte(rm.key)) == 1 {
		if rm.host != nil {
			rm.host.close(StatusMoved, "another display took this room")
		}
		if rm.expire != nil {
			rm.expire.Stop()
			rm.expire = nil
		}
		rm.host = host
		return rm, 0
	}
	if len(r.rooms) >= r.maxRooms {
		return nil, websocket.StatusTryAgainLater
	}
	rm := &room{host: host, id: asked.Room, key: asked.Key, remotes: map[*peer]struct{}{}}
	if r.rooms[rm.id] != nil || !roomID.MatchString(rm.id) || !roomKey.MatchString(rm.key) {
		rm.id = strings.ToLower(token(10, base32.StdEncoding.WithPadding(base32.NoPadding).EncodeToString))
		rm.key = token(16, base64.RawURLEncoding.EncodeToString)
	}
	r.rooms[rm.id] = rm
	return rm, 0
}

func (r *Relay) detach(rm *room, host *peer) {
	r.mu.Lock()
	defer r.mu.Unlock()
	if rm.host != host {
		return
	}
	rm.host = nil
	if len(rm.remotes) == 0 {
		delete(r.rooms, rm.id)
		return
	}
	rm.expire = time.AfterFunc(r.grace, func() { r.end(rm) })
}

func (r *Relay) end(rm *room) {
	r.mu.Lock()
	defer r.mu.Unlock()
	if rm.host != nil || r.rooms[rm.id] != rm {
		return
	}
	delete(r.rooms, rm.id)
	for p := range rm.remotes {
		p.close(StatusNoRoom, "the display left")
	}
}

func (r *Relay) count(rm *room, joined bool) {
	if rm.host == nil {
		return
	}
	data, _ := json.Marshal(Count{Joined: joined, Remotes: len(rm.remotes)})
	rm.host.send(websocket.MessageText, data)
}

func (r *Relay) Close() {
	r.mu.Lock()
	defer r.mu.Unlock()
	for id, rm := range r.rooms {
		if rm.expire != nil {
			rm.expire.Stop()
		}
		if rm.host != nil {
			rm.host.close(websocket.StatusGoingAway, "server restarting")
		}
		for p := range rm.remotes {
			p.close(websocket.StatusGoingAway, "server restarting")
		}
		delete(r.rooms, id)
	}
}

func token(n int, encode func([]byte) string) string {
	b := make([]byte, n)
	_, _ = rand.Read(b)
	return encode(b)
}

func svg(text string) string {
	code, err := qr.Encode(text, qr.M)
	if err != nil {
		return ""
	}
	const quiet = 2
	var path strings.Builder
	for y := range code.Size {
		for x := range code.Size {
			if code.Black(x, y) {
				fmt.Fprintf(&path, "M%d %dh1v1h-1z", x+quiet, y+quiet)
			}
		}
	}
	size := code.Size + 2*quiet
	doc := fmt.Sprintf(`<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 %d %d" shape-rendering="crispEdges"><rect width="100%%" height="100%%" fill="#fff"/><path d="%s" fill="#000"/></svg>`, size, size, path.String())
	return "data:image/svg+xml;base64," + base64.StdEncoding.EncodeToString([]byte(doc))
}
