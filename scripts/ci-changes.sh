#!/bin/sh
# Usage: ci-changes.sh < changed-paths
# Reads one repo-relative path per line and prints "job=true" or "job=false" for each CI job, true
# when a changed path can affect what the job checks. A path no rule names runs every job. The
# libraries flag covers the jobs that use the built libraries, the site flag the site build alone, and
# the installer flag the install script, the release packages and the release workflow.
set -eu

rust=false emu=false audit=false docs=false app=false libraries=false site=false installer=false

all() { rust=true emu=true audit=true docs=true app=true libraries=true site=true installer=true; }

while IFS= read -r path; do
	case $path in
	'') ;;
	README.md | .gitignore) ;;
	LICENSE) installer=true site=true ;;
	docs/src/guide/*) docs=true libraries=true ;;
	docs/*) docs=true site=true ;;
	crates/mcsend/Cargo.toml | crates/mc8xv/Cargo.toml) rust=true emu=true audit=true app=true libraries=true installer=true ;;
	crates/*/Cargo.toml) rust=true emu=true audit=true app=true libraries=true ;;
	crates/mcglyph/*) rust=true emu=true app=true libraries=true ;;
	crates/mcpack/* | crates/mcedit/* | crates/mcexport/* | crates/mcui/* | crates/mcemu/*)
		rust=true emu=true libraries=true
		;;
	crates/mcsend/*) rust=true audit=true app=true installer=true ;;
	crates/mc8xv/*) rust=true emu=true audit=true app=true libraries=true installer=true ;;
	crates/*) rust=true audit=true ;;
	kernel/* | lib/* | pw/* | ui/* | fm/* | scr/* | app/* | probe/*) emu=true app=true libraries=true ;;
	libraries/*) rust=true libraries=true ;;
	release-please-config.json | .release-please-manifest.json) site=true ;;
	scripts/install.sh) installer=true site=true ;;
	scripts/package-mcsend.sh | scripts/package-mcexport.sh | scripts/package-common.sh | scripts/check-mcsend-links.sh | scripts/test-package-mcexport.sh | .github/workflows/release-please.yml) installer=true libraries=true ;;
	scripts/test-install.sh) installer=true ;;
	scripts/make-notice.sh | scripts/publish-release.sh | scripts/test-publish-release.sh) site=true ;;
	*) all ;;
	esac
done

[ $libraries = false ] || site=true
for job in rust emu audit docs app libraries site installer; do
	eval "echo $job=\$$job"
done
