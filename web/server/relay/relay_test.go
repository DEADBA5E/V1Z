package relay

import (
	"context"
	"encoding/json"
	"net/http"
	"net/http/httptest"
	"strings"
	"sync/atomic"
	"testing"
	"time"

	"github.com/coder/websocket"
)

const origin = "https://deadv1z.com"

func serve(t *testing.T, maxRooms int, grace time.Duration) string {
	t.Helper()
	r := New([]string{"deadv1z.com"}, maxRooms, grace)
	mux := http.NewServeMux()
	mux.HandleFunc("GET /relay/host", r.Host)
	mux.HandleFunc("GET /relay/join/{room}", r.Join)
	srv := httptest.NewServer(mux)
	t.Cleanup(func() {
		r.Close()
		srv.Close()
	})
	return "ws" + strings.TrimPrefix(srv.URL, "http")
}

func dial(t *testing.T, ctx context.Context, url, from string) *websocket.Conn {
	t.Helper()
	conn, _, err := websocket.Dial(ctx, url, &websocket.DialOptions{HTTPHeader: http.Header{"Origin": {from}}})
	if err != nil {
		t.Fatalf("dial %s: %v", url, err)
	}
	t.Cleanup(func() { conn.CloseNow() })
	return conn
}

func sendJSON(t *testing.T, ctx context.Context, conn *websocket.Conn, v any) {
	t.Helper()
	data, _ := json.Marshal(v)
	if err := conn.Write(ctx, websocket.MessageText, data); err != nil {
		t.Fatalf("write: %v", err)
	}
}

func readJSON[T any](t *testing.T, ctx context.Context, conn *websocket.Conn) T {
	t.Helper()
	kind, data, err := conn.Read(ctx)
	if err != nil {
		t.Fatalf("read: %v", err)
	}
	var v T
	if kind != websocket.MessageText || json.Unmarshal(data, &v) != nil {
		t.Fatalf("got %v %q; want JSON text", kind, data)
	}
	return v
}

func readBinary(t *testing.T, ctx context.Context, conn *websocket.Conn) string {
	t.Helper()
	kind, data, err := conn.Read(ctx)
	if err != nil {
		t.Fatalf("read: %v", err)
	}
	if kind != websocket.MessageBinary {
		t.Fatalf("got %v %q; want binary", kind, data)
	}
	return string(data)
}

func closed(t *testing.T, ctx context.Context, conn *websocket.Conn) websocket.StatusCode {
	t.Helper()
	for {
		if _, _, err := conn.Read(ctx); err != nil {
			return websocket.CloseStatus(err)
		}
	}
}

func host(t *testing.T, ctx context.Context, base string, resume Hello) (*websocket.Conn, Hello) {
	t.Helper()
	conn := dial(t, ctx, base+"/relay/host", origin)
	sendJSON(t, ctx, conn, resume)
	hello := readJSON[Hello](t, ctx, conn)
	if n := readJSON[Count](t, ctx, conn).Remotes; n != 0 && resume.Room == "" {
		t.Fatalf("new room has %d remotes", n)
	}
	return conn, hello
}

func join(t *testing.T, ctx context.Context, base, room, key string) *websocket.Conn {
	t.Helper()
	conn := dial(t, ctx, base+"/relay/join/"+room, origin)
	sendJSON(t, ctx, conn, Hello{Key: key})
	return conn
}

