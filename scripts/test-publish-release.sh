#!/bin/sh
# Usage: test-publish-release.sh
# Checks make-notice.sh against the repo's real LICENSE and libraries/source.toml and against copies
# with either one broken, and publish-release.sh against a gh that keeps a list of releases and logs
# every call: a draft becomes public and latest, an older draft becomes public without latest, a
# public release only gets its files, and a failed upload leaves the draft untouched.
set -eu

root=$(cd "$(dirname "$0")/.." && pwd)
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
status=0
pass() { echo "ok $1"; }
fail() { echo "FAIL $1" >&2; status=1; }

out=$tmp/notice.txt
sh "$root/scripts/make-notice.sh" "$out"
commit=$(sed -n 's/^commit = "\(.*\)"$/\1/p' "$root/libraries/source.toml")
if grep -qF "$commit" "$out" && grep -qF 'CC0' "$out" && grep -qF 'not affiliated with or endorsed by Texas Instruments.' "$out" &&
	head -n "$(wc -l <"$root/LICENSE")" "$out" | cmp -s - "$root/LICENSE"; then
	pass notice-from-real-inputs
else
	fail notice-from-real-inputs
fi

copy=$tmp/repo
mkdir -p "$copy/scripts" "$copy/libraries"
cp "$root/scripts/make-notice.sh" "$copy/scripts/"
refuses() {
	name=$1
	want=$2
	rm -f "$tmp/refused.txt"
	if sh "$copy/scripts/make-notice.sh" "$tmp/refused.txt" 2>"$tmp/err"; then
		fail "$name: made a notice"
	elif [ -e "$tmp/refused.txt" ]; then
		fail "$name: left a file"
	elif ! grep -qF "make-notice: $want" "$tmp/err"; then
		fail "$name: said '$(cat "$tmp/err")'"
	else
		pass "$name"
	fi
}
cp "$root/LICENSE" "$copy/LICENSE"
refuses notice-without-pin "$copy/libraries/source.toml is missing"
cp "$root/libraries/source.toml" "$copy/libraries/"
sed '/^commit = /d' "$root/libraries/source.toml" >"$copy/libraries/source.toml"
refuses notice-without-commit "$copy/libraries/source.toml has no commit"
sed 's/^commit = "../commit = "zz/' "$root/libraries/source.toml" >"$copy/libraries/source.toml"
refuses notice-with-bad-commit "$copy/libraries/source.toml has no commit"
sed 's/^commit = "\(.*\).\{1\}"$/commit = "\1"/' "$root/libraries/source.toml" >"$copy/libraries/source.toml"
refuses notice-with-39-digits "the commit in $copy/libraries/source.toml is not 40 hex digits"
sed 's/^commit = "\(.*\)"$/commit = "\1a"/' "$root/libraries/source.toml" >"$copy/libraries/source.toml"
refuses notice-with-41-digits "the commit in $copy/libraries/source.toml is not 40 hex digits"
cp "$root/libraries/source.toml" "$copy/libraries/"
rm "$copy/LICENSE"
refuses notice-without-licence "$copy/LICENSE is missing or empty"
: >"$copy/LICENSE"
refuses notice-with-empty-licence "$copy/LICENSE is missing or empty"

stub=$tmp/stub
mkdir -p "$stub"
cat >"$stub/gh" <<'GH'
#!/bin/sh
echo "$*" >>"$GH_LOG"
case $1 in
api)
	filter=
	for arg in "$@"; do
		[ "${prev:-}" != --jq ] || filter=$arg
		prev=$arg
	done
	case $* in
	*'-X PATCH'*) ;;
	*) jq -r "$filter" "$GH_RELEASES" ;;
	esac
	;;
release)
	[ "$2" = upload ] || exit 2
	[ -z "${GH_UPLOAD_FAILS:-}" ] || { echo "upload failed" >&2; exit 1; }
	;;
*) exit 2 ;;
esac
GH
chmod +x "$stub/gh"

