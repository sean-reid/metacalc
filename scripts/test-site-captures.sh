#!/bin/sh
# Usage: MC_LIBRARIES=dir test-site-captures.sh
# Runs site-captures.sh with the real mcemu-shots on the app built from the libraries in
# MC_LIBRARIES. Checks that it fails, naming the page and the file, for a page link with no capture,
# a capture no page links, a script that fails, two scripts that make the same capture, a link form
# that is not read, a page name with a dot linking another directory, a script with no shot line, and
# an app that does not assemble. The tool refuses a script with no shot line, so a run that succeeds
# and writes no PNG is reached with a cargo on PATH that answers the mcemu-shots call with success
# and passes every other call on. The good build runs from another directory, which fails where
# TILEM_SRC comes from .cargo/config.toml alone unless the script moves to the repo. Checks that a good page gets 300 by 204 pixel PNGs, no *.shots files and the same bytes
# on a second run, and that a page with no script is left alone without the app being assembled.
# A guide of two pages, each with a script, gets both pages' PNGs, each page its own picture, no
# *.shots file in either directory and the same bytes on a second build, and a fault on the second page (a link with no capture, a capture with no link, a
# script that fails) is reported under the second page's name and none under the first.
set -eu

root=$(cd "$(dirname "$0")/.." && pwd)
libs=${MC_LIBRARIES:?MC_LIBRARIES must name the directory holding ring.mclib and stages.list}
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT

fail() {
	echo "FAIL $1" >&2
	exit 1
}

# page TEXT: starts a guide with the page p.md.
page() {
	rm -rf "$tmp/guide"
	mkdir -p "$tmp/guide/p"
	printf '%s\n' "$1" >"$tmp/guide/p.md"
}

# expect NAME MESSAGE: site-captures.sh must exit nonzero with MESSAGE on stderr.
expect() {
	if sh "$root/scripts/site-captures.sh" "$libs" "$tmp/guide" >/dev/null 2>"$tmp/err"; then
		fail "$1: succeeded"
	fi
	grep -q -e "$2" "$tmp/err" || fail "$1: stderr was: $(cat "$tmp/err")"
	echo "ok $1"
}

page '![a](p/a.png)
![b](p/b.png)'
printf 'shot a\n' >"$tmp/guide/p/one.shots"
expect link-without-capture "site-captures: p.md links p/b.png, which no script made"

page '![a](p/a.png)'
printf 'shot a\nf3\nshot b\n' >"$tmp/guide/p/one.shots"
expect capture-without-link "site-captures: p.md does not link p/b.png, which one.shots made"

page '![a](p/a.png)'
printf 'shot a\nf3\nshot b after 9999 idle\n' >"$tmp/guide/p/one.shots"
expect script-fails "site-captures: p: one.shots failed"
grep -q 'one.shots:[0-9]' "$tmp/err" || fail "script-fails: the tool's message does not name the script and line"

for form in '<img src="p/a.png">' '![a](p/a.png "title")' '![a](./p/a.png)'; do
	page "$form"
	printf 'shot a\n' >"$tmp/guide/p/one.shots"
	expect "unread-link-form" "site-captures: p.md does not link p/a.png, which one.shots made"
done

rm -rf "$tmp/guide"
mkdir -p "$tmp/guide/v1.2"
printf '![a](v1x2/a.png)\n' >"$tmp/guide/v1.2.md"
printf 'shot a\n' >"$tmp/guide/v1.2/one.shots"
expect dot-in-page-name "site-captures: v1.2.md does not link v1.2/a.png, which one.shots made"

page '![a](p/a.png)'
printf 'shot a\n' >"$tmp/guide/p/one.shots"
if SPASM=$tmp/no-such-assembler sh "$root/scripts/site-captures.sh" "$libs" "$tmp/guide" >/dev/null 2>"$tmp/err"; then
	fail "no-app: succeeded"
fi
grep -q "site-captures: the app did not assemble" "$tmp/err" || fail "no-app: stderr was: $(cat "$tmp/err")"
echo "ok no-app"

