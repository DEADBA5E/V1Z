#!/bin/sh
# ship.sh [--check|--archive]: the iPhone app onto TestFlight, in the App Store Connect record
# for com.deadba5e.v1z. Runs on the Mac that has the build keychain and the
# App Store Connect key under ~/.hive/var.
#   --check    ask App Store Connect (app ID, profile, record); no archive
#   --archive  sign and archive, read the entitlements back; no upload
# The project keeps com.deadba5e.v1z and automatic signing for Xcode; everything for the
# record is passed to xcodebuild here. The build carries the multicast entitlement and the app
# group it shares with DEADSTREAM, each when the profile grants it. V1Z_BUILD and V1Z_SHA name the build where there is no git (a copied tree);
# VKD3D_SRC and SPIRV_INCLUDE pass through to build-rust.sh.
set -eu
cd "$(dirname "$0")"
BID=com.deadba5e.v1z
TEAM=4Y69XHF6L6
PROFILE="$BID appstore"
MULTICAST=com.apple.developer.networking.multicast
GROUPS_KEY=com.apple.security.application-groups
GROUP=group.app.deadca7.stream
mode=upload
case "${1:-}" in
"") ;;
--check) mode=check ;;
--archive) mode=archive ;;
*) echo "usage: ship.sh [--check|--archive]" >&2; exit 2 ;;
esac
B=build
STEP=start
die() { trap - EXIT; echo "ship: $1" >&2; exit 1; }
trap 'rc=$?; [ "$rc" = 0 ] || echo "ship: exit $rc during $STEP" >&2' EXIT
[ "$(uname)" = Darwin ] || die "the iPhone app ships from a Mac"

if [ -z "${V1Z_SHIPPING:-}" ]; then
	trap - EXIT
	V1Z_SHIPPING=1 exec /usr/bin/lockf "$(getconf DARWIN_USER_TEMP_DIR)/.v1z-ship.lock" sh ./ship.sh "$@"
fi
# rustup's cargo ahead of Homebrew's: build-rust.sh takes the first cargo on PATH, and a Mac
# with Homebrew's rust has an older one there.
export PATH=$HOME/.cargo/bin:/opt/homebrew/bin:$PATH LANG=en_US.UTF-8
V=${HIVE_VAR:-$HOME/.hive/var}
KC=${V1Z_KEYCHAIN:-$HOME/Library/Keychains/hive-build.keychain-db}
RUBY=${RUBY:-$HOME/.rbenv/versions/3.4.5/bin/ruby}
[ -x "$RUBY" ] || RUBY=ruby
asc() { "$RUBY" asc.rb "$@"; }
prof() { "$RUBY" profile.rb "$@"; }
why() {
	w=$(grep -m1 -E 'error:|ERROR|Redundant|must be higher|failed' "$1" | cut -c1-300)
	echo "${w:-no error line; see $1}"
}
WWDR=https://www.apple.com/certificateauthority/AppleWWDRCAG3.cer
WWDR_SHA256=dcf21878c77f4198e4b4614f03d696d89c66c66008d4244e1b99161aac91601f
# make_keychain <keychain>: the build keychain anew from the studio blob's materials in $V
# (HIVE_KEYCHAIN_PASSWORD, dist.key and dist.pem), when it is absent or its password no longer
# opens it (a rebuilt Mac, a rotated password). Apple's WWDR G3 intermediate comes from
# apple.com, checked against its sha256; HIVE_WWDR_CER names a local copy instead. The keychain
# gets no lock timeout, codesign's partition list and the front of the search list.
make_keychain() {
	KC=$1
	for f in dist.key dist.pem; do
		[ -s "$V/$f" ] || die "$V/$f is missing (hive keys sync renders it from the studio blob)"
	done
	W=$B/wwdr.cer
	if [ -n "${HIVE_WWDR_CER:-}" ]; then cp "$HIVE_WWDR_CER" "$W"; else curl -fsS -o "$W" "$WWDR"; fi
	[ "$(shasum -a 256 < "$W" | cut -c1-64)" = "$WWDR_SHA256" ] ||
		die "$WWDR is not the WWDR G3 certificate (sha256 differs)"
	security delete-keychain "$KC" 2>/dev/null || true
	security create-keychain -p "$HIVE_KEYCHAIN_PASSWORD" "$KC" || die "could not make the build keychain $KC"
	security set-keychain-settings "$KC"
	security unlock-keychain -p "$HIVE_KEYCHAIN_PASSWORD" "$KC" || die "could not unlock the new build keychain $KC"
	security import "$V/dist.key" -k "$KC" -t priv -f openssl -T /usr/bin/codesign -T /usr/bin/security >/dev/null ||
		die "could not import the distribution key into $KC"
	security import "$V/dist.pem" -k "$KC" -t cert -f pemseq >/dev/null ||
		die "could not import the distribution certificate into $KC"
	security import "$W" -k "$KC" -t cert >/dev/null ||
		die "could not import the WWDR G3 certificate into $KC"
	security set-key-partition-list -S apple-tool:,apple:,codesign: -s -k "$HIVE_KEYCHAIN_PASSWORD" "$KC" >/dev/null
	rm -f "$W"
	eval "set -- $(security list-keychains -d user | tr -d ' ' | tr '\n' ' ')"
	security list-keychains -d user -s "$KC" "$@"
}
mkdir -p "$B"
for f in asc.env dist-cert.json build-keychain.env; do
	[ -s "$V/$f" ] || die "$V/$f is missing or empty"
