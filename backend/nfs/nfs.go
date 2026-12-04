package nfs

import (
	"context"
	"encoding/binary"
	"io"
	"net"
	"net/netip"
	"slices"
	"strings"
	"sync"
	"time"

	"github.com/cockroachdb/errors"
)

const (
	BlockSize = 32768
	MaxRead   = 8192
	NFSPort   = 2049
)

var PortmapPorts = []int{111, 50111}

const (
	attempt        = 400 * time.Millisecond
	mountMnt       = 1
	mountNumber    = 100005
	mountVersion   = 1
	nfsGetAttr     = 1
	nfsLookup      = 4
	nfsNumber      = 100003
	nfsRead        = 6
	nfsVersion     = 2
	portmapGetPort = 3
	portmapNumber  = 100000
	portmapVersion = 2
	protocolUDP    = 17
	typeRegular    = 1
)

var ErrBudget = errors.New("nfs: read budget exhausted")

type handle [32]byte

type Client struct {
	conn  *net.UDPConn
	ctx   context.Context
	mount netip.AddrPort
	nfs   netip.AddrPort
	xid   uint32
}

// ! Dial finds the MOUNT and NFS ports through whichever of portmaps answers first; ctx bounds every later call on the client.
func Dial(ctx context.Context, host netip.Addr, portmaps ...int) (*Client, error) {
	conn, err := net.ListenUDP("udp", nil)
	if err != nil {
		return nil, errors.Wrap(err, "nfs: listen")
	}
	c := &Client{conn: conn, ctx: ctx, xid: uint32(time.Now().UnixNano())}
	var to []netip.AddrPort
	for _, p := range portmaps {
		to = append(to, netip.AddrPortFrom(host.Unmap(), uint16(p)))
	}
	mount, from, err := c.getPort(to, mountNumber, mountVersion)
	if err != nil {
		_ = conn.Close()
		return nil, errors.Wrap(err, "nfs: portmap")
	}
	if mount == 0 {
		_ = conn.Close()
		return nil, errors.New("nfs: mount is not registered")
	}
	nfs, _, err := c.getPort([]netip.AddrPort{from}, nfsNumber, nfsVersion)
	if err != nil || nfs == 0 {
		nfs = NFSPort
	}
	c.mount, c.nfs = netip.AddrPortFrom(from.Addr(), mount), netip.AddrPortFrom(from.Addr(), nfs)
	return c, nil
}

func (c *Client) Close() error { return c.conn.Close() }

func (c *Client) getPort(to []netip.AddrPort, number, version uint32) (uint16, netip.AddrPort, error) {
	res, from, err := c.call(to, portmapNumber, portmapVersion, portmapGetPort, words(number, version, protocolUDP, 0))
	if err != nil {
		return 0, from, err
	}
	return uint16(res.uint32()), from, res.err
}

// ! Open resolves an absolute path one component at a time from the root export; budget caps the bytes the file may fetch.
func (c *Client) Open(path string, budget int64) (*File, error) {
	res, _, err := c.call([]netip.AddrPort{c.mount}, mountNumber, mountVersion, mountMnt, opaque([]byte("/")))
	if err != nil {
		return nil, errors.Wrap(err, "nfs: mount")
	}
	if stat := res.uint32(); stat != 0 || res.err != nil {
		return nil, errors.Newf("nfs: mount status %d", stat)
	}
	h := res.handle()
	for name := range strings.SplitSeq(strings.Trim(path, "/"), "/") {
		if name == "" {
			continue
		}
		if h, err = c.lookup(h, name); err != nil {
			return nil, errors.Wrapf(err, "nfs: lookup %q", name)
		}
	}
	kind, size, err := c.getAttr(h)
	if err != nil {
		return nil, err
	}
	if kind != typeRegular {
		return nil, errors.Newf("nfs: %s is not a regular file", path)
	}
	return &File{blocks: map[int64][]byte{}, budget: budget, c: c, h: h, size: size}, nil
}

func (c *Client) lookup(dir handle, name string) (handle, error) {
	res, err := c.nfsCall(nfsLookup, append(dir[:], opaque([]byte(name))...))
	if err != nil {
		return handle{}, err
	}
	return res.handle(), res.err
}

func (c *Client) getAttr(h handle) (kind uint32, size int64, err error) {
	res, err := c.nfsCall(nfsGetAttr, h[:])
	if err != nil {
		return 0, 0, err
	}
	kind = res.uint32()
	res.skip(16)
	size = int64(res.uint32())
	return kind, size, res.err
}

func (c *Client) read(h handle, offset int64, count int) ([]byte, error) {
	res, err := c.nfsCall(nfsRead, append(h[:], words(uint32(offset), uint32(count), 0)...))
	if err != nil {
		return nil, err
	}
	res.skip(68)
	return res.opaque(), res.err
}

