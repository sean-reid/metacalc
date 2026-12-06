#!/bin/sh
# Usage: build-site.sh pagedir libdir sitedir [docsdir]
# Copies docs/ (or docsdir) into sitedir, which must not exist, fills in every library page and the
# index table that build-libraries.sh wrote into pagedir, draws the worked example images, takes the
# captures of the guide pages from the app built on libdir's ring library (site-captures.sh, run on
# the copy, so docs is never written), and builds the book into sitedir/book. Fails when the built
# worked examples page is missing, has no tree link to a library page as .html, or links a library
# page as .md, or when a built guide page has an img with a relative src whose file is not in the
# book. Refuses to run when the table, a marker line of the index or the generated page for a
# library page in docs is missing, and fails when a page repeats an id.
set -eu

root=$(cd "$(dirname "$0")/.." && pwd)
pagedir=${1:?usage: build-site.sh pagedir libdir sitedir [docsdir]}
libdir=${2:?usage: build-site.sh pagedir libdir sitedir [docsdir]}
sitedir=${3:?usage: build-site.sh pagedir libdir sitedir [docsdir]}
docs=${4:-$root/docs}
table=$pagedir/libraries-table.md
index=$sitedir/src/libraries/index.md

die() {
	echo "build-site: $*" >&2
	exit 1
}

[ ! -e "$sitedir" ] || die "$sitedir already exists"
[ -s "$table" ] || die "$table is missing or empty"
for marker in '<!-- libraries-table -->' '<!-- /libraries-table -->'; do
	[ "$(grep -cx -e "$marker" "$docs/src/libraries/index.md")" = 1 ] ||
		die "the index must have exactly one line $marker"
done

for tracked in "$docs"/src/libraries/*.md; do
	name=$(basename "$tracked")
	[ "$name" = index.md ] || [ -s "$pagedir/$name" ] || die "no generated page $name in $pagedir for docs/src/libraries/$name"
done

cp -r "$docs" "$sitedir"
for page in "$pagedir"/*.md; do
	[ "$page" = "$table" ] || cp "$page" "$sitedir/src/libraries/"
done
awk -v table="$table" '
	$0 == "<!-- libraries-table -->" { print; while ((getline line < table) > 0) print line; skip = 1; next }
	$0 == "<!-- /libraries-table -->" { skip = 0 }
	!skip { print }
' "$index" >"$index.new"
mv "$index.new" "$index"
sh "$root/scripts/worked-examples.sh" images "$sitedir/src/guide/examples"
sh "$root/scripts/site-captures.sh" "$libdir" "$sitedir/src/guide"
mdbook build "$sitedir"

status=0
guide=$sitedir/book/guide/examples.html
if [ ! -f "$guide" ]; then
	echo "build-site: $guide was not built" >&2
	status=1
else
	grep -q '<a class="lb" href="\.\./libraries/[a-z0-9_-]*\.html#' "$guide" ||
		{ echo "build-site: $guide has no tree link to a library page as .html" >&2; status=1; }
	if grep -q 'href="[^"]*libraries/[a-z0-9_-]*\.md#' "$guide"; then
		echo "build-site: $guide links to a library .md file, which mdBook did not rewrite" >&2
		status=1
	fi
fi
for html in "$sitedir"/book/libraries/*.html; do
	repeated=$(grep -o ' id="[^"]*"' "$html" | sort | uniq -d)
	[ -z "$repeated" ] || { echo "build-site: $html repeats$repeated" >&2; status=1; }
done
srcs=$(mktemp)
trap 'rm -f "$srcs"' EXIT
for html in "$sitedir"/book/guide/*.html; do
	grep -o '<img src="[^"]*"' "$html" | sed 's/^<img src="//; s/"$//' | sort -u >"$srcs"
	while read -r src; do
		case $src in
		*:* | /* | '#'*) continue ;;
		esac
		[ -f "$(dirname "$html")/${src%%[?#]*}" ] || { echo "build-site: $html shows $src, which is not in the book" >&2; status=1; }
	done <"$srcs"
done
exit $status
