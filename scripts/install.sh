#!/bin/sh
# Usage: curl -fsSL https://raw.githubusercontent.com/sean-reid/metacalc/main/scripts/install.sh | sh
# Downloads mcsend and metacalc.8xk from the latest release, checks both against SHA256SUMS, and
# sends the app to a calculator on USB. METACALC_VERSION pins a tag and METACALC_BASE_URL replaces
# the releases download URL; with a base URL the version is required. Writes only to a temporary
# directory, which it removes on exit, unless METACALC_TOOLS=DIR is set. Then it also downloads
# mcexport, and once the send succeeds copies mcsend, mcexport, the ring library and database, and
# the licence files into DIR, replacing files of those names and touching nothing else there.
set -eu

repo=sean-reid/metacalc
builds="macos-arm64 macos-x86_64 linux-x86_64"
tmp=
part=

say() { printf '%s\n' "$*"; }
die() { printf 'metacalc install: %s\n' "$*" >&2; exit 1; }

cleanup() {
	[ -z "$part" ] || rm -f "$part"
	[ -z "$tmp" ] || rm -rf "$tmp"
}

platform() {
	case $(uname -s) in
	Darwin) os=macos ;;
	Linux) os=linux ;;
	*) os= ;;
	esac
	case $(uname -m) in
	arm64 | aarch64) arch=arm64 ;;
	x86_64 | amd64) arch=x86_64 ;;
	*) arch= ;;
	esac
	case " $builds " in
	*" $os-$arch "*) ;;
	*) die "there is no mcsend build for $(uname -s) on $(uname -m); it exists for macOS (arm64, x86_64) and Linux (x86_64)" ;;
	esac
}

curl_safe() {
	if [ -n "${METACALC_BASE_URL:-}" ]; then
		curl "$@"
	else
		curl --proto =https --tlsv1.2 "$@"
	fi
}

latest_tag() {
	url=$(curl_safe -fsSIL -o /dev/null -w '%{url_effective}' --url "https://github.com/$repo/releases/latest") ||
		die "could not reach github.com to find the latest release"
	case $url in
	*/releases/tag/*) say "${url##*/}" ;;
	*) die "no release has been published yet" ;;
	esac
}

fetch() {
	say "downloading $1"
	rc=0
	curl_safe -fsSL --retry 2 -o "$tmp/$1" --url "$base/$tag/$1" || rc=$?
	[ "$rc" -eq 0 ] && return 0
	if [ "$rc" -eq 22 ] && [ "$1" = SHA256SUMS ] && [ "$pinned" = no ]; then
		die "release $tag has no files attached yet; try again in a few minutes"
	fi
	die "could not download $base/$tag/$1; check that release $tag has it"
}

digest() {
	if command -v sha256sum >/dev/null 2>&1; then
		sha256sum "$1" | cut -d' ' -f1
	else
		shasum -a 256 "$1" | cut -d' ' -f1
	fi
}

verify() {
	want=$(awk -v f="$1" '$2 == f { print $1 }' "$tmp/SHA256SUMS")
	[ -n "$want" ] || die "SHA256SUMS has no entry for $1"
	got=$(digest "$tmp/$1")
	[ "$got" = "$want" ] || die "$1 does not match its checksum in SHA256SUMS; nothing was sent"
}

has_entry() {
	awk -v f="$1" '$2 == f { found = 1 } END { exit !found }' "$tmp/SHA256SUMS"
}

# put SOURCE DEST: copies to a temporary name beside DEST and renames it, so DEST is never half written.
put() {
	part=$(dirname "$2")/.$(basename "$2").$$
	if cp "$1" "$part" && mv -f "$part" "$2"; then
		part=
		return 0
	fi
	rm -f "$part"
	part=
	return 1
}

