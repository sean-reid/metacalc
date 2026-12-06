#!/bin/sh
# Usage: site-captures.sh libdir guidedir
# Takes the screen captures of the guide pages. A page guidedir/NAME.md whose directory guidedir/NAME
# holds *.shots files gets its captures from them: the app is assembled once from libdir/ring.mclib
# and libdir/stages.list, as make -C app app builds it for a user (SPASM from the environment), and
# mcemu-shots runs each script of a page in name order at scale 3 and writes its PNGs into
# guidedir/NAME. The scripts are then deleted. Nothing is assembled when no page has a script.
# The link form read is ](NAME/x.png) in Markdown and nothing else: an HTML img tag, a link with a
# title and ./NAME/x.png are not read, so their capture is reported as not linked.
# Fails, after reporting every fault it found, when a script fails or makes no PNG, two scripts of a
# page make the same PNG, a page links NAME/x.png that no script made, or a script made a PNG the
# page does not link.
set -eu

root=$(cd "$(dirname "$0")/.." && pwd)
libdir=$(cd "${1:?usage: site-captures.sh libdir guidedir}" && pwd)
guidedir=$(cd "${2:?usage: site-captures.sh libdir guidedir}" && pwd)
# Cargo reads .cargo/config.toml, which names TilEm's source, from the working directory.
cd "$root"

mcemu_shots() { cargo run --locked -q --manifest-path "$root/Cargo.toml" -p mcemu --bin mcemu-shots -- "$@"; }

pages=
for page in "$guidedir"/*.md; do
	[ -e "$page" ] || continue
	name=$(basename "$page" .md)
	set -- "$guidedir/$name"/*.shots
	[ -e "$1" ] && pages="$pages $name"
done
[ -n "$pages" ] || exit 0

tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT

make -s -C "$root/app" app BUILD="$tmp/build" LIBRARY="$libdir/ring.mclib" STAGES="$libdir/stages.list" >"$tmp/make.log" 2>&1 ||
	{ cat "$tmp/make.log" >&2; echo "site-captures: the app did not assemble" >&2; exit 1; }

status=0
fault() {
	echo "site-captures: $*" >&2
	status=1
}

for name in $pages; do
	dir=$guidedir/$name
	made=$tmp/made-$name
	: >"$made"
	for script in "$dir"/*.shots; do
		shots=$(basename "$script")
		out=$tmp/out-$name-$shots
		if ! mcemu_shots --scale 3 "$tmp/build/metacalc.8xk" "$script" "$out" >/dev/null 2>"$tmp/err"; then
			cat "$tmp/err" >&2
			fault "$name: $shots failed"
			continue
		fi
		for png in "$out"/*.png; do
			[ -e "$png" ] || { fault "$name: $shots made no capture"; break; }
			png=$(basename "$png")
			first=$(awk -v png="$png" '$1 == png { print $2; exit }' "$made")
			if [ -n "$first" ]; then
				fault "$name: $shots makes $png, which $first already made"
				continue
			fi
			echo "$png $shots" >>"$made"
			mkdir -p "$dir"
			cp "$out/$png" "$dir/$png"
		done
	done
	rm -f "$dir"/*.shots
	grep -o '\][(][^)]*[.]png[)]' "$guidedir/$name.md" |
		PREFIX="]($name/" awk 'BEGIN { prefix = ENVIRON["PREFIX"] } index($0, prefix) == 1 { print substr($0, length(prefix) + 1, length($0) - length(prefix) - 1) }' |
		sort -u >"$tmp/linked" || true
	while read -r png shots; do
		grep -qxF -e "$png" "$tmp/linked" || fault "$name.md does not link $name/$png, which $shots made"
	done <"$made"
	while read -r png; do
		awk -v png="$png" '$1 == png { found = 1 } END { exit !found }' "$made" || fault "$name.md links $name/$png, which no script made"
	done <"$tmp/linked"
done
exit $status
