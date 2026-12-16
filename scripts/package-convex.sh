#!/usr/bin/env bash
set -euo pipefail

tag=$1
cache=$2
target=aarch64-apple-darwin
cli=$cache/release/codex
version=$(awk -F '"' '/^version = "/ {print $2; exit}' codex-rs/Cargo.toml)
[[ $tag =~ ^v[0-9]+[.][0-9]+[.][0-9]+-[1-9][0-9]*$ && ${tag%-*} == "v$version" ]]
upstream=codex-package-$target.tar.gz
downloads=$cache/convex-runtime/$version
mkdir -p "$downloads"
if [[ ! -f "$downloads/$upstream" ]]; then
    gh release download "rust-v$version" -R openai/codex -p "$upstream" -D "$downloads"
fi
digest=a039520624ee9051173c11d88c46a3623d8820e17315176586573b2d3b651f8a
(cd "$downloads" && echo "$digest  $upstream" | shasum -a 256 -c -)

name=convex-${tag#v}-$target
stage=$(mktemp -d)
trap 'rm -rf "$stage"' EXIT
runtime=$stage/runtime
mkdir "$runtime"
tar -xzf "$downloads/$upstream" -C "$runtime"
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
out=${OUT_DIR:-dist/$tag}
mkdir -p "$out"
COPYFILE_DISABLE=1 tar -C "$stage" -czf "$out/$name.tar.gz" "$name"

mkdir "$stage/test"
tar -xzf "$out/$name.tar.gz" -C "$stage/test" --strip-components=1
(
    export HOME="$stage/home"
    unset CODEX_HOME
    mkdir -p "$HOME/.codex/profiles/work"
    ln -s "$stage/test/bin/convex" "$stage/convex"
    "$stage/convex" --version | grep -F "convex ${tag#v} "
    "$stage/convex" work --version | grep -Fx "codex-cli $version"
    "$stage/convex" --help >/dev/null
    "$stage/test/codex-path/rg" --version
)
(cd "$out" && shasum -a 256 "$name.tar.gz" > SHA256SUMS)
echo "Ready in $out"
