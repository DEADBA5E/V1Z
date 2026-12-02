package main

import "path/filepath"

type defaults struct{ font, fontBold, presets string }

func platformDefaults(home string) defaults {
	return defaults{
		font:     "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
		fontBold: "/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf",
		presets:  filepath.Join(home, ".local/share/deadca7/visualizer/CreamOfTheCrop/Presets"),
	}
}
