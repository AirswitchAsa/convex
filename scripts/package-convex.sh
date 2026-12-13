#!/usr/bin/env bash
set -euo pipefail

tag=$1
target=$2
runtime=$3
cli=$4
version=$(awk -F '"' '/^version = "/ {print $2; exit}' codex-rs/Cargo.toml)
[[ $tag =~ ^v[0-9]+[.][0-9]+[.][0-9]+-[1-9][0-9]*$ && ${tag%-*} == "v$version" ]]
python3 - "$runtime/codex-package.json" "$version" "$target" <<'PY'
import json
import sys
with open(sys.argv[1]) as f:
    package = json.load(f)
if (package["version"], package["target"], package["entrypoint"]) != (*sys.argv[2:], "bin/codex"):
    sys.exit("Unexpected upstream Codex runtime")
PY

name=convex-${tag#v}-$target
stage=$(mktemp -d)
trap 'rm -rf "$stage"' EXIT
root=$stage/$name
mkdir -p "$root/bin" "$root/scripts"
cp -R "$runtime"/{codex-package.json,codex-path,codex-resources} "$root/"
cp "$runtime"/bin/{codex-code-mode-host,codex-exec-server} "$root/bin/"
install -m 755 "$cli" "$root/bin/codex"
install -m 755 scripts/convex-release.sh "$root/bin/convex"
cp scripts/convex-{run.sh,profile.sh,image-demo.py} "$root/scripts/"
sample=codex-rs/skills/src/assets/samples/imagegen/assets/imagegen.png
mkdir -p "$root/$(dirname "$sample")"
cp "$sample" "$root/$sample"
cp LICENSE NOTICE README.md CONVERSATIONS.md "$root/"
echo "convex ${tag#v} (Codex $version)" > "$root/convex-version"
out=${OUT_DIR:-dist}
mkdir -p "$out"
COPYFILE_DISABLE=1 tar -C "$stage" -czf "$out/$name.tar.gz" "$name"
