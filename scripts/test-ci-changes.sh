#!/bin/sh
# Usage: test-ci-changes.sh
# Checks which CI jobs ci-changes.sh turns on for sets of changed paths.
set -eu

root=$(cd "$(dirname "$0")/.." && pwd)
status=0

# expect NAME JOBS PATH...: the jobs turned on for the paths are exactly JOBS, in the script's order.
expect() {
	name=$1
	want=$2
	shift 2
	out=$(printf '%s\n' "$@" | sh "$root/scripts/ci-changes.sh") || { echo "FAIL $name: the script failed"; status=1; return; }
	[ "$(echo "$out" | grep -cE '^[a-z]+=(true|false)$')" = 8 ] || { echo "FAIL $name: printed '$out'"; status=1; return; }
	got=$(echo "$out" | sed -n 's/=true$//p' | tr '\n' ' ' | sed 's/ $//')
	if [ "$got" = "$want" ]; then
		echo "ok $name"
	else
		echo "FAIL $name: ran '$got', want '$want'"
		status=1
	fi
}

every="rust emu audit docs app libraries site installer"
crate="rust emu libraries site"
z80="emu app libraries site"

expect nothing "" ""
expect readme "" README.md
expect gitignore "" .gitignore
expect licence "site installer" LICENSE
expect favicon "docs site" docs/theme/favicon.svg
expect book-config "docs site" docs/book.toml
expect library-page "docs site" docs/src/libraries/prop.md
expect guide-page "docs libraries site" docs/src/guide/examples.md
expect guide-script "docs libraries site" docs/src/guide/getting-started/walk.shots
expect guide-capture-page "docs libraries site" docs/src/guide/getting-started.md
expect captures-script "$every" scripts/site-captures.sh
expect capture-tool "$crate" crates/mcemu/src/bin/mcemu-shots.rs
expect app-makefile "$z80" app/Makefile
expect examples-source "$every" eg/eg.z80
expect spasm-action "$every" .github/actions/spasm/action.yml
expect screens "$crate" crates/mcui/src/data.rs
expect editor "$crate" crates/mcedit/src/ops.rs
expect exporter "$crate" crates/mcexport/src/lib.rs
expect exporter-test "$crate" crates/mcexport/tests/command.rs
expect exporter-manifest "rust emu audit app libraries site" crates/mcexport/Cargo.toml
expect packer "$crate" crates/mcpack/src/library/pack.rs
expect font "rust emu app libraries site" crates/mcglyph/src/z80.rs
expect font-manifest "rust emu audit app libraries site" crates/mcglyph/Cargo.toml
expect harness "$crate" crates/mcemu/src/lib.rs
expect crate-manifest "rust emu audit app libraries site" crates/mcui/Cargo.toml
expect sender-manifest "rust emu audit app libraries site installer" crates/mcsend/Cargo.toml
expect sender "rust audit app installer" crates/mcsend/src/tifile.rs
expect sender-test "rust audit app installer" crates/mcsend/tests/transfer.rs
expect file-format "rust emu audit app libraries site installer" crates/mc8xv/src/lib.rs
expect file-format-test "rust emu audit app libraries site installer" crates/mc8xv/tests/tifile.rs
expect file-format-manifest "rust emu audit app libraries site installer" crates/mc8xv/Cargo.toml
expect install-script "site installer" scripts/install.sh
expect package-script "libraries site installer" scripts/package-mcsend.sh
expect export-package-script "libraries site installer" scripts/package-mcexport.sh
expect package-common "libraries site installer" scripts/package-common.sh
expect export-package-test "libraries site installer" scripts/test-package-mcexport.sh
expect links-script "libraries site installer" scripts/check-mcsend-links.sh
expect install-test "installer" scripts/test-install.sh
expect notice-script "site" scripts/make-notice.sh
expect publish-script "site" scripts/publish-release.sh
expect publish-test "site" scripts/test-publish-release.sh
expect release-workflow "libraries site installer" .github/workflows/release-please.yml
expect new-crate "rust audit" crates/mcnew/src/main.rs
expect kernel "$z80" kernel/init.inc
expect reader "$z80" lib/lib.z80
expect proof-walk "$z80" pw/pw.z80
expect drawing "$z80" ui/blit.inc
expect formulas "$z80" fm/layout.inc
expect formula-header "$z80" fm/fm.z80
expect screen-framework "$z80" scr/scr.z80
expect formula-prefix-only "$every" fmx/file
expect shell "$z80" app/src/metacalc.z80
expect check-app "$z80" probe/kerndriver.inc
expect library-list "rust libraries site" libraries/ring.toml
expect library-source "rust libraries site" libraries/source.toml
expect release-config "site" release-please-config.json
expect release-manifest "site" .release-please-manifest.json
expect lockfile "$every" Cargo.lock
expect manifest "$every" Cargo.toml
expect deny "$every" deny.toml
expect script "$every" scripts/spasm.sh
expect workflow "$every" .github/workflows/ci.yml
expect unknown "$every" somewhere/new.txt
expect quoted-path "$every" '"docs/caf\303\251.md"'
expect path-with-space "docs site" 'docs/src/a page.md'
expect union "rust emu docs libraries site" docs/theme/favicon.svg crates/mcui/src/data.rs
expect one-unknown-among-known "$every" README.md tools/rebuild-rom.sh
expect docs-prefix-only "$every" docsx/file

exit $status
