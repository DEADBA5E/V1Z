#!/bin/sh
# ! Regenerates the native md2-render references the frame comparison test reads.
set -eu
md2=${MD2_RENDER:?set MD2_RENDER to a native md2-render binary}
presets=${MILKDROP_PRESETS:-"$HOME/Library/Application Support/DEADCA7/CreamOfTheCrop/Presets"}
out=$(cd "$(dirname "$0")" && pwd)/reference
mkdir -p "$out"
cd "$(dirname "$md2")"
while read -r n path; do
	for f in 1 120; do
		DXVK_WSI_DRIVER=SDL3 DYLD_FALLBACK_LIBRARY_PATH=/opt/homebrew/lib DXVK_LOG_LEVEL=none DXVK_LOG_PATH=none \
			"$md2" -preset "$presets/$path" -frames $f -size 640x360 -seed 1 -audio pulse -print-state -out "$out/$n-f$f.png" > "$out/$n-f$f.txt" 2>/dev/null
	done
done < "$(dirname "$0")/data/twelve.txt"
