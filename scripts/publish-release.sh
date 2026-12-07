#!/bin/sh
# Usage: publish-release.sh tag dir
# Uploads the files in dir and a SHA256SUMS covering them to the release for tag, with gh reading
# GH_REPO and GH_TOKEN. A draft release is then published, and made the latest only when no published
# release has a higher tag. A release that is already public gets its files replaced and nothing else.
# Any failure before the last step leaves a draft a draft.
set -eu

[ $# -eq 2 ] || { echo "usage: publish-release.sh tag dir" >&2; exit 2; }
tag=$1 dir=$2
: "${GH_REPO:?publish-release: GH_REPO is not set}"

releases=$(gh api --paginate "repos/$GH_REPO/releases" --jq '.[] | "\(.tag_name) \(.id) \(.draft)"')
matches=$(printf '%s\n' "$releases" | awk -v t="$tag" '$1 == t { print $2, $3 }')
[ -n "$matches" ] || { echo "publish-release: no release for $tag" >&2; exit 1; }
if [ "$(printf '%s\n' "$matches" | wc -l)" -gt 1 ]; then
	echo "publish-release: more than one release for $tag, ids $(printf '%s\n' "$matches" | cut -d' ' -f1 | tr '\n' ' ')" >&2
	exit 1
fi
found=$matches
id=${found% *}
draft=${found#* }

cd "$dir"
rm -f SHA256SUMS
if command -v sha256sum >/dev/null 2>&1; then
	sha256sum -- * >SHA256SUMS
else
	shasum -a 256 -- * >SHA256SUMS
fi
cat SHA256SUMS
gh release upload "$tag" --clobber -- *

if [ "$draft" != true ]; then
	echo "$tag is already public; its files are replaced and it is otherwise unchanged"
	exit 0
fi
newest=$({ printf '%s\n' "$releases" | awk '$3 == "false" { print $1 }'; echo "$tag"; } | sort -V | tail -n 1)
latest=false
[ "$newest" != "$tag" ] || latest=true
gh api -X PATCH "repos/$GH_REPO/releases/$id" -F draft=false -f make_latest="$latest" >/dev/null
echo "$tag is public, latest=$latest"
