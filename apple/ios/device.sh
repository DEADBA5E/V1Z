#!/bin/sh
# device.sh <with|without> [seconds] [multicast|group]: the iPhone app onto the phone on this
# Mac's cable, development-signed with or without one entitlement (multicast unless the third
# word says group: the app group it shares with DEADSTREAM), launched with its console here.
# One build, signed either way, so what differs on the phone is that entitlement alone; the
# other one is signed in whenever the profile grants it. Multicast: with it the LINK page says
# the announce is going out, without it the error iOS refuses the send with. The group: with it
# the INPUT page says what DEADSTREAM's session on the phone gave, without it that iOS gave no
# container. V1Z_STREAM names the server V1Z syncs with for the run (a dev build stays off the
# live one: with another server named, V1Z reads DEADSTREAM's session and claims nothing).
# The console prints the LINK page, the ART-NET switch's name and the INPUT page's sync lines
# as they change (V1Z_CONSOLE), for [seconds] (default 60). The phone must be unlocked to launch. Needs the Apple Development
# identity in a keychain and the App Store Connect key ship.sh uses; it makes the development
# profile "com.deadba5e.v1z development" for the phone when there is none.
set -eu
cd "$(dirname "$0")"
BID=com.deadba5e.v1z
TEAM=4Y69XHF6L6
PROFILE="$BID development"
MULTICAST=com.apple.developer.networking.multicast
GROUPS_KEY=com.apple.security.application-groups
GROUP=group.app.deadca7.stream
usage() { echo "usage: device.sh <with|without> [seconds] [multicast|group]" >&2; exit 2; }
case "${1:-}" in with | without) how=$1 ;; *) usage ;; esac
seconds=${2:-60}
case "${3:-multicast}" in multicast | group) what=${3:-multicast} ;; *) usage ;; esac
die() { echo "device: $1" >&2; exit 1; }
export PATH=$HOME/.cargo/bin:/opt/homebrew/bin:$PATH LANG=en_US.UTF-8
RUBY=${RUBY:-$HOME/.rbenv/versions/3.4.5/bin/ruby}
[ -x "$RUBY" ] || RUBY=ruby
asc() { "$RUBY" asc.rb "$@"; }
prof() { "$RUBY" profile.rb "$@"; }
B=build
mkdir -p "$B"

J=$B/device.json
xcrun devicectl list devices --json-output "$J" > /dev/null 2>&1 || die "devicectl could not list devices"
set -- $("$RUBY" -rjson -e 'd = JSON.parse(File.read(ARGV[0])).dig("result", "devices").to_a.find { |x| x.dig("connectionProperties", "pairingState") == "paired" && x.dig("hardwareProperties", "platform") == "iOS" }
	puts d["identifier"], d.dig("hardwareProperties", "udid") if d' "$J")
[ $# = 2 ] || die "no paired iPhone is attached (xcrun devicectl list devices)"
DEVICE=$1 UDID=$2

P=$B/device-profile.json
MP=$B/device.mobileprovision
name=$(printf '%s' "$PROFILE" | sed 's/ /%20/g')
asc GET "/v1/profiles?filter%5Bname%5D=$name&filter%5BprofileType%5D=IOS_APP_DEVELOPMENT&limit=200" > "$P" 2> /dev/null ||
	die "App Store Connect refused the profile lookup"
for id in $(prof stale "$PROFILE" < "$P"); do
	asc DELETE "/v1/profiles/$id" > /dev/null 2>&1 || die "App Store Connect refused to delete the stale profile $id"
done
if [ -z "$(prof pick "$PROFILE" < "$P")" ]; then
	BREF=$(asc GET "/v1/bundleIds?filter%5Bidentifier%5D=$BID" 2> /dev/null | prof id "identifier=$BID")
	CERT=$(asc GET "/v1/certificates?filter%5BcertificateType%5D=DEVELOPMENT&limit=1" 2> /dev/null | prof id)
	DEV=$(asc GET "/v1/devices?filter%5Budid%5D=$UDID" 2> /dev/null | prof id)
	[ -n "$BREF" ] && [ -n "$CERT" ] && [ -n "$DEV" ] ||
		die "App Store Connect lacks the app ID, a development certificate or this phone ($UDID)"
	asc POST /v1/profiles "{\"data\":{\"type\":\"profiles\",\"attributes\":{\"name\":\"$PROFILE\",\"profileType\":\"IOS_APP_DEVELOPMENT\"},\"relationships\":{\"bundleId\":{\"data\":{\"type\":\"bundleIds\",\"id\":\"$BREF\"}},\"certificates\":{\"data\":[{\"type\":\"certificates\",\"id\":\"$CERT\"}]},\"devices\":{\"data\":[{\"type\":\"devices\",\"id\":\"$DEV\"}]}}}}" > "$P" 2> /dev/null ||
		die "App Store Connect refused the profile \"$PROFILE\""
fi
prof write "$PROFILE" "$MP" < "$P" > /dev/null
grep -aq "$UDID" "$MP" || die "the profile \"$PROFILE\" does not list this phone ($UDID): delete it at developer.apple.com and run again"
lacks=$(prof lacks "$MP" "$MULTICAST" "group:$GROUP")
grants() { case "$lacks" in *"$1"*) return 1 ;; esac; }
# signs <multicast|group>: the one under test as asked, the other when the profile grants it.
signs() {
	if [ "$1" = "$what" ]; then [ "$how" = with ]; else grants "$2"; fi
}
if [ "$how" = with ]; then
	case $what in
	multicast) grants "$MULTICAST" || die "the profile \"$PROFILE\" does not grant $MULTICAST" ;;
	group) grants "group:$GROUP" || die "the profile \"$PROFILE\" does not grant $GROUPS_KEY $GROUP: delete it at developer.apple.com and run again" ;;
	esac
