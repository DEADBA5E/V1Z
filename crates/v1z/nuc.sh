#!/bin/sh
set -eu
root=$(cd "$(dirname "$0")/../.." && pwd)
run=$root/run
pid=$run/v1z.pid
wpe=${WPE_PREFIX:-$HOME/hud-spike/deps/wpe-prefix}

stop() {
	if [ -f "$pid" ] && kill -INT "$(cat "$pid")" 2>/dev/null; then
		for _ in 1 2 3 4 5 6 7 8 9 10; do kill -0 "$(cat "$pid")" 2>/dev/null || break; sleep 0.3; done
		kill -KILL "$(cat "$pid")" 2>/dev/null || true
	fi
	rm -f "$pid"
}

case ${1:-} in
start)
	shift
	stop
	systemctl --user stop v1z deadca7-compositor
	mkdir -p "$run"
	cd "$run"
	MESA_SHADER_CACHE_MAX_SIZE=${MESA_SHADER_CACHE_MAX_SIZE:-4G} LD_LIBRARY_PATH=$wpe/lib setsid nohup "$root/target/release/v1z" --shots "$run/shots" "$@" > v1z.log 2>&1 < /dev/null &
	echo $! > "$pid"
	sleep 3
	tail -n 5 v1z.log
	;;
stop) stop ;;
restore)
	stop
	systemctl --user start deadca7-compositor v1z
	systemctl --user is-active deadca7-compositor v1z
	;;
*) echo "usage: $0 start [v1z args] | stop | restore" >&2; exit 2 ;;
esac
