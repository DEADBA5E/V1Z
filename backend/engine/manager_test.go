package engine

import (
	"context"
	"encoding/json"
	"os"
	"testing"
	"time"
)

func TestWorkerProcess(t *testing.T) {
	t.Run("behavior", func(t *testing.T) {
		for _, name := range []string{"WorkerProcess"} {
			t.Run(name, func(t *testing.T) {
				if os.Getenv("V1Z_ENGINE_TEST") != "1" {
					return
				}
				var command Command
				if json.NewDecoder(os.Stdin).Decode(&command) != nil {
					os.Exit(2)
				}
				writer := NewWriter(os.Stdout)
				if command.Preset == "bad.milk" {
					_ = writer.Write(Event{Message: "test failure", Request: command.Request, Type: "error"}, nil)
					os.Exit(0)
				}
				for {
					if writer.Write(Event{Height: 1, Request: command.Request, Type: "frame", Width: 1}, []byte{255, 0, 0, 255}) != nil {
						os.Exit(0)
					}
					if command.Preset == "always-crash.milk" || (command.Preset == "crash-once.milk" && command.Request == 1) {
						os.Exit(0)
					}
					time.Sleep(10 * time.Millisecond)
				}
			})
		}
	})
}

func TestManagerKeepsActiveEngineOnFailedReplacement(t *testing.T) {
	t.Run("behavior", func(t *testing.T) {
		for _, name := range []string{"ManagerKeepsActiveEngineOnFailedReplacement"} {
			t.Run(name, func(t *testing.T) {
				results := make(chan bool, 8)
				spec := Spec{Capabilities: Capabilities{Formats: []string{".milk"}}, Command: []string{os.Args[0], "-test.run=^TestWorkerProcess$"}, Env: []string{"V1Z_ENGINE_TEST=1"}, ID: "projectm"}
				manager := NewManager([]Spec{spec}, Command{Height: 1, Width: 1}, nil, func(_ string, ok bool, _ string, _ float64) { results <- ok })
				defer manager.Close()
				manager.Load("good.milk")
				wait := func(want bool) {
					t.Helper()
					select {
					case got := <-results:
						if got != want {
							t.Fatalf("result %v, want %v", got, want)
						}
					case <-time.After(5 * time.Second):
						t.Fatal("worker timed out")
					}
				}
				wait(true)
				manager.Load("bad.milk")
				wait(false)
				status := manager.Status()
				if status.Active != "projectm" || status.Pending || status.LastError != "test failure" {
					t.Fatalf("lost active engine: %+v", status)
				}
			})
		}
	})
}
func TestSessionClose(t *testing.T) {
	t.Run("behavior", func(t *testing.T) {
		for _, name := range []string{"SessionClose"} {
			t.Run(name, func(t *testing.T) {
				session, err := Start(context.Background(), Spec{Command: []string{os.Args[0], "-test.run=^TestWorkerProcess$"}, Env: []string{"V1Z_ENGINE_TEST=1"}}, Command{Preset: "good.milk", Request: 3})
				if err != nil {
					t.Fatal(err)
				}
				session.Close()
				select {
				case <-session.Done:
				case <-time.After(3 * time.Second):
					t.Fatal("worker did not stop")
				}
			})
		}
	})
}

func TestManagerCrashRecovery(t *testing.T) {
	if testing.Short() {
		t.Skip("spawns crashing worker processes")
	}
	t.Run("runtime failures", func(t *testing.T) {
		for _, tc := range []struct {
			name    string
			preset  string
			request uint64
		}{
			{name: "recovers transient crash", preset: "crash-once.milk", request: 2},
			{name: "bounds repeated crashes", preset: "always-crash.milk", request: 3},
		} {
			t.Run(tc.name, func(t *testing.T) {
				results := make(chan bool, 16)
				spec := Spec{Capabilities: Capabilities{Formats: []string{".milk"}}, Command: []string{os.Args[0], "-test.run=^TestWorkerProcess$"}, Env: []string{"V1Z_ENGINE_TEST=1"}, ID: "projectm"}
				manager := NewManager([]Spec{spec}, Command{Height: 1, Width: 1}, nil, func(_ string, ok bool, _ string, _ float64) { results <- ok })
				defer manager.Close()
				manager.Load(tc.preset)
				deadline := time.NewTimer(5 * time.Second)
				defer deadline.Stop()
				ticker := time.NewTicker(20 * time.Millisecond)
				defer ticker.Stop()
				for {
					select {
					case ok := <-results:
						if !ok {
							if tc.request == 3 {
								return
							}
							t.Fatal("runtime failure blacklisted preset")
						}
					case <-deadline.C:
						t.Fatalf("recovery timed out: %+v", manager.Status())
					case <-ticker.C:
						status := manager.Status()
						if status.Request != tc.request || status.Pending {
							continue
						}
						if tc.request == 2 && status.Active == "projectm" && status.LastError == "" {
							return
						}

					}
				}
			})
		}
	})
}