# on_path DIR: DIR is an entry of PATH, however the entry is spelled.
on_path() {
	oldifs=$IFS
	IFS=:
	for entry in $PATH; do
		[ -n "$entry" ] || continue
		if [ "$(cd "$entry" 2>/dev/null && pwd -P)" = "$1" ]; then
			IFS=$oldifs
			return 0
		fi
	done
	IFS=$oldifs
	return 1
}

# tools_complete: every file keep_tools copies is in the unpacked archives.
tools_complete() {
	for name in mcexport ring.mclib ring.mm LICENSE NOTICE THIRD-PARTY; do
		[ -f "$tmp/mcexport-$tag-$os-$arch/$name" ] || return 1
	done
	for name in mcsend LICENSE NOTICE THIRD-PARTY COPYING AUTHORS; do
		[ -f "$tmp/mcsend-$tag-$os-$arch/$name" ] || return 1
	done
}

keep_tools() {
	from_send=$tmp/mcsend-$tag-$os-$arch
	from_export=$tmp/mcexport-$tag-$os-$arch
	mkdir -p "$tools/mcsend-licence" || return 1
	tools=$(cd "$tools" && pwd -P) || return 1
	put "$from_send/mcsend" "$tools/mcsend" || return 1
	for name in mcexport ring.mclib ring.mm LICENSE NOTICE THIRD-PARTY; do
		put "$from_export/$name" "$tools/$name" || return 1
	done
	for name in LICENSE NOTICE THIRD-PARTY COPYING AUTHORS; do
		put "$from_send/$name" "$tools/mcsend-licence/$name" || return 1
	done
}

main() {
	command -v curl >/dev/null 2>&1 || die "curl is required and was not found"
	command -v sha256sum >/dev/null 2>&1 || command -v shasum >/dev/null 2>&1 ||
		die "sha256sum or shasum is required to check the download and neither was found"
	platform

	base=${METACALC_BASE_URL:-https://github.com/$repo/releases/download}
	base=${base%/}
	tag=${METACALC_VERSION:-}
	pinned=yes
	if [ -z "$tag" ]; then
		pinned=no
		[ -z "${METACALC_BASE_URL:-}" ] || die "set METACALC_VERSION along with METACALC_BASE_URL"
		tag=$(latest_tag)
	fi

	tools=${METACALC_TOOLS:-}
	case $tools in
	"" | /*) ;;
	*) tools=$PWD/$tools ;;
	esac
	[ "$tools" = / ] || tools=${tools%/}

	tmp=$(mktemp -d) || die "could not make a temporary directory"
	trap cleanup EXIT
	trap 'exit 130' INT
	trap 'exit 143' TERM HUP

	say "installing metacalc $tag for $os-$arch"
	package=mcsend-$tag-$os-$arch.tar.gz
	fetch SHA256SUMS
	fetch "$package"
	fetch metacalc.8xk
	verify "$package"
	verify metacalc.8xk
	if [ -n "$tools" ]; then
		kit=mcexport-$tag-$os-$arch.tar.gz
		has_entry "$kit" ||
			die "release $tag does not include mcexport; the tools are in later releases, or unset METACALC_TOOLS to install the app alone"
		fetch "$kit"
		verify "$kit"
		tar -xzf "$tmp/$kit" -C "$tmp" || die "could not unpack $kit"
	fi
	say "checksums match"
	tar -xzf "$tmp/$package" -C "$tmp" || die "could not unpack $package"
	[ -z "$tools" ] || tools_complete || die "$kit or $package is missing a file the tools need; nothing was sent"

	say "sending metacalc.8xk to the calculator"
	status=0
	"$tmp/mcsend-$tag-$os-$arch/mcsend" "$tmp/metacalc.8xk" </dev/null || status=$?
	[ "$status" -eq 0 ] || return "$status"
	[ -n "$tools" ] || return 0

	keep_tools || die "the app was sent, but the tools could not be written to $tools"
	say "mcsend and mcexport are in $tools"
	on_path "$tools" || say "to run them by name, add this to your shell profile: export PATH=\"$tools:\$PATH\""
}

main "$@"