done

if [ "$mode" != check ]; then
	if [ -z "${V1Z_BUILD:-}" ] && [ -n "$(git status --porcelain --untracked-files=no)" ]; then
		die "commit first (the build number is the commit count)"
	fi
	N=${V1Z_BUILD:-$(git rev-list --count HEAD)}
	SHA=${V1Z_SHA:-$(git rev-parse --short HEAD)}
fi

STEP="the app ID lookup"
R=$(asc GET "/v1/bundleIds?filter%5Bidentifier%5D=$BID") || die "App Store Connect refused the app ID lookup (the error above)"
BREF=$(printf '%s' "$R" | prof id "identifier=$BID")
[ -n "$BREF" ] || die "the app ID $BID is not registered (developer.apple.com, Identifiers)"

STEP="the profile lookup"
P=$B/ship-profile.json
MP=$B/ship.mobileprovision
asc GET "/v1/profiles?filter%5Bname%5D=$(printf '%s' "$PROFILE" | sed 's/ /%20/g')&filter%5BprofileType%5D=IOS_APP_STORE&limit=200" > "$P" ||
	die "App Store Connect refused the profile lookup (the error above)"
for id in $(prof stale "$PROFILE" < "$P"); do
	STEP="deleting the stale profile $id"
	asc DELETE "/v1/profiles/$id" > /dev/null || die "App Store Connect refused to delete the stale profile $id (the error above)"
done
if [ -z "$(prof pick "$PROFILE" < "$P")" ]; then
	STEP="making the App Store profile"
	CERT=$("$RUBY" -rjson -e 'puts JSON.parse(File.read(ARGV[0]))["data"]["id"]' "$V/dist-cert.json") ||
		die "$V/dist-cert.json has no data.id (the distribution certificate's id)"
	asc POST /v1/profiles "{\"data\":{\"type\":\"profiles\",\"attributes\":{\"name\":\"$PROFILE\",\"profileType\":\"IOS_APP_STORE\"},\"relationships\":{\"bundleId\":{\"data\":{\"type\":\"bundleIds\",\"id\":\"$BREF\"}},\"certificates\":{\"data\":[{\"type\":\"certificates\",\"id\":\"$CERT\"}]}}}}" > "$P" ||
		die "App Store Connect refused the profile \"$PROFILE\" (the error above)"
	echo "ship: made the profile \"$PROFILE\""
