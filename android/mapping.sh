#!/bin/sh
# Map the show onto a room from a Mac: PROJECTOR=ip:5555 sh android/mapping.sh
#   scan DIR        photograph the room, draw it in DIR as the projector sees it
#   photo DIR       one picture of the room, lit white
#   put FILE        map the show with FILE (a mapping.json)
#   off             show the whole picture again
#   screen OUT.png  what the projector's screen shows now
set -eu
here="$(cd "$(dirname "$0")" && pwd)"
files=/sdcard/Android/data/com.deadv1z.tv/files
activity=com.deadv1z.tv/.MainActivity
on() { adb ${PROJECTOR:+-s "$PROJECTOR"} "$@" </dev/null; }

shoot() {
	on shell "pm grant com.deadv1z.tv android.permission.CAMERA; rm -f $files/scan/result; am start -n $activity" >/dev/null
	sleep 2
	on shell "am start -n $activity --ei scan $1" >/dev/null 2>&1
	tries=0
	until said="$(on shell "cat $files/scan/result 2>/dev/null")" && [ -n "$said" ]; do
		tries=$((tries + 1))
		[ $tries -lt 90 ] || { echo "the scan never ended" >&2; exit 1; }
		sleep 1
	done
	case "$said" in done*) ;; *) echo "scan $said" >&2; exit 1 ;; esac
	mkdir -p "$2"
	on pull "$files/scan/." "$2" >/dev/null
}

case "${1:-}" in
scan)
	shoot 38 "$2"
	uv run -q "$here/scan.py" "$2"
	;;
photo) shoot 1 "$2" ;;
put)
	python3 -m json.tool "$2" >/dev/null
	on push "$2" "$files/.mapping.new" >/dev/null
	on shell "touch $files/.mapping.new && mv $files/.mapping.new $files/mapping.json"
	;;
off) on shell "rm -f $files/mapping.json" ;;
screen)
	on shell 'screencap -p /data/local/tmp/v1z.png' >/dev/null 2>&1
	on pull /data/local/tmp/v1z.png "$2" >/dev/null
	on shell 'rm /data/local/tmp/v1z.png'
	;;
*) sed -n '2,7p' "$0" >&2; exit 2 ;;
esac
