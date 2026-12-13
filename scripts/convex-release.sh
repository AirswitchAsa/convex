#!/bin/sh
set -eu
path=$0
while [ -L "$path" ]; do
    link=$(readlink "$path")
    case "$link" in
        /*) path=$link ;;
        *) path=$(dirname "$path")/$link ;;
    esac
done
root=$(CDPATH= cd -- "$(dirname "$path")/.." && pwd -P)
case "${1:-}" in
    --version|-V) cat "$root/convex-version"; exit 0 ;;
esac
exec sh "$root/scripts/convex-run.sh" "$root/bin/codex" "$@"
