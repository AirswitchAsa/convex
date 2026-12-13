#!/bin/sh
set -eu
binary=$1
shift
scripts=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
case "${1:-}" in
    --demo-image)
        shift
        exec python3 "$scripts/convex-image-demo.py" "$binary" "$@" ;;
    --account)
        shift
        exec sh "$scripts/convex-profile.sh" "$binary" "$@" ;;
    agents|tcp-tunnel|exec|e|review|login|git-credential|logout|mcp|plugin|app-server|remote-control|app|completion|update|doctor|sandbox|debug|execpolicy|resume|queue|archive|delete|migrate-rollouts|migrate-nfs-db|unarchive|fork|responses-api-proxy|exec-server|features|help)
        ;;
    [a-zA-Z0-9]*)
        if [ "${2:-}" = login ] || [ -d "$HOME/.codex/profiles/$1" ]; then
            exec sh "$scripts/convex-profile.sh" "$binary" "$@"
        fi ;;
esac
exec "$binary" "$@"
