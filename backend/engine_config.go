package main

import (
	"encoding/json"
	"os"
	"os/exec"
	"path/filepath"

	"github.com/DEADBA5E/V1Z/backend/engine"
	"github.com/cockroachdb/errors"
)

func engineSpecs(config string) ([]engine.Spec, error) {
	executable, err := os.Executable()
	if err != nil {
		return nil, errors.Wrap(err, "executable path")
	}
	specs := []engine.Spec{
		{Capabilities: engine.Capabilities{ExactPreset: true, Formats: []string{".milk"}, PCM: true, WarpSources: []string{"feedback-mesh"}}, Command: []string{executable, "-worker", "projectm"}, ID: "projectm", Name: "projectM"},
		{Capabilities: engine.Capabilities{ExactPreset: true, Formats: []string{".milk"}, PCM: true, WarpSources: []string{"feedback-mesh"}}, ID: "butterchurn", Name: "Butterchurn", Unavailable: "configure the browser worker in -engines"},
		{Capabilities: engine.Capabilities{}, ID: "canvas", Name: "Canvas", Unavailable: "a Canvas adapter requires its own preset format"},
		{Capabilities: engine.Capabilities{Formats: []string{".milk"}}, ID: "milkdrop2", Name: "MilkDrop 2.25c", Unavailable: "configure the Wine worker in -engines"},
		{Capabilities: engine.Capabilities{Formats: []string{".milk", ".milk2"}}, ID: "milkdrop3", Name: "MilkDrop3", Unavailable: "configure the Wine worker in -engines"},
	}
	if config != "" {
		data, err := os.ReadFile(config)
		if err != nil {
			return nil, errors.Wrap(err, "read engines")
		}
		var overrides []engine.Spec
		if err = json.Unmarshal(data, &overrides); err != nil {
			return nil, errors.Wrap(err, "decode engines")
		}
		seen := map[string]bool{}
		for _, spec := range overrides {
			if spec.ID == "" || seen[spec.ID] || len(spec.Command) == 0 {
				return nil, errors.New("engine configuration has duplicate ID or missing command")
			}
			seen[spec.ID] = true
			found := false
			for i := range specs {
				if specs[i].ID == spec.ID {
					specs[i] = spec
					found = true
					break
				}
			}
			if !found {
				specs = append(specs, spec)
			}
		}
	}
	for i := range specs {
		if len(specs[i].Command) == 0 {
			continue
		}
		command := specs[i].Command[0]
		if _, err := exec.LookPath(command); err != nil {
			specs[i].Unavailable = "worker executable unavailable: " + filepath.Base(command)
		}
	}
	return specs, nil
}
