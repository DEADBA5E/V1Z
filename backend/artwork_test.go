package main

import (
	"bytes"
	"context"
	"encoding/binary"
	"image"
	"image/jpeg"
	"image/png"
	"net/netip"
	"os"
	"path/filepath"
	"testing"
	"time"

	l1nk "github.com/DEADBA5E/L1NK/nfs"
)

type apic struct {
	data []byte
	kind byte
	mime string
}

func encodeImage(t *testing.T, format string, w, h int) []byte {
	t.Helper()
	img := image.NewRGBA(image.Rect(0, 0, w, h))
	var buf bytes.Buffer
	var err error
	if format == "png" {
		err = png.Encode(&buf, img)
	} else {
		err = jpeg.Encode(&buf, img, nil)
	}
	if err != nil {
		t.Fatal(err)
	}
	return buf.Bytes()
}

func id3(pictures ...apic) []byte {
	var frames []byte
	for _, p := range pictures {
		body := append([]byte{0}, p.mime...)
		body = append(body, 0, p.kind, 0)
		body = append(body, p.data...)
		frames = append(frames, "APIC"...)
		frames = binary.BigEndian.AppendUint32(frames, uint32(len(body)))
		frames = append(frames, 0, 0)
		frames = append(frames, body...)
	}
	n := len(frames)
	out := append([]byte("ID3\x03\x00\x00"), byte(n>>21&0x7f), byte(n>>14&0x7f), byte(n>>7&0x7f), byte(n&0x7f))
	out = append(out, frames...)
	frame := append([]byte{0xff, 0xfb, 0x90, 0x64}, make([]byte, 413)...)
	for range 8 {
		out = append(out, frame...)
	}
	return out
}

func TestTagArtwork(t *testing.T) {
	front := encodeImage(t, "jpeg", 64, 64)
	back := encodeImage(t, "png", 128, 128)
	small := encodeImage(t, "png", 16, 16)

	t.Run("choose", func(t *testing.T) {
		tests := []struct {
			file    []byte
			name    string
			want    []byte
			wantErr bool
		}{
			{file: id3(apic{data: back, kind: 4, mime: "image/png"}, apic{data: front, kind: 3, mime: "image/jpeg"}), name: "front cover over larger back", want: front},
			{file: id3(apic{data: small, kind: 0, mime: "image/png"}, apic{data: back, kind: 4, mime: "image/png"}), name: "largest without a front cover", want: back},
			{file: id3(apic{data: []byte("not an image"), kind: 3, mime: "image/jpeg"}, apic{data: small, kind: 0, mime: "image/png"}), name: "skips undecodable", want: small},
			{file: id3(), name: "no pictures", wantErr: true},
			{file: []byte("garbage that is not audio"), name: "not audio", wantErr: true},
		}
		for _, tc := range tests {
			t.Run(tc.name, func(t *testing.T) {
				got, err := tagArtwork(bytes.NewReader(tc.file), int64(len(tc.file)))
				if (err != nil) != tc.wantErr {
					t.Fatalf("err = %v; want error %v", err, tc.wantErr)
				}
				if !bytes.Equal(got, tc.want) {
					t.Fatalf("got %d bytes (%s); want %d bytes", len(got), imageSize(got), len(tc.want))
				}
			})
		}
	})

	t.Run("over nfs", func(t *testing.T) {
		dir, err := filepath.EvalSymlinks(t.TempDir())
		if err != nil {
			t.Fatal(err)
		}
		file := filepath.Join(dir, "Contents", "Cover Song.mp3")
		if err := os.MkdirAll(filepath.Dir(file), 0o755); err != nil {
			t.Fatal(err)
		}
		if err := os.WriteFile(file, id3(apic{data: front, kind: 3, mime: "image/jpeg"}), 0o644); err != nil {
			t.Fatal(err)
		}
		loopback := netip.AddrFrom4([4]byte{127, 0, 0, 1})
		s := &l1nk.Server{Addrs: []netip.Addr{loopback}, Files: []string{file}, Groups: []string{"127.0.0.1/255.0.0.0"}}
		if err := s.Listen(); err != nil {
			t.Fatal(err)
		}
		ctx, cancel := context.WithTimeout(context.Background(), 5*time.Second)
		defer cancel()
		done := make(chan error, 1)
		go func() { done <- s.Serve(ctx) }()
		got, err := nfsTagArtwork(ctx, "127.0.0.1", file, s.PortmapPort)
		cancel()
		<-done
		if err != nil {
			t.Fatal(err)
		}
		if size := imageSize(got); size != "64x64 jpeg" {
			t.Fatalf("artwork = %q; want the 64x64 front cover", size)
		}
	})
}