page '![a](p/a.png)'
printf 'f3\n' >"$tmp/guide/p/one.shots"
expect no-shot-line "site-captures: p: one.shots failed"
grep -q 'has no shot line' "$tmp/err" || fail "no-shot-line: the tool's refusal is not shown"

mkdir "$tmp/bin"
real=$(command -v cargo)
cat >"$tmp/bin/cargo" <<SILENT
#!/bin/sh
case " \$* " in *" mcemu-shots "*) exit 0 ;; esac
exec "$real" "\$@"
SILENT
chmod +x "$tmp/bin/cargo"
page '![a](p/a.png)'
printf 'shot a\n' >"$tmp/guide/p/one.shots"
if PATH=$tmp/bin:$PATH sh "$root/scripts/site-captures.sh" "$libs" "$tmp/guide" >/dev/null 2>"$tmp/err"; then
	fail "no-capture: succeeded"
fi
grep -q "site-captures: p: one.shots made no capture" "$tmp/err" || fail "no-capture: stderr was: $(cat "$tmp/err")"
grep -q "p.md links p/a.png, which no script made" "$tmp/err" || fail "no-capture: the run did not go on to the other faults"
echo "ok no-capture"

page '![a](p/a.png)'
printf 'shot a\nnokey\nshot b\n' >"$tmp/guide/p/one.shots"
expect unknown-key "unknown key or step nokey"

page '![a](p/a.png)'
printf 'shot a\n' >"$tmp/guide/p/one.shots"
printf 'f3\nshot a\n' >"$tmp/guide/p/two.shots"
expect duplicate-capture "site-captures: p: two.shots makes a.png, which one.shots already made"

page '![a](p/a.png)
![b](p/b.png)'
printf 'shot a\nf3\nshot c\n' >"$tmp/guide/p/one.shots"
printf 'shot a\n' >"$tmp/guide/p/two.shots"
expect all-faults "p.md does not link p/c.png"
grep -q "p.md links p/b.png, which no script made" "$tmp/err" || fail "all-faults: the missing capture was not reported with the rest"
grep -q "two.shots makes a.png, which one.shots already made" "$tmp/err" || fail "all-faults: the duplicate was not reported with the rest"

page '![a](p/a.png)
![b](p/b.png)'
printf 'shot a\n' >"$tmp/guide/p/one.shots"
printf 'f3\nshot b\n' >"$tmp/guide/p/two.shots"
(cd "$tmp" && sh "$root/scripts/site-captures.sh" "$libs" "$tmp/guide" >/dev/null 2>"$tmp/err") || { cat "$tmp/err" >&2; fail "build: exited nonzero"; }
for png in a b; do
	[ "$(od -An -tx1 -j16 -N8 "$tmp/guide/p/$png.png" | tr -d ' \n')" = 0000012c000000cc ] ||
		fail "build: $png.png is not 300 by 204"
done
[ -z "$(find "$tmp/guide/p" -name '*.shots')" ] || fail "build: a script is left in the page directory"
[ "$(find "$tmp/guide/p" -type f | wc -l)" -eq 2 ] || fail "build: the page directory holds other files than the two captures"
cmp -s "$tmp/guide/p/a.png" "$tmp/guide/p/b.png" && fail "build: the two captures are the same picture"
echo "ok build"

mkdir "$tmp/first"
cp "$tmp/guide/p/a.png" "$tmp/guide/p/b.png" "$tmp/first/"
printf 'shot a\n' >"$tmp/guide/p/one.shots"
printf 'f3\nshot b\n' >"$tmp/guide/p/two.shots"
sh "$root/scripts/site-captures.sh" "$libs" "$tmp/guide" >/dev/null 2>"$tmp/err" || { cat "$tmp/err" >&2; fail "repeat: exited nonzero"; }
for png in a b; do
	cmp "$tmp/first/$png.png" "$tmp/guide/p/$png.png" || fail "repeat: a second run changed $png.png"
done
echo "ok identical-runs"