cat >"$tmp/releases.json" <<'JSON'
[
 {"tag_name": "v0.10.0", "id": 10, "draft": true},
 {"tag_name": "v0.9.0", "id": 9, "draft": false},
 {"tag_name": "v0.2.0", "id": 2, "draft": true},
 {"tag_name": "v0.1.0", "id": 1, "draft": false},
 {"tag_name": "v0.3.0", "id": 31, "draft": true},
 {"tag_name": "v0.3.0", "id": 32, "draft": true}
]
JSON

dist=$tmp/dist
case_run() {
	name=$1 tag=$2
	rm -rf "$dist"
	mkdir "$dist"
	echo app >"$dist/metacalc.8xk"
	echo notice >"$dist/metacalc-NOTICE.txt"
	echo "stale  gone.bin" >"$dist/SHA256SUMS"
	: >"$tmp/log"
	if PATH="$stub:$PATH" GH_LOG="$tmp/log" GH_RELEASES="$tmp/releases.json" GH_REPO=o/r GH_UPLOAD_FAILS=${3:-} \
		sh "$root/scripts/publish-release.sh" "$tag" "$dist" >"$tmp/stdout" 2>&1; then
		return 0
	fi
	return 1
}
patched() { grep -c 'api -X PATCH' "$tmp/log" || true; }

case_run draft-newest v0.10.0 || fail "draft-newest: the script failed"
if grep -qF 'api -X PATCH repos/o/r/releases/10 -F draft=false -f make_latest=true' "$tmp/log" && [ "$(patched)" = 1 ] &&
	grep -qF 'release upload v0.10.0 --clobber --' "$tmp/log" && grep -F 'release upload' "$tmp/log" | grep -qF ' SHA256SUMS' &&
	grep -F 'release upload' "$tmp/log" | grep -qF ' metacalc-NOTICE.txt' &&
	grep -qF ' metacalc-NOTICE.txt' "$dist/SHA256SUMS" && grep -qF ' metacalc.8xk' "$dist/SHA256SUMS" &&
	! grep -qF 'gone.bin' "$dist/SHA256SUMS" && ! grep -qF 'SHA256SUMS' "$dist/SHA256SUMS"; then
	pass draft-newest
else
	fail "draft-newest: $(cat "$tmp/log")"
fi

case_run draft-older v0.2.0 || fail "draft-older: the script failed"
if grep -qF 'releases/2 -F draft=false -f make_latest=false' "$tmp/log" && [ "$(patched)" = 1 ]; then
	pass draft-older
else
	fail "draft-older: $(cat "$tmp/log")"
fi

case_run public-older v0.1.0 || fail "public-older: the script failed"
if grep -qF 'release upload v0.1.0 --clobber' "$tmp/log" && [ "$(patched)" = 0 ]; then
	pass public-older
else
	fail "public-older: $(cat "$tmp/log")"
fi

case_run public-latest v0.9.0 || fail "public-latest: the script failed"
if grep -qF 'release upload v0.9.0 --clobber' "$tmp/log" && [ "$(patched)" = 0 ]; then
	pass public-latest
else
	fail "public-latest: $(cat "$tmp/log")"
fi

if case_run failed-upload v0.10.0 1; then
	fail "failed-upload: the script succeeded"
elif [ "$(patched)" = 0 ] && grep -qF 'release upload v0.10.0' "$tmp/log"; then
	pass failed-upload
else
	fail "failed-upload: $(cat "$tmp/log")"
fi

if case_run unknown-tag v9.9.9; then
	fail "unknown-tag: the script succeeded"
elif ! grep -qF 'release upload' "$tmp/log" && [ "$(patched)" = 0 ]; then
	pass unknown-tag
else
	fail "unknown-tag: $(cat "$tmp/log")"
fi

if case_run two-drafts v0.3.0; then
	fail "two-drafts: the script succeeded"
elif grep -qF 'ids 31 32' "$tmp/stdout" && ! grep -qF 'release upload' "$tmp/log" && [ "$(patched)" = 0 ]; then
	pass two-drafts
else
	fail "two-drafts: $(cat "$tmp/stdout" "$tmp/log")"
fi

exit $status
