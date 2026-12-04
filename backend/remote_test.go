package main

import (
	"net"
	"testing"
)

func TestRemote(t *testing.T) {
	t.Run("url", func(t *testing.T) {
		lan := func() net.IP { return net.IPv4(10, 0, 0, 64) }
		none := func() net.IP { return nil }
		tests := []struct {
			addr string
			lan  func() net.IP
			name string
			want string
		}{
			{addr: ":8790", lan: lan, name: "all interfaces", want: "http://10.0.0.64:8790/"},
			{addr: "0.0.0.0:8790", lan: lan, name: "unspecified", want: "http://10.0.0.64:8790/"},
			{addr: "192.168.1.5:80", lan: lan, name: "fixed host", want: "http://192.168.1.5:80/"},
			{addr: ":8790", lan: none, name: "no network"},
			{addr: "8790", lan: lan, name: "bad address"},
		}
		for _, tc := range tests {
			t.Run(tc.name, func(t *testing.T) {
				if got := remoteURL(tc.addr, tc.lan); got != tc.want {
					t.Fatalf("remoteURL(%q) = %q; want %q", tc.addr, got, tc.want)
				}
			})
		}
	})

	t.Run("qr", func(t *testing.T) {
		modules, size, err := qrModules("http://10.0.0.64:8790/")
		if err != nil {
			t.Fatal(err)
		}
		if size < 21 || len(modules) != size*size {
			t.Fatalf("size = %d with %d modules", size, len(modules))
		}
		for _, corner := range [][2]int{{0, 0}, {size - 7, 0}, {0, size - 7}} {
			if modules[corner[1]*size+corner[0]] != 1 {
				t.Fatalf("finder pattern missing at %v", corner)
			}
		}
	})

	t.Run("preset name", func(t *testing.T) {
		if got := presetName("Drawing/Trails/fishbrain - lovecraft.milk"); got != "fishbrain - lovecraft" {
			t.Fatalf("presetName = %q", got)
		}
	})
}
