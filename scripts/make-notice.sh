#!/bin/sh
# Usage: make-notice.sh outfile
# Writes the notice that goes with metacalc.8xk: the LICENSE text, the set.mm commit the libraries are
# extracted from (libraries/source.toml) and its CC0 dedication, and the non-affiliation line.
# Fails without writing when the licence or the pinned commit is missing.
set -eu

[ $# -eq 1 ] || { echo "usage: make-notice.sh outfile" >&2; exit 2; }
out=$1
root=$(cd "$(dirname "$0")/.." && pwd)
licence=$root/LICENSE
pin=$root/libraries/source.toml

[ -s "$licence" ] || { echo "make-notice: $licence is missing or empty" >&2; exit 1; }
[ -f "$pin" ] || { echo "make-notice: $pin is missing" >&2; exit 1; }
field() { sed -n "s/^$1 = \"\(.*\)\"\$/\1/p" "$pin"; }
repository=$(field repository)
commit=$(field commit)
case $commit in
*[!0-9a-f]* | '') echo "make-notice: $pin has no commit" >&2; exit 1 ;;
esac
[ ${#commit} -eq 40 ] || { echo "make-notice: the commit in $pin is not 40 hex digits" >&2; exit 1; }
[ -n "$repository" ] || { echo "make-notice: $pin has no repository" >&2; exit 1; }

tmp=$out.part
{
	cat "$licence"
	cat <<TEXT

The libraries in metacalc.8xk are extracted from set.mm, commit $commit
of $repository. The authors of set.mm dedicate it to the public domain under the
CC0 1.0 Universal Public Domain Dedication, https://creativecommons.org/publicdomain/zero/1.0/

metacalc is not affiliated with or endorsed by Texas Instruments.
TEXT
} >"$tmp"
mv "$tmp" "$out"