fi
STEP="reading the profile"
UUID=$(prof write "$PROFILE" "$MP" < "$P")
# The entitlements the build is signed with: each one the profile grants, and no other (an
# entitlement the profile lacks fails the archive).
E=$B/ship.entitlements
lacks=$(prof lacks "$MP" "$MULTICAST" "group:$GROUP")
{
	printf '<?xml version="1.0" encoding="UTF-8"?>\n<plist version="1.0">\n<dict>\n'
	case "$lacks" in *"$MULTICAST"*) ;; *) printf '\t<key>%s</key>\n\t<true/>\n' "$MULTICAST" ;; esac
	case "$lacks" in *"group:$GROUP"*) ;; *) printf '\t<key>%s</key>\n\t<array>\n\t\t<string>%s</string>\n\t</array>\n' "$GROUPS_KEY" "$GROUP" ;; esac
	printf '</dict>\n</plist>\n'
} > "$E"
case "$lacks" in
*"$MULTICAST"*) mc="without multicast (Multicast Networking is not on the app ID $BID: developer.apple.com, Identifiers, $BID, Additional Capabilities)" ;;
*) mc="with multicast" ;;
esac
case "$lacks" in
*"group:$GROUP"*) mc="$mc, without the app group (App Groups with $GROUP is not on the app ID $BID: developer.apple.com, Identifiers, $BID, App Groups)" ;;
*) mc="$mc, with the app group $GROUP" ;;
esac
if grep -q '<key>' "$E"; then
	set -- CODE_SIGN_ENTITLEMENTS="$E"
else
	set --
fi

STEP="the app lookup"
R=$(asc GET "/v1/apps?filter%5BbundleId%5D=$BID") || die "App Store Connect refused the app lookup for $BID (the error above)"
APP=$(printf '%s' "$R" | prof id "bundleId=$BID")
[ -n "$APP" ] || die "App Store Connect has no app for $BID"

if [ "$mode" = check ]; then
	echo "ship: ready: app $APP ($BID), profile \"$PROFILE\" ($UUID), $mc"
	exit 0
fi

uploaded() {
	R=$(asc GET "/v1/builds?filter%5Bapp%5D=$APP&filter%5Bversion%5D=$N&limit=1" 2> /dev/null) || return 1
	[ -n "$(printf '%s' "$R" | prof id)" ]
}
if [ "$mode" = upload ]; then
	STEP="the build lookup"
	if uploaded; then
		echo "ship: build $N ($SHA) is already on TestFlight (app $APP)"
		exit 0
	fi
fi

STEP="the keys"
. "$V/build-keychain.env"
[ -n "${HIVE_KEYCHAIN_PASSWORD:-}" ] || die "$V/build-keychain.env sets no HIVE_KEYCHAIN_PASSWORD"
if ! security unlock-keychain -p "$HIVE_KEYCHAIN_PASSWORD" "$KC" 2>/dev/null; then
	STEP="making the build keychain"
	make_keychain "$KC"
fi
STEP="installing the profile"
for d in "$HOME/Library/MobileDevice/Provisioning Profiles" "$HOME/Library/Developer/Xcode/UserData/Provisioning Profiles"; do
	mkdir -p "$d"
	cp "$MP" "$d/$UUID.mobileprovision" || die "could not write the profile into $d"
done

STEP="the archive"
A=$B/V1Z.xcarchive
APPDIR=$A/Products/Applications/V1Z.app
rm -rf "$A" "$B/export"
echo "ship: archive build $N ($SHA), $mc"
xcodebuild archive -project V1Z.xcodeproj -scheme V1Z -configuration Release \
	-destination 'generic/platform=iOS' -archivePath "$A" -derivedDataPath "$B/dd" \
	PRODUCT_BUNDLE_IDENTIFIER="$BID" DEVELOPMENT_TEAM="$TEAM" CURRENT_PROJECT_VERSION="$N" \
	TARGETED_DEVICE_FAMILY=1 CODE_SIGN_STYLE=Manual CODE_SIGN_IDENTITY="Apple Distribution" \
	PROVISIONING_PROFILE_SPECIFIER="$PROFILE" OTHER_CODE_SIGN_FLAGS="--keychain $KC" \
	${VKD3D_SRC:+VKD3D_SRC="$VKD3D_SRC"} ${SPIRV_INCLUDE:+SPIRV_INCLUDE="$SPIRV_INCLUDE"} \
	"$@" > "$B/ship-archive.log" 2>&1 || {
	tail -30 "$B/ship-archive.log" >&2
	die "xcodebuild archive failed: $(why "$B/ship-archive.log")"
}
STEP="reading the signed app"
VERSION=$(plutil -extract CFBundleShortVersionString raw "$APPDIR/Info.plist")
[ "$(plutil -extract CFBundleVersion raw "$APPDIR/Info.plist")" = "$N" ] || die "the archived app's CFBundleVersion is not $N"
[ "$(plutil -extract CFBundleIdentifier raw "$APPDIR/Info.plist")" = "$BID" ] || die "the archived app's bundle id is not $BID"
codesign -d --entitlements - --xml "$APPDIR" 2> /dev/null | plutil -convert json -r -o "$B/ship-entitlements.json" - ||
	die "the archived app's entitlements could not be read (codesign -d --entitlements - $APPDIR)"