# pair FIRST SECOND: starts a guide with the pages p.md and p2.md, each with a script of its own.
pair() {
	page "$1"
	mkdir "$tmp/guide/p2"
	printf '%s\n' "$2" >"$tmp/guide/p2.md"
	printf 'shot a\n' >"$tmp/guide/p/one.shots"
}

# first_page_clean NAME: nothing in the faults names the page p.
first_page_clean() {
	grep -q -e 'site-captures: p[.]md' -e 'site-captures: p: ' "$tmp/err" && fail "$1: a fault names the first page: $(cat "$tmp/err")"
	return 0
}

pair '![a](p/a.png)' '![a](p2/a.png)
![b](p2/b.png)'
printf 'shot a\n' >"$tmp/guide/p2/one.shots"
expect second-page-link-without-capture "site-captures: p2.md links p2/b.png, which no script made"
first_page_clean second-page-link-without-capture

pair '![a](p/a.png)' '![a](p2/a.png)'
printf 'shot a\nf3\nshot b\n' >"$tmp/guide/p2/one.shots"
expect second-page-capture-without-link "site-captures: p2.md does not link p2/b.png, which one.shots made"
first_page_clean second-page-capture-without-link

pair '![a](p/a.png)' '![a](p2/a.png)'
printf 'shot a\nf3\nshot b after 9999 idle\n' >"$tmp/guide/p2/one.shots"
expect second-page-script-fails "site-captures: p2: one.shots failed"
first_page_clean second-page-script-fails
[ -s "$tmp/guide/p/a.png" ] || fail "second-page-script-fails: the first page's capture was not made"
[ -z "$(find "$tmp/guide/p" -name '*.shots')" ] || fail "second-page-script-fails: a script is left in the first page's directory"

# two_pages: a guide of two good pages whose a.png differ, the second page's taken on the Info screen.
two_pages() {
	pair '![a](p/a.png)' '![a](p2/a.png)
![b](p2/b.png)'
	printf 'f3\nshot a\nclear\nshot b\n' >"$tmp/guide/p2/one.shots"
	sh "$root/scripts/site-captures.sh" "$libs" "$tmp/guide" >/dev/null 2>"$tmp/err" || { cat "$tmp/err" >&2; fail "$1: exited nonzero"; }
}

two_pages two-pages
for png in p/a p2/a p2/b; do
	[ "$(od -An -tx1 -j16 -N8 "$tmp/guide/$png.png" | tr -d ' \n')" = 0000012c000000cc ] || fail "two-pages: $png.png is not 300 by 204"
done
[ -z "$(find "$tmp/guide" -name '*.shots')" ] || fail "two-pages: a script is left in a page directory"
[ "$(find "$tmp/guide" -type f -name '*.png' | wc -l)" -eq 3 ] || fail "two-pages: the pages do not hold exactly their three captures"
cmp -s "$tmp/guide/p/a.png" "$tmp/guide/p2/a.png" && fail "two-pages: the second page's a.png is the first page's picture"
echo "ok two-pages"

rm -rf "$tmp/pages1"
cp -R "$tmp/guide" "$tmp/pages1"
two_pages two-pages-repeat
for png in p/a p2/a p2/b; do
	cmp "$tmp/pages1/$png.png" "$tmp/guide/$png.png" || fail "two-pages-repeat: a second build changed $png.png"
done
echo "ok two-pages-identical-runs"

page 'no pictures here'
mkdir "$tmp/guide/other"
printf 'text\n' >"$tmp/guide/other/note.txt"
printf 'no scripts either\n' >"$tmp/guide/other.md"
cp -R "$tmp/guide" "$tmp/before"
SPASM=$tmp/no-such-assembler sh "$root/scripts/site-captures.sh" "$libs" "$tmp/guide" >/dev/null 2>"$tmp/err" || { cat "$tmp/err" >&2; fail "no-scripts: the app was assembled or the run failed"; }
diff -r "$tmp/before" "$tmp/guide" >/dev/null || fail "no-scripts: the guide changed"
echo "ok no-scripts"
