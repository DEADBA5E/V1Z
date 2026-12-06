package engine

import (
	"bufio"
	"encoding/json"
	"io"
	"sync"

	"github.com/cockroachdb/errors"
)

const Protocol = 1
const MaxFrameBytes = 3840 * 2160 * 4

type Capabilities struct {
	ExactPreset bool     `json:"exactPreset"`
	Formats     []string `json:"formats"`
	PCM         bool     `json:"pcm"`
	Seed        bool     `json:"seed"`
	Stepping    bool     `json:"stepping"`
	WarpSources []string `json:"warpSources,omitempty"`
}

type Spec struct {
	Capabilities Capabilities `json:"capabilities"`
	Command      []string     `json:"command"`
	Env          []string     `json:"env,omitempty"`
	ID           string       `json:"id"`
	Name         string       `json:"name"`
	Unavailable  string       `json:"unavailable,omitempty"`
}

type Command struct {
	BeatSensitivity float64 `json:"beatSensitivity,omitempty"`
	FPS             int     `json:"fps,omitempty"`
	Height          int     `json:"height,omitempty"`
	PCM             []byte  `json:"pcm,omitempty"`
	Preset          string  `json:"preset,omitempty"`
	Protocol        int     `json:"protocol,omitempty"`
	Request         uint64  `json:"request,omitempty"`
	SampleOffset    uint64  `json:"sampleOffset,omitempty"`
	SampleRate      int     `json:"sampleRate,omitempty"`
	Textures        string  `json:"textures,omitempty"`
	Type            string  `json:"type"`
	Width           int     `json:"width,omitempty"`
}

type Event struct {
	Bytes    int        `json:"bytes,omitempty"`
	Height   int        `json:"height,omitempty"`
	Message  string     `json:"message,omitempty"`
	Protocol int        `json:"protocol"`
	Request  uint64     `json:"request"`
	Seconds  float64    `json:"seconds,omitempty"`
	Sequence uint64     `json:"sequence,omitempty"`
	Type     string     `json:"type"`
	Version  string     `json:"version,omitempty"`
	Warp     *WarpField `json:"warp,omitempty"`
	Width    int        `json:"width,omitempty"`
}

type Frame struct {
	Event
	Pixels []byte
}

type Writer struct {
	mu  sync.Mutex
	out io.Writer
}

func NewWriter(out io.Writer) *Writer { return &Writer{out: out} }
func (w *Writer) Write(e Event, pixels []byte) error {
	w.mu.Lock()
	defer w.mu.Unlock()
	e.Protocol = Protocol
	e.Bytes = len(pixels)
	if err := json.NewEncoder(w.out).Encode(e); err != nil {
		return errors.Wrap(err, "write engine event")
	}
	if len(pixels) > 0 {
		if n, err := w.out.Write(pixels); err != nil {
			return errors.Wrap(err, "write frame")
		} else if n != len(pixels) {
			return io.ErrShortWrite
		}
	}
	return nil
}

const maxEventBytes = 8 << 20

func readLine(r *bufio.Reader, limit int) ([]byte, error) {
	var line []byte
	for {
		chunk, err := r.ReadSlice('\n')
		if len(line)+len(chunk) > limit {
			return nil, errors.New("engine event too large")
		}
		if err == nil && line == nil {
			return chunk, nil
		}
		line = append(line, chunk...)
		if err == nil {
			return line, nil
		}
		if !errors.Is(err, bufio.ErrBufferFull) {
			return nil, err
		}
	}
}

func Read(r *bufio.Reader) (Frame, error) {
	var f Frame
	line, err := readLine(r, maxEventBytes)
	if err != nil {
		return f, errors.Wrap(err, "read engine event")
	}
	if err = json.Unmarshal(line, &f.Event); err != nil {
		return f, errors.Wrap(err, "decode engine event")
	}
	if f.Protocol != Protocol {
		return f, errors.New("unsupported engine protocol")
	}
	if f.Type != "frame" {
		if f.Bytes != 0 {
			return f, errors.New("unexpected event payload")
		}
		return f, nil
	}
	if f.Width < 1 || f.Height < 1 || f.Width > 3840 || f.Height > 2160 || f.Bytes != f.Width*f.Height*4 || f.Bytes > MaxFrameBytes {
		return f, errors.New("invalid RGBA frame dimensions")
	}
	if f.Warp != nil && (!f.Warp.Valid() || f.Warp.Request != f.Request || f.Warp.Sequence != f.Sequence || f.Warp.Seconds != f.Seconds) {
		return f, errors.New("invalid or unsynchronized warp field")
	}
	f.Pixels = make([]byte, f.Bytes)
	if _, err = io.ReadFull(r, f.Pixels); err != nil {
		return Frame{}, errors.Wrap(err, "read RGBA frame")
	}
	return f, nil
}