echo "ship: signed $VERSION ($N) with:"
cat "$B/ship-entitlements.json"
echo
if [ "$mode" = archive ]; then
	echo "ship: build $N ($SHA) is signed $mc and ready to upload; not uploaded (--archive)"
	exit 0
fi

set -a
. "$V/asc.env"
set +a
[ -n "${ASC_KEY_PATH:-}" ] && [ -n "${ASC_KEY_ID:-}" ] && [ -n "${ASC_ISSUER_ID:-}" ] ||
	die "$V/asc.env lacks ASC_KEY_PATH, ASC_KEY_ID or ASC_ISSUER_ID"
sed -e "s/@TEAM@/$TEAM/" -e "s/@BID@/$BID/" -e "s/@PROFILE@/$PROFILE/" ExportOptions.plist > "$B/ship-export.plist"
STEP="the export and upload"
echo "ship: export + upload"
PATH=/usr/bin:/bin:/usr/sbin:/sbin xcodebuild -exportArchive -archivePath "$A" -exportPath "$B/export" \
	-exportOptionsPlist "$B/ship-export.plist" \
	-authenticationKeyPath "$ASC_KEY_PATH" -authenticationKeyID "$ASC_KEY_ID" -authenticationKeyIssuerID "$ASC_ISSUER_ID" \
	> "$B/ship-export.log" 2>&1 || {
	tail -30 "$B/ship-export.log" >&2
	# Another run sent this build first (the build box follows main while mq deploys it): the
	# build is there, whether App Store Connect lists it yet (uploaded) or has only just taken
	# it and says so in its refusal, which names the version it already holds.
	taken() { grep -Eq "previously uploaded version: [^0-9]{0,4}$N([^0-9]|\$)" "$B/ship-export.log"; }
	uploaded || taken || die "xcodebuild export/upload of build $N failed: $(why "$B/ship-export.log")"
	echo "ship: the export reported a failure, but build $N is on App Store Connect" >&2
}

STEP="the TestFlight group"
group="the internal group csquared gets it"
testflight_group() {
	G=$(asc GET "/v1/betaGroups?filter%5Bapp%5D=$APP&filter%5BisInternalGroup%5D=true&limit=1" 2> /dev/null | prof id) || return 1
	if [ -z "$G" ]; then
		G=$(asc POST /v1/betaGroups "{\"data\":{\"type\":\"betaGroups\",\"attributes\":{\"name\":\"csquared\",\"isInternalGroup\":true,\"hasAccessToAllBuilds\":true},\"relationships\":{\"app\":{\"data\":{\"type\":\"apps\",\"id\":\"$APP\"}}}}}" 2> /dev/null | prof id) || return 1
	fi
	[ "$(asc GET "/v1/betaGroups/$G/betaTesters?limit=1" 2> /dev/null | prof count)" = 0 ] || return 0
	T=$(asc GET "/v1/users?limit=200" 2> /dev/null | prof tester "$G") || return 1
	[ -n "$T" ] || return 1
	asc POST /v1/betaTesters "$T" > /dev/null
}
testflight_group || {
	group="its internal group has no tester: add one in App Store Connect's TestFlight tab"
	echo "ship: $group" >&2
}
echo "ship: uploaded $VERSION ($N) ($SHA) to TestFlight (app $APP), $mc; $group. Apple processes a build for 5 to 15 minutes"