func TestPeer(t *testing.T) {
	ctx, cancel := context.WithTimeout(context.Background(), 5*time.Second)
	defer cancel()
	accepted := make(chan *websocket.Conn, 1)
	srv := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		conn, err := websocket.Accept(w, r, &websocket.AcceptOptions{OriginPatterns: []string{"deadv1z.com"}})
		if err != nil {
			return
		}
		accepted <- conn
		<-r.Context().Done()
	}))
	defer srv.Close()
	client := dial(t, ctx, "ws"+strings.TrimPrefix(srv.URL, "http"), origin)
	defer client.CloseNow()
	conn := <-accepted

	t.Run("drops a peer once a megabyte is waiting", func(t *testing.T) {
		var total atomic.Int64
		p := newPeer(conn, &total)
		chunk := make([]byte, 100<<10)
		for range peerBytes / len(chunk) {
			p.send(websocket.MessageBinary, chunk)
		}
		select {
		case <-p.done:
			t.Fatal("closed below the limit")
		default:
		}
		p.send(websocket.MessageBinary, chunk)
		<-p.done
		p.drain()
		if total.Load() != 0 {
			t.Fatalf("total = %d after draining; want 0", total.Load())
		}
	})

	t.Run("over the relay's total, drops only peers with a backlog", func(t *testing.T) {
		var total atomic.Int64
		total.Store(totalBytes)
		light, heavy := newPeer(conn, &total), newPeer(conn, &total)
		light.send(websocket.MessageBinary, make([]byte, fairBytes/2))
		heavy.queued = fairBytes / 2
		heavy.send(websocket.MessageBinary, make([]byte, fairBytes))
		select {
		case <-light.done:
			t.Fatal("dropped a peer with almost nothing queued")
		default:
		}
		<-heavy.done
		light.drain()
		if total.Load() != totalBytes {
			t.Fatalf("total = %d; want %d", total.Load(), totalBytes)
		}
	})
}

func waitForRoom(t *testing.T, ctx context.Context, base string) {
	t.Helper()
	for {
		conn := dial(t, ctx, base+"/relay/host", origin)
		sendJSON(t, ctx, conn, Hello{})
		if _, _, err := conn.Read(ctx); err == nil {
			return
		} else if websocket.CloseStatus(err) != websocket.StatusTryAgainLater {
			t.Fatalf("waiting for a free room: %v", err)
		}
	}
}

