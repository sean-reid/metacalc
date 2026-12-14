# shellcheck shell=sh
# Sourced by package-mcsend.sh and package-mcexport.sh, which set $root.
# package_check tool tag os arch: exits 2 unless os is macos or linux, arch is arm64 or x86_64 and tag
# can name a file.
# package_third_party tool crate outfile: writes the licence expression and licence files of every
# crate the release build of crate depends on, except this repo's own crates, which the LICENSE covers.

package_check() {
	case $3 in macos | linux) ;; *) echo "$1: os must be macos or linux, not $3" >&2; exit 2 ;; esac
	case $4 in arm64 | x86_64) ;; *) echo "$1: arch must be arm64 or x86_64, not $4" >&2; exit 2 ;; esac
	case $2 in '' | */* | .*) echo "$1: bad tag '$2'" >&2; exit 2 ;; esac
}

package_third_party() {
	: "${root:?}"
	host=$(rustc -vV | sed -n 's/^host: //p')
	meta=$(mktemp)
	cargo metadata --format-version 1 --locked --manifest-path "$root/Cargo.toml" --filter-platform "$host" >"$meta"
	status=0
	python3 -I - "$meta" "$root" "$2" >"$3" <<'PY' || status=$?
import json, os, sys

meta = json.load(open(sys.argv[1]))
crate = sys.argv[3]
packages = {p["id"]: p for p in meta["packages"]}
nodes = {n["id"]: n for n in meta["resolve"]["nodes"]}
start = next(p["id"] for p in meta["packages"] if p["name"] == crate)
own = os.path.realpath(sys.argv[2]) + os.sep
seen, todo = set(), [start]
while todo:
    for dep in nodes[todo.pop()]["deps"]:
        if any(k["kind"] is None for k in dep["dep_kinds"]) and dep["pkg"] not in seen:
            seen.add(dep["pkg"])
            todo.append(dep["pkg"])

out = ["Licences of the crates %s is built from.\n" % crate]
for pkg in sorted((packages[i] for i in seen), key=lambda p: (p["name"], p["version"])):
    if pkg["source"] is None and os.path.realpath(pkg["manifest_path"]).startswith(own):
        continue
    directory = os.path.dirname(pkg["manifest_path"])
    files = sorted(
        f for f in os.listdir(directory)
        if f.upper().startswith(("LICENSE", "LICENCE", "COPYING", "NOTICE"))
        and os.path.isfile(os.path.join(directory, f))
    )
    if not files:
        sys.exit("THIRD-PARTY: %s %s has no licence file" % (pkg["name"], pkg["version"]))
    out.append("=" * 72)
    out.append("%s %s, licence: %s" % (pkg["name"], pkg["version"], pkg["license"] or "see the files below"))
    for f in files:
        text = open(os.path.join(directory, f), encoding="utf-8", errors="replace").read().strip()
        if not text:
            sys.exit("THIRD-PARTY: %s in %s %s is empty" % (f, pkg["name"], pkg["version"]))
        out.append("-" * 72)
        out.append(f)
        out.append("")
        out.append(text)
    out.append("")
print("\n".join(out))
PY
	rm -f "$meta"
	return $status
}
