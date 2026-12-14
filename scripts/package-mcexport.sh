#!/bin/sh
# Usage: package-mcexport.sh tag os arch outdir library
# Packs the release build of mcexport (target/release/mcexport, or $MCEXPORT_BIN) as
# outdir/mcexport-tag-os-arch.tar.gz with library as ring.mclib, ring.mm, the database mcpack export
# (target/release/mcpack, or $MCPACK_BIN) writes from it, the repo's LICENSE, a NOTICE, and THIRD-PARTY,
# the licence expression and licence files of every crate the binary is built from, except this repo's
# own crates, which the LICENSE covers. os is macos or linux, arch is arm64 or x86_64.
set -eu

[ $# -eq 5 ] || { echo "usage: package-mcexport.sh tag os arch outdir library" >&2; exit 2; }
tag=$1 os=$2 arch=$3 outdir=$4 library=$5

root=$(cd "$(dirname "$0")/.." && pwd)
# shellcheck source=/dev/null
. "$root/scripts/package-common.sh"
package_check package-mcexport "$tag" "$os" "$arch"

target=$(cargo metadata --format-version 1 --locked --no-deps --manifest-path "$root/Cargo.toml" | tr ',' '\n' | sed -n 's/^"target_directory":"\(.*\)"$/\1/p' | head -n 1)
bin=${MCEXPORT_BIN:-$target/release/mcexport}
mcpack=${MCPACK_BIN:-$target/release/mcpack}
[ -x "$bin" ] || { echo "package-mcexport: $bin is not built; run cargo build --release --locked -p mcexport" >&2; exit 1; }
[ -x "$mcpack" ] || { echo "package-mcexport: $mcpack is not built; run cargo build --release --locked -p mcpack" >&2; exit 1; }
[ -s "$library" ] || { echo "package-mcexport: $library is missing or empty" >&2; exit 1; }

name=mcexport-$tag-$os-$arch
stage=$(mktemp -d)
trap 'rm -rf "$stage"' EXIT
sh "$root/scripts/check-mcsend-links.sh" "$bin" >&2 || exit 1
mkdir "$stage/$name"
package_third_party package-mcexport mcexport "$stage/$name/THIRD-PARTY" "$stage"
cp "$bin" "$stage/$name/mcexport"
cp "$library" "$stage/$name/ring.mclib"
"$mcpack" export "$stage/$name/ring.mclib" -o "$stage/$name/ring.mm"
cp "$root/LICENSE" "$stage/$name/"
cat >"$stage/$name/NOTICE" <<NOTICE
mcexport is MIT licensed; see LICENSE.

ring.mclib and ring.mm are the library the metacalc.8xk of release $tag carries and its Metamath
database. Both are extracted from set.mm, which its authors dedicate to the public domain under the
CC0 1.0 Universal Public Domain Dedication, https://creativecommons.org/publicdomain/zero/1.0/

THIRD-PARTY holds the licence expression and licence files of every other crate in the binary.
NOTICE
chmod 755 "$stage/$name/mcexport"
chmod 644 "$stage/$name/THIRD-PARTY" "$stage/$name/LICENSE" "$stage/$name/NOTICE" "$stage/$name/ring.mclib" "$stage/$name/ring.mm"

mkdir -p "$outdir"
tar -czf "$outdir/$name.tar.gz" -C "$stage" "$name"
echo "$outdir/$name.tar.gz"