fi

echo "device: build"
xcodebuild build -project V1Z.xcodeproj -scheme V1Z -configuration Release \
	-destination 'generic/platform=iOS' -derivedDataPath "$B/dd-device" \
	CODE_SIGNING_ALLOWED=NO TARGETED_DEVICE_FAMILY=1 \
	${VKD3D_SRC:+VKD3D_SRC="$VKD3D_SRC"} ${SPIRV_INCLUDE:+SPIRV_INCLUDE="$SPIRV_INCLUDE"} \
	> "$B/device-build.log" 2>&1 || {
	tail -30 "$B/device-build.log" >&2
	die "xcodebuild failed (see $B/device-build.log)"
}

APP=$B/device-$how/V1Z.app
rm -rf "$B/device-$how"
mkdir -p "$B/device-$how"
cp -R "$B/dd-device/Build/Products/Release-iphoneos/V1Z.app" "$APP"
cp "$MP" "$APP/embedded.mobileprovision"
E=$B/device-$how.entitlements
{
	printf '<?xml version="1.0" encoding="UTF-8"?>\n<plist version="1.0">\n<dict>\n'
	printf '\t<key>application-identifier</key>\n\t<string>%s.%s</string>\n' "$TEAM" "$BID"
	printf '\t<key>com.apple.developer.team-identifier</key>\n\t<string>%s</string>\n' "$TEAM"
	printf '\t<key>get-task-allow</key>\n\t<true/>\n'
	! signs multicast "$MULTICAST" || printf '\t<key>%s</key>\n\t<true/>\n' "$MULTICAST"
	! signs group "group:$GROUP" || printf '\t<key>%s</key>\n\t<array>\n\t\t<string>%s</string>\n\t</array>\n' "$GROUPS_KEY" "$GROUP"
	printf '</dict>\n</plist>\n'
} > "$E"
codesign -f -s "Apple Development" --entitlements "$E" --generate-entitlement-der "$APP" 2> /dev/null ||
	die "codesign failed (is the Apple Development identity in a keychain? security find-identity -v -p codesigning)"
echo "device: signed $how the $what entitlement:"
codesign -d --entitlements - --xml "$APP" 2> /dev/null | plutil -convert json -r -o - -
echo

xcrun devicectl device install app --device "$DEVICE" "$APP" > "$B/device-install.log" 2>&1 ||
	die "the install failed (see $B/device-install.log)"
echo "device: installed; launching for $seconds s"
L=$B/device-$how-console.log
xcrun devicectl device process launch --device "$DEVICE" --terminate-existing --console \
	--environment-variables "{\"V1Z_CONSOLE\":\"1\"${V1Z_STREAM:+,\"DEBUG_DEADSH0W_STREAM\":\"$V1Z_STREAM\"}}" "$BID" > "$L" 2>&1 &
pid=$!
trap 'kill $pid 2> /dev/null || true' EXIT
sleep "$seconds"
if grep -q "could not be, unlocked" "$L"; then
	die "the phone is locked: unlock it and run again (the app is installed)"
fi
grep '^drawer: ' "$L" || die "the app said nothing in $seconds s (see $L)"
