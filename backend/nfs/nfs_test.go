package nfs

import (
	"bytes"
	"context"
	"io"
	"net/netip"
	"os"
	"path/filepath"
	"testing"
	"time"

	l1nk "github.com/DEADBA5E/L1NK/nfs"
	"github.com/cockroachdb/errors"
)

var loopback = netip.AddrFrom4([4]byte{127, 0, 0, 1})

func serve(t *testing.T, data []byte) (*l1nk.Server, string) {
	t.Helper()
	dir, err := filepath.EvalSymlinks(t.TempDir())
	if err != nil {
		t.Fatal(err)
	}
	file := filepath.Join(dir, "Music", "Artist", "track one.mp3")
	if err := os.MkdirAll(filepath.Dir(file), 0o755); err != nil {
		t.Fatal(err)
	}
	if err := os.WriteFile(file, data, 0o644); err != nil {
		t.Fatal(err)
	}
	s := &l1nk.Server{Addrs: []netip.Addr{loopback}, Files: []string{file}, Groups: []string{"127.0.0.1/255.0.0.0"}}
	if err := s.Listen(); err != nil {
		t.Fatal(err)
	}
	ctx, cancel := context.WithCancel(context.Background())
	done := make(chan error, 1)
	go func() { done <- s.Serve(ctx) }()
	t.Cleanup(func() {
		cancel()
		<-done
	})
	return s, file
}

func dial(t *testing.T, timeout time.Duration, portmaps ...int) (*Client, error) {
	t.Helper()
	ctx, cancel := context.WithTimeout(context.Background(), timeout)
	t.Cleanup(cancel)
	c, err := Dial(ctx, loopback, portmaps...)
	if err == nil {
		t.Cleanup(func() { _ = c.Close() })
	}
	return c, err
}

func TestClient(t *testing.T) {
	if testing.Short() {
		t.Skip("serves files over a local NFS server")
	}
	data := make([]byte, 3*BlockSize+123)
	for i := range data {
		data[i] = byte(i * 7)
	}
	s, file := serve(t, data)

	t.Run("read", func(t *testing.T) {
		c, err := dial(t, 5*time.Second, 1, s.PortmapPort)
		if err != nil {
			t.Fatal(err)
		}
		f, err := c.Open(file, 1<<20)
		if err != nil {
			t.Fatal(err)
		}
		if f.Size() != int64(len(data)) {
			t.Fatalf("size = %d; want %d", f.Size(), len(data))
		}
		tests := []struct {
			name    string
			off     int64
			size    int
			wantErr error
		}{
			{name: "header", off: 0, size: 10},
			{name: "across blocks", off: BlockSize - 5, size: 2 * BlockSize},
			{name: "tail", off: 3 * BlockSize, size: 123},
			{name: "past end", off: int64(len(data)) - 100, size: 200, wantErr: io.EOF},
		}
		for _, tc := range tests {
			t.Run(tc.name, func(t *testing.T) {
				p := make([]byte, tc.size)
				n, err := f.ReadAt(p, tc.off)
				if !errors.Is(err, tc.wantErr) {
					t.Fatalf("err = %v; want %v", err, tc.wantErr)
				}
				want := data[tc.off:min(tc.off+int64(tc.size), int64(len(data)))]
				if !bytes.Equal(p[:n], want) {
					t.Fatalf("read %d bytes at %d that differ from the file", n, tc.off)
				}
			})
		}
		if got := f.Fetched(); got != int64(len(data)) {
			t.Fatalf("fetched %d bytes; want each block once (%d)", got, len(data))
		}
	})

	t.Run("open", func(t *testing.T) {
		c, err := dial(t, 5*time.Second, s.PortmapPort)
		if err != nil {
			t.Fatal(err)
		}
		tests := []struct {
			name    string
			path    string
			wantErr bool
		}{
			{name: "file", path: file},
			{name: "missing", path: filepath.Join(filepath.Dir(file), "other.mp3"), wantErr: true},
			{name: "directory", path: filepath.Dir(file), wantErr: true},
		}
		for _, tc := range tests {
			t.Run(tc.name, func(t *testing.T) {
				if _, err := c.Open(tc.path, 1<<20); (err != nil) != tc.wantErr {
					t.Fatalf("err = %v; want error %v", err, tc.wantErr)
				}
			})
		}
	})

	t.Run("budget", func(t *testing.T) {
		c, err := dial(t, 5*time.Second, s.PortmapPort)
		if err != nil {
			t.Fatal(err)
		}
		f, err := c.Open(file, BlockSize)
		if err != nil {
			t.Fatal(err)
		}
		if _, err := f.ReadAt(make([]byte, 10), 0); err != nil {
			t.Fatal(err)
		}
		if _, err := f.ReadAt(make([]byte, 10), BlockSize); !errors.Is(err, ErrBudget) {
			t.Fatalf("err = %v; want ErrBudget", err)
		}
	})

	t.Run("no portmap", func(t *testing.T) {
		start := time.Now()
		if _, err := dial(t, 300*time.Millisecond, 1); err == nil {
			t.Fatal("dialed a host without portmap")
		}
		if elapsed := time.Since(start); elapsed > 2*time.Second {
			t.Fatalf("gave up after %s; want the context deadline", elapsed)
		}
	})
}