func TestRelay(t *testing.T) {
	ctx, cancel := context.WithTimeout(context.Background(), 5*time.Second)
	defer cancel()

	t.Run("relays between the display and its remotes", func(t *testing.T) {
		base := serve(t, 4, time.Second)
		display, hello := host(t, ctx, base, Hello{})
		if hello.URL != origin+"/remote/#"+hello.Room+"."+hello.Key || !strings.HasPrefix(hello.QR, "data:image/svg+xml;base64,") {
			t.Fatalf("hello = %+v", hello)
		}
		phone := join(t, ctx, base, hello.Room, hello.Key)
		if c := readJSON[Count](t, ctx, display); c != (Count{Joined: true, Remotes: 1}) {
			t.Fatalf("count = %+v; want one joined remote", c)
		}
		if err := phone.Write(ctx, websocket.MessageBinary, []byte("action")); err != nil {
			t.Fatal(err)
		}
		if got := readBinary(t, ctx, display); got != "action" {
			t.Fatalf("display got %q", got)
		}
		if err := display.Write(ctx, websocket.MessageBinary, []byte("state")); err != nil {
			t.Fatal(err)
		}
		if got := readBinary(t, ctx, phone); got != "state" {
			t.Fatalf("phone got %q", got)
		}
		phone.Close(websocket.StatusNormalClosure, "")
		if n := readJSON[Count](t, ctx, display).Remotes; n != 0 {
			t.Fatalf("remotes = %d; want 0", n)
		}
	})

	t.Run("refuses wrong keys and unknown rooms", func(t *testing.T) {
		base := serve(t, 4, time.Second)
		_, hello := host(t, ctx, base, Hello{})
		if code := closed(t, ctx, join(t, ctx, base, hello.Room, "guess")); code != StatusBadKey {
			t.Fatalf("wrong key closed with %d", code)
		}
		if code := closed(t, ctx, join(t, ctx, base, "nope", hello.Key)); code != StatusNoRoom {
			t.Fatalf("unknown room closed with %d", code)
		}
	})

	t.Run("caps remotes per room", func(t *testing.T) {
		base := serve(t, 4, time.Second)
		display, hello := host(t, ctx, base, Hello{})
		for i := range maxRemotes {
			join(t, ctx, base, hello.Room, hello.Key)
			if n := readJSON[Count](t, ctx, display).Remotes; n != i+1 {
				t.Fatalf("remotes = %d; want %d", n, i+1)
			}
		}
		if code := closed(t, ctx, join(t, ctx, base, hello.Room, hello.Key)); code != StatusFull {
			t.Fatalf("extra remote closed with %d", code)
		}
	})

	t.Run("caps rooms", func(t *testing.T) {
		base := serve(t, 1, time.Minute)
		gone, _ := host(t, ctx, base, Hello{})
		gone.Close(websocket.StatusNormalClosure, "")
		waitForRoom(t, ctx, base)
		conn := dial(t, ctx, base+"/relay/host", origin)
		sendJSON(t, ctx, conn, Hello{})
		if code := closed(t, ctx, conn); code != websocket.StatusTryAgainLater {
			t.Fatalf("second room closed with %d", code)
		}
	})

	t.Run("frees a room once its display and phones have left", func(t *testing.T) {
		base := serve(t, 1, time.Minute)
		display, hello := host(t, ctx, base, Hello{})
		phone := join(t, ctx, base, hello.Room, hello.Key)
		readJSON[Count](t, ctx, display)
		display.Close(websocket.StatusNormalClosure, "")
		phone.Close(websocket.StatusNormalClosure, "")
		waitForRoom(t, ctx, base)
	})

	t.Run("keeps the room while the display reconnects", func(t *testing.T) {
		base := serve(t, 4, time.Second)
		display, hello := host(t, ctx, base, Hello{})
		phone := join(t, ctx, base, hello.Room, hello.Key)
		readJSON[Count](t, ctx, display)
		display.Close(websocket.StatusNormalClosure, "")
		display, again := host(t, ctx, base, Hello{Key: hello.Key, Room: hello.Room})
		if again.Room != hello.Room || again.Key != hello.Key {
			t.Fatalf("resumed %+v; want room %s", again, hello.Room)
		}
		if err := phone.Write(ctx, websocket.MessageBinary, []byte("still here")); err != nil {
			t.Fatal(err)
		}
		if got := readBinary(t, ctx, display); got != "still here" {
			t.Fatalf("display got %q", got)
		}
		_, _ = host(t, ctx, base, Hello{Key: hello.Key, Room: hello.Room})
		if code := closed(t, ctx, display); code != StatusMoved {
			t.Fatalf("replaced display closed with %d", code)
		}
	})

	t.Run("brings a room back after a restart", func(t *testing.T) {
		base := serve(t, 4, time.Second)
		_, hello := host(t, ctx, serve(t, 4, time.Second), Hello{})
		_, again := host(t, ctx, base, Hello{Key: hello.Key, Room: hello.Room})
		if again.Room != hello.Room || again.Key != hello.Key {
			t.Fatalf("restored %+v; want room %s", again, hello.Room)
		}
		_, made := host(t, ctx, base, Hello{Key: "short", Room: "chosen"})
		if made.Room == "chosen" || made.Key == "short" {
			t.Fatalf("accepted a weak room %+v", made)
		}
		_, taken := host(t, ctx, base, Hello{Key: strings.Repeat("x", 22), Room: hello.Room})
		if taken.Room == hello.Room {
			t.Fatal("a wrong key took over a live room")
		}
	})

	t.Run("closes remotes once the display is gone", func(t *testing.T) {
		base := serve(t, 4, 10*time.Millisecond)
		display, hello := host(t, ctx, base, Hello{})
		phone := join(t, ctx, base, hello.Room, hello.Key)
		readJSON[Count](t, ctx, display)
		display.Close(websocket.StatusNormalClosure, "")
		if code := closed(t, ctx, phone); code != StatusNoRoom {
			t.Fatalf("remote closed with %d", code)
		}
	})

	t.Run("refuses other sites", func(t *testing.T) {
		base := serve(t, 4, time.Second)
		if _, _, err := websocket.Dial(ctx, base+"/relay/host", &websocket.DialOptions{HTTPHeader: http.Header{"Origin": {"https://evil.example"}}}); err == nil {
			t.Fatal("cross-site display was accepted")
		}
	})
}
