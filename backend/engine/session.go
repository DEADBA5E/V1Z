package engine

import (
	"bufio"
	"context"
	"encoding/json"
	"io"
	"os"
	"os/exec"
	"sync"
	"sync/atomic"
	"time"

	"github.com/cockroachdb/errors"
)

type Session struct {
	Done     chan struct{}
	Frames   chan Frame
	cancel   context.CancelFunc
	commands chan Command
	dropped  atomic.Uint64
	err      error
	mu       sync.Mutex
}

func Start(parent context.Context, spec Spec, init Command) (*Session, error) {
	if spec.Unavailable != "" {
		return nil, errors.New(spec.Unavailable)
	}
	if len(spec.Command) == 0 {
		return nil, errors.New("engine has no worker command")
	}
	ctx, cancel := context.WithCancel(parent)
	cmd := exec.CommandContext(ctx, spec.Command[0], spec.Command[1:]...)
	cmd.Env = append(os.Environ(), spec.Env...)
	cmd.Stderr = os.Stderr
	cmd.WaitDelay = 2 * time.Second
	cmd.Cancel = func() error { return cmd.Process.Signal(os.Interrupt) }
	in, err := cmd.StdinPipe()
	if err != nil {
		cancel()
		return nil, errors.Wrap(err, "engine stdin")
	}
	out, err := cmd.StdoutPipe()
	if err != nil {
		cancel()
		return nil, errors.Wrap(err, "engine stdout")
	}
	if err = cmd.Start(); err != nil {
		cancel()
		return nil, errors.Wrap(err, "start engine")
	}
	s := &Session{Done: make(chan struct{}), Frames: make(chan Frame, 2), cancel: cancel, commands: make(chan Command, 8)}
	init.Type = "init"
	init.Protocol = Protocol
	s.commands <- init
	go s.write(ctx, in)
	go func() {
		defer close(s.Done)
		defer close(s.Frames)
		defer cancel()
		r := bufio.NewReaderSize(out, 64<<10)
		for {
			f, e := Read(r)
			if e != nil {
				if ctx.Err() == nil {
					s.setError(e)
				}
				break
			}
			if f.Request != init.Request {
				s.setError(errors.New("worker returned wrong request ID"))
				break
			}
			if f.Type == "error" {
				s.setError(errors.New(f.Message))
				break
			}
			if f.Type != "frame" {
				continue
			}
			select {
			case s.Frames <- f:
			case <-ctx.Done():
				break
			}
			if ctx.Err() != nil {
				break
			}
		}
		cancel()
		if e := cmd.Wait(); e != nil && s.Err() == nil && parent.Err() == nil {
			s.setError(errors.Wrap(e, "engine exited"))
		}
	}()
	return s, nil
}

func (s *Session) write(ctx context.Context, in io.WriteCloser) {
	defer in.Close()
	encoder := json.NewEncoder(in)
	for {
		select {
		case <-ctx.Done():
			return
		case c := <-s.commands:
			if err := encoder.Encode(c); err != nil {
				s.setError(errors.Wrap(err, "send engine command"))
				s.cancel()
				return
			}
		}
	}
}
func (s *Session) Send(c Command) bool {
	select {
	case <-s.Done:
		return false
	default:
	}
	select {
	case s.commands <- c:
		return true
	default:
		if c.Type == "audio" {
			s.dropped.Add(1)
		}
		return false
	}
}
func (s *Session) Close()          { s.cancel() }
func (s *Session) Dropped() uint64 { return s.dropped.Load() }
func (s *Session) Err() error      { s.mu.Lock(); defer s.mu.Unlock(); return s.err }
func (s *Session) setError(err error) {
	s.mu.Lock()
	defer s.mu.Unlock()
	if s.err == nil {
		s.err = err
	}
}
