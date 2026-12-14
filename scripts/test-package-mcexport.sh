#!/bin/sh
# Usage: test-package-mcexport.sh libdir
# Builds the real mcexport and mcpack, packs them with package-mcexport.sh for this machine around
# libdir/ring.mclib, and checks the archive's file list and the files in it. A proof of that library
# is saved as the .8xv file mcsend --fetch leaves, and the packed mcexport turns it into a $p line
# against the packed ring.mclib and ring.mm.
set -u

[ $# -eq 1 ] || { echo "usage: test-package-mcexport.sh libdir" >&2; exit 2; }
libdir=$1
root=$(cd "$(dirname "$0")/.." && pwd)
status=0

pass() { echo "ok $1"; }
fail() { echo "FAIL $1"; status=1; }

case $(uname -s) in Darwin) os=macos ;; Linux) os=linux ;; *) echo "test-package-mcexport: unsupported OS" >&2; exit 1 ;; esac
case $(uname -m) in arm64 | aarch64) arch=arm64 ;; x86_64 | amd64) arch=x86_64 ;; *) echo "test-package-mcexport: unsupported architecture" >&2; exit 1 ;; esac
[ -s "$libdir/ring.mclib" ] || { echo "test-package-mcexport: $libdir/ring.mclib is missing" >&2; exit 1; }

tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT

cargo build --release --locked --manifest-path "$root/Cargo.toml" -p mcexport -p mcpack >&2 || { echo "test-package-mcexport: cargo build failed" >&2; exit 1; }
sh "$root/scripts/package-mcexport.sh" v1.0.0 "$os" "$arch" "$tmp/dist" "$libdir/ring.mclib" >/dev/null || { echo "test-package-mcexport: packaging failed" >&2; exit 1; }

name=mcexport-v1.0.0-$os-$arch
archive=$tmp/dist/$name.tar.gz
want=$(printf '%s\n' "$name/" "$name/LICENSE" "$name/NOTICE" "$name/THIRD-PARTY" "$name/mcexport" "$name/ring.mclib" "$name/ring.mm" | sort)
got=$(tar -tzf "$archive" | sort)
if [ "$got" = "$want" ]; then pass "the archive holds exactly mcexport, ring.mclib, ring.mm, LICENSE, NOTICE and THIRD-PARTY"; else fail "the archive holds: $got"; fi
if [ "$(ls "$tmp/dist")" = "$name.tar.gz" ]; then pass "the archive is named $name.tar.gz"; else fail "dist holds $(ls "$tmp/dist")"; fi

tar -xzf "$archive" -C "$tmp" || { echo "test-package-mcexport: $archive does not unpack" >&2; exit 1; }
pkg=$tmp/$name
if cmp -s "$pkg/ring.mclib" "$libdir/ring.mclib"; then pass "ring.mclib is the library that was given"; else fail "ring.mclib differs from the library that was given"; fi
if [ -f "$libdir/ring.mm" ]; then
	if cmp -s "$pkg/ring.mm" "$libdir/ring.mm"; then pass "ring.mm is the export the library build wrote"; else fail "ring.mm differs from the library build's export"; fi
fi
if cmp -s "$pkg/LICENSE" "$root/LICENSE"; then pass "LICENSE is the repo's"; else fail "LICENSE differs from the repo's"; fi
if grep -q 'CC0' "$pkg/NOTICE" && grep -q 'set.mm' "$pkg/NOTICE" && grep -q 'v1.0.0' "$pkg/NOTICE"; then pass "NOTICE names set.mm, CC0 and the tag"; else fail "NOTICE is incomplete"; fi
section=$(awk '/^=+$/ { on = 0 } $1 == "clap" && /, licence: / { on = 1 } on' "$pkg/THIRD-PARTY" | wc -c | tr -d ' ')
if [ "$section" -gt 500 ]; then pass "THIRD-PARTY has licence text for clap"; else fail "THIRD-PARTY has $section bytes for clap"; fi
for manifest in "$root"/crates/*/Cargo.toml; do
	crate=$(sed -n 's/^name = "\(.*\)"$/\1/p' "$manifest" | head -n 1)
	if grep -q "^$crate .*, licence: " "$pkg/THIRD-PARTY"; then fail "THIRD-PARTY lists $crate, a crate of this repo"; fi
done

sample=$tmp/sample
mkdir "$sample"
MC_RING_LIBRARY=$pkg/ring.mclib MC_RING_PROOF=$sample/proof.8xv cargo test --release --locked --manifest-path "$root/Cargo.toml" -p mcexport --test package_sample -- --ignored --test-threads 2 >&2 || { echo "test-package-mcexport: no sample proof" >&2; exit 1; }
label=$(cat "$sample/proof.8xv.label")
"$pkg/mcexport" "$sample/proof.8xv" --library "$pkg/ring.mclib" --database "$pkg/ring.mm" >"$tmp/out" 2>"$tmp/err"
code=$?
if [ "$code" -eq 0 ] && [ ! -s "$tmp/err" ] && grep -q "^ *$label [\$]p " "$tmp/out" && grep -q '[\$][.]$' "$tmp/out"; then
	pass "the packed mcexport writes the \$p line of $label from the packed library and database"
else
	fail "the packed mcexport exited $code for $label: $(cat "$tmp/out" "$tmp/err")"
fi

exit $status
