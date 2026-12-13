#!/bin/sh
set -eu

binary=$1
shift
profile=${1:-}
case "$profile" in
    ''|[!a-zA-Z0-9]*|*[!a-zA-Z0-9_-]*)
        echo 'Usage: convex --account NAME [codex arguments...]' >&2
        exit 2 ;;
esac
shift

shared="$HOME/.codex"
export CODEX_HOME="$shared/profiles/$profile"
mkdir -p "$CODEX_HOME"
chmod 700 "$CODEX_HOME"

link_shared() {
    if [ ! -e "$CODEX_HOME/$1" ] && [ ! -L "$CODEX_HOME/$1" ]; then
        ln -s "$shared/$1" "$CODEX_HOME/$1"
    fi
}

config="$CODEX_HOME/config.toml"
local_config="$CODEX_HOME/codexx-local.config.toml"
if [ -f "$config" ] && [ ! -L "$config" ]; then
    if [ -e "$local_config" ] || [ -L "$local_config" ]; then
        echo "Cannot preserve $config because $local_config already exists" >&2
        exit 1
    fi
    mv "$config" "$local_config"
fi
for item in config.toml AGENTS.md hooks.json rules; do
    link_shared "$item"
done
mkdir -p "$CODEX_HOME/skills"
for source in "$shared/skills/"*; do
    [ -e "$source" ] && link_shared "skills/${source##*/}"
done

# Match codexx. Account and maintenance commands do not load a runtime overlay.
case "${1:-}" in
    login|logout|git-credential|plugin|app-server|remote-control|app|completion|update|doctor|apply|a|migrate-rollouts|cloud|exec-server|features|help|tcp-tunnel|responses-api-proxy|execpolicy)
        exec "$binary" -c 'cli_auth_credentials_store="file"' "$@" ;;
    debug)
        if [ "${2:-}" != prompt-input ]; then
            exec "$binary" -c 'cli_auth_credentials_store="file"' "$@"
        fi ;;
esac

# Profile overrides already require embedded mode for local interactive sessions.
use_embedded_session() {
    case "${1:-}" in
        exec|e|review|mcp|sandbox|debug|queue|archive|delete|unarchive|migrate-nfs-db) return 1 ;;
    esac
    for arg do
        case "$arg" in
            --) break ;;
            --no-daemon|--remote|--remote=*|--cloud) return 1 ;;
        esac
    done
    return 0
}

command_name=${1:-}
if use_embedded_session "$@"; then
    set -- --no-daemon "$@"
fi
if [ "$command_name" = agents ]; then
    exec "$binary" -c 'cli_auth_credentials_store="file"' "$@"
fi

set -- -c 'approval_policy="on-request"' -c 'approvals_reviewer="auto_review"' "$@"
if [ -f "$CODEX_HOME/theme" ]; then
    theme=$(cat "$CODEX_HOME/theme")
    set -- -c "tui.theme=\"$theme\"" "$@"
fi
set -- -c 'cli_auth_credentials_store="file"' "$@"
if [ "$profile" = f ]; then
    link_shared perfake.config.toml
    set -- --profile perfake "$@"
elif [ -f "$local_config" ]; then
    set -- --profile codexx-local "$@"
fi
exec "$binary" "$@"
