package main

import "path/filepath"

type defaults struct{ font, fontBold, presets string }

func platformDefaults(home string) defaults {
	return defaults{
		font:     "/System/Library/Fonts/Supplemental/Arial.ttf",
		fontBold: "/System/Library/Fonts/Supplemental/Arial Bold.ttf",
		presets:  filepath.Join(home, "Library/Application Support/DEADCA7/presets-cream-of-the-crop"),
	}
}
