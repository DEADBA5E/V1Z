package main

import (
	"bytes"
	"context"
	"fmt"
	"image"
	_ "image/jpeg"
	_ "image/png"
	"io"
	"net/netip"

	"github.com/DEADBA5E/V1Z/backend/nfs"
	"github.com/cockroachdb/errors"
	"github.com/tommyo123/mtag"
)

const (
	maxTagImage = 8 << 20
	maxTagRead  = 16 << 20
)

type taggedImage struct {
	data   []byte
	front  bool
	height int
	width  int
}

// ! L1NK serves rekordbox's small export JPEG over dbserver, so the full-size cover comes from the audio file's tags over its NFS export.
func nfsTagArtwork(ctx context.Context, ip, path string, portmaps ...int) ([]byte, error) {
	host, err := netip.ParseAddr(ip)
	if err != nil {
		return nil, errors.Wrapf(err, "artwork host %q", ip)
	}
	c, err := nfs.Dial(ctx, host, portmaps...)
	if err != nil {
		return nil, err
	}
	defer c.Close()
	f, err := c.Open(path, maxTagRead)
	if err != nil {
		return nil, err
	}
	return tagArtwork(f, f.Size())
}

func tagArtwork(src io.ReaderAt, size int64) (art []byte, err error) {
	defer func() {
		if r := recover(); r != nil {
			art, err = nil, errors.Newf("tag parser panic: %v", r)
		}
	}()
	m, err := mtag.OpenSource(src, size, mtag.WithReadOnly(), mtag.WithSkipAttachments())
	if err != nil {
		return nil, errors.Wrap(err, "read tags")
	}
	defer m.Close()
	var best *taggedImage
	for _, p := range m.Images() {
		if len(p.Data) == 0 || len(p.Data) > maxTagImage {
			continue
		}
		cfg, format, err := image.DecodeConfig(bytes.NewReader(p.Data))
		if err != nil || (format != "jpeg" && format != "png") {
			continue
		}
		img := &taggedImage{data: p.Data, front: p.Type == mtag.PictureCoverFront, height: cfg.Height, width: cfg.Width}
		if best == nil || img.better(best) {
			best = img
		}
	}
	if best == nil {
		return nil, errors.New("no embedded jpeg or png")
	}
	return best.data, nil
}

func (a *taggedImage) better(b *taggedImage) bool {
	if a.front != b.front {
		return a.front
	}
	return a.width*a.height > b.width*b.height
}

func imageSize(b []byte) string {
	cfg, format, err := image.DecodeConfig(bytes.NewReader(b))
	if err != nil {
		return ""
	}
	return fmt.Sprintf("%dx%d %s", cfg.Width, cfg.Height, format)
}