func (c *Client) nfsCall(proc uint32, args []byte) (*decoder, error) {
	res, _, err := c.call([]netip.AddrPort{c.nfs}, nfsNumber, nfsVersion, proc, args)
	if err != nil {
		return nil, err
	}
	if stat := res.uint32(); stat != 0 {
		return nil, errors.Newf("nfs: status %d", stat)
	}
	return res, res.err
}

func (c *Client) call(to []netip.AddrPort, program, version, proc uint32, args []byte) (*decoder, netip.AddrPort, error) {
	c.xid++
	req := append(words(c.xid, 0, 2, program, version, proc, 0, 0, 0, 0), args...)
	buf := make([]byte, 1<<16)
	for c.ctx.Err() == nil {
		for _, addr := range to {
			if _, err := c.conn.WriteToUDPAddrPort(req, addr); err != nil {
				return nil, addr, errors.Wrapf(err, "nfs: send to %s", addr)
			}
		}
		deadline := time.Now().Add(attempt)
		if d, ok := c.ctx.Deadline(); ok && d.Before(deadline) {
			deadline = d
		}
		if err := c.conn.SetReadDeadline(deadline); err != nil {
			return nil, netip.AddrPort{}, errors.WithStack(err)
		}
		for {
			n, from, err := c.conn.ReadFromUDPAddrPort(buf)
			if err != nil {
				var ne net.Error
				if errors.As(err, &ne) && ne.Timeout() {
					break
				}
				return nil, from, errors.WithStack(err)
			}
			from = netip.AddrPortFrom(from.Addr().Unmap(), from.Port())
			res := &decoder{b: buf[:n]}
			if res.uint32() != c.xid || !slices.Contains(to, from) {
				continue
			}
			res.uint32()
			if accepted := res.uint32(); accepted != 0 {
				return nil, from, errors.Newf("nfs: call denied (%d)", accepted)
			}
			res.skip(4)
			res.opaque()
			if stat := res.uint32(); stat != 0 || res.err != nil {
				return nil, from, errors.Newf("nfs: call failed (%d)", stat)
			}
			res.b = append([]byte(nil), res.b...)
			return res, from, nil
		}
	}
	return nil, netip.AddrPort{}, errors.Wrap(c.ctx.Err(), "nfs: no reply")
}

type File struct {
	blocks  map[int64][]byte
	budget  int64
	c       *Client
	fetched int64
	h       handle
	mu      sync.Mutex
	size    int64
}

func (f *File) Size() int64 { return f.size }

func (f *File) Fetched() int64 {
	f.mu.Lock()
	defer f.mu.Unlock()
	return f.fetched
}

func (f *File) ReadAt(p []byte, off int64) (int, error) {
	f.mu.Lock()
	defer f.mu.Unlock()
	if off < 0 {
		return 0, errors.Newf("nfs: negative offset %d", off)
	}
	n := 0
	for n < len(p) {
		pos := off + int64(n)
		if pos >= f.size {
			return n, io.EOF
		}
		block, err := f.block(pos / BlockSize)
		if err != nil {
			return n, err
		}
		in := int(pos % BlockSize)
		if in >= len(block) {
			return n, io.ErrUnexpectedEOF
		}
		n += copy(p[n:], block[in:])
	}
	return n, nil
}

func (f *File) block(i int64) ([]byte, error) {
	if b, ok := f.blocks[i]; ok {
		return b, nil
	}
	count := int(min(BlockSize, f.size-i*BlockSize))
	if f.fetched+int64(count) > f.budget {
		return nil, errors.WithStack(ErrBudget)
	}
	b := make([]byte, 0, count)
	for len(b) < count {
		chunk, err := f.c.read(f.h, i*BlockSize+int64(len(b)), min(MaxRead, count-len(b)))
		if err != nil {
			return nil, err
		}
		if len(chunk) == 0 {
			break
		}
		b = append(b, chunk...)
	}
	f.fetched += int64(len(b))
	f.blocks[i] = b
	return b, nil
}

type decoder struct {
	b   []byte
	err error
}

func (d *decoder) next(n int) []byte {
	if d.err != nil {
		return nil
	}
	if n < 0 || n > len(d.b) {
		d.err = io.ErrUnexpectedEOF
		return nil
	}
	p := d.b[:n]
	d.b = d.b[n:]
	return p
}

func (d *decoder) skip(n int) { d.next(n) }

func (d *decoder) uint32() uint32 {
	p := d.next(4)
	if p == nil {
		return 0
	}
	return binary.BigEndian.Uint32(p)
}

func (d *decoder) opaque() []byte {
	n := int(d.uint32())
	p := d.next(n)
	d.next((4 - n%4) % 4)
	return p
}

func (d *decoder) handle() handle {
	var h handle
	copy(h[:], d.next(len(h)))
	return h
}

func words(values ...uint32) []byte {
	var b []byte
	for _, v := range values {
		b = binary.BigEndian.AppendUint32(b, v)
	}
	return b
}

func opaque(p []byte) []byte {
	b := append(words(uint32(len(p))), p...)
	return append(b, make([]byte, (4-len(p)%4)%4)...)
}
