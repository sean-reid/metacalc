#!/bin/sh
# Usage: test-release-config.sh [config]
# Checks that release-please-config.json rewrites the workspace version in Cargo.toml and the
# version of every crate under crates/ in Cargo.lock, so a new crate cannot keep an old version.
# Also checks that the release workflow builds what install.sh downloads: the same platforms, the
# same package and app names, SHA256SUMS, and every action pinned by commit. The release is made as a
# draft with its tag, and the publish job goes through publish-release.sh.
# shellcheck disable=SC2016
set -eu

root=$(cd "$(dirname "$0")/.." && pwd)
config=${1:-$root/release-please-config.json}
status=0

grep -qF '"path": "Cargo.toml", "jsonpath": "$.workspace.package.version"' "$config" || {
	echo "test-release-config: $config does not update the workspace version in Cargo.toml" >&2
	status=1
}
for manifest in "$root"/crates/*/Cargo.toml; do
	name=$(sed -n 's/^name = "\(.*\)"$/\1/p' "$manifest" | head -n 1)
	[ -n "$name" ] || { echo "test-release-config: no package name in $manifest" >&2; status=1; continue; }
	grep -qF "\"path\": \"Cargo.lock\", \"jsonpath\": \"\$.package[?(@.name.value=='$name')].version\"" "$config" || {
		echo "test-release-config: $config does not update the version of $name in Cargo.lock" >&2
		status=1
	}
done
for key in draft force-tag-creation; do
	grep -qF "\"$key\": true" "$config" || {
		echo "test-release-config: $config does not set $key, so a release would be public before its files are" >&2
		status=1
	}
done
[ $status -ne 0 ] || echo "ok release-config"

workflow=$root/.github/workflows/release-please.yml
install=$root/scripts/install.sh
package=$root/scripts/package-mcsend.sh
export_package=$root/scripts/package-mcexport.sh
failed=0
bad() { echo "test-release-config: $*" >&2; failed=1; }

built=$(sed -n 's/^ *- { runner: [^,]*, os: \([a-z]*\), arch: \([a-z0-9_]*\) }$/\1-\2/p' "$workflow" | sort -u | tr '\n' ' ')
asked=$(sed -n 's/^builds="\(.*\)"$/\1/p' "$install" | tr ' ' '\n' | sort | tr '\n' ' ')
[ -n "$built" ] && [ "$built" = "$asked" ] || bad "the workflow builds '$built' but install.sh asks for '$asked'"
grep -qF "mcsend-\$tag-\$os-\$arch" "$install" || bad "install.sh does not name the package mcsend-\$tag-\$os-\$arch"
grep -qF "name=mcsend-\$tag-\$os-\$arch" "$package" || bad "package-mcsend.sh does not name the package mcsend-\$tag-\$os-\$arch"
grep -qF "name=mcexport-\$tag-\$os-\$arch" "$export_package" || bad "package-mcexport.sh does not name the package mcexport-\$tag-\$os-\$arch"
for file in "$install" "$workflow"; do
	grep -qF metacalc.8xk "$file" || bad "metacalc.8xk is not named in $file"
done
for file in "$install" "$root/scripts/publish-release.sh"; do
	grep -qF SHA256SUMS "$file" || bad "SHA256SUMS is not named in $file"
done
grep -qF 'cargo build --release --locked -p mcsend' "$workflow" || bad "the release workflow does not build mcsend with --release --locked"
grep -qF 'scripts/package-mcsend.sh' "$workflow" || bad "the release workflow does not call package-mcsend.sh"
grep -qF 'cargo build --release --locked -p mcexport -p mcpack' "$workflow" || bad "the release workflow does not build mcexport and mcpack with --release --locked"
grep -qF 'scripts/package-mcexport.sh "$TAG" "$MATRIX_OS" "$MATRIX_ARCH" "$RUNNER_TEMP/dist" "$RUNNER_TEMP/library/ring.mclib"' "$workflow" || bad "the release workflow does not pack mcexport around the library the app was built with"
grep -qF 'LIBRARY="$RUNNER_TEMP/libraries/ring.mclib"' "$workflow" || bad "the app is not built from \$RUNNER_TEMP/libraries/ring.mclib"
grep -qF 'path: ${{ runner.temp }}/libraries/ring.mclib' "$workflow" || bad "the release workflow does not hand that same ring.mclib to the mcexport job"
for prefix in dist-mcsend- dist-mcexport- dist-metacalc-app; do
	grep -qE "^ +name: $prefix" "$workflow" || bad "no upload is named $prefix"
done
grep -E '^ +name: ' "$workflow" | grep -F 'ring-library' | grep -q 'dist-' && bad "the ring-library artifact name must not start with dist-"
grep -qE '^ +name: ring-library$' "$workflow" || bad "the library artifact is not named ring-library"
mcexport_job=$(sed -n '/^  mcexport:$/,/^  app:$/p' "$workflow")
printf '%s\n' "$mcexport_job" | grep -qF "scripts/package-mcexport.sh ] || echo \"present=true\"" || bad "the mcexport job does not check that the tag has scripts/package-mcexport.sh"
steps=$(printf '%s\n' "$mcexport_job" | sed -n '/^    steps:$/,$p' | grep -cE '^      - ')
guarded=$(printf '%s\n' "$mcexport_job" | grep -cF "if: steps.packable.outputs.present == 'true'")
[ "$guarded" -eq $((steps - 2)) ] || bad "every mcexport step after the checkout and the check must run only when the tag has the packaging script ($guarded of $((steps - 2)))"
grep -qF 'pattern: dist-*' "$workflow" || bad "the publish job must download only the dist-* artifacts, so ring.mclib is not published bare"
grep -E 'uses: [^.]' "$workflow" | grep -qvE 'uses: [^@ ]+@[0-9a-f]{40} # [^ ]+$' && bad "an action in the release workflow is not pinned by commit with a version comment"
jobs=$(sed -n '/^jobs:/,$s/^  \([a-z-]*\):$/\1/p' "$workflow" | grep -vx release-please | tr '\n' ' ')
count() { grep -cF -e "$1" "$workflow" || true; }
njobs=$(echo "$jobs" | wc -w)
[ "$(count "needs.release-please.outputs.release_created == 'true'")" -eq "$njobs" ] || bad "every job after release-please must run when a release was created"
[ "$(count "github.event_name == 'workflow_dispatch'")" -eq "$njobs" ] || bad "every job after release-please must also run when the workflow is dispatched"
grep -qF "if: github.event_name == 'push'" "$workflow" || bad "the release-please job must run only on push"
grep -qF 'workflow_dispatch:' "$workflow" || bad "the release workflow has no workflow_dispatch trigger"
grep -qF 'required: true' "$workflow" || bad "the dispatch tag input is not required"
[ "$(count 'TAG: ${{ inputs.tag || needs.release-please.outputs.tag_name }}')" -eq "$njobs" ] || bad "every job after release-please must take its tag from the same expression"
[ "$(grep -cE 'needs\.release-please\.outputs\.tag_name|inputs\.tag' "$workflow")" -eq "$njobs" ] || bad "a tag is read somewhere other than the shared TAG expression"
grep -qF 'sh scripts/publish-release.sh "$TAG"' "$workflow" || bad "the publish job does not call publish-release.sh with the shared tag"
grep -qF 'gh release upload "$tag" --clobber' "$root/scripts/publish-release.sh" || bad "the upload does not use --clobber"
grep -qF 'scripts/make-notice.sh' "$workflow" || bad "the release workflow does not make the notice"
grep -qF 'metacalc-NOTICE.txt' "$workflow" || bad "the notice is not named metacalc-NOTICE.txt in the workflow"
awk '
	/^ *(- )?run:/ { match($0, /^ */); indent = RLENGTH; if ($0 ~ /\$\{\{/) bad = 1; inrun = ($0 ~ /\|$/); next }
	inrun { match($0, /^ */); if (RLENGTH <= indent) inrun = 0; else if ($0 ~ /\$\{\{/) bad = 1 }
	END { exit bad }
' "$workflow" || bad "a run step interpolates an expression; pass it through env"
[ $failed -ne 0 ] && status=1
[ $failed -ne 0 ] || echo "ok release-assets"
exit $status
