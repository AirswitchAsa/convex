#!/bin/sh
# Source before Cargo builds requiring Codex's pinned Apple Silicon V8 artifacts.
# The manifest hash is pinned by upstream rust-v0.179.0 in third_party/v8.
if [ "$(uname -sm)" = 'Darwin arm64' ] && [ -z "${RUSTY_V8_ARCHIVE:-}" ] && [ -z "${RUSTY_V8_SRC_BINDING_PATH:-}" ]; then
    v8_dir="$target/convex-v8/152.2.0"
    v8_manifest=rusty_v8_ptrcomp_sandbox_release_aarch64-apple-darwin.sha256
    v8_archive=librusty_v8_ptrcomp_sandbox_release_aarch64-apple-darwin.a.gz
    v8_binding=src_binding_ptrcomp_sandbox_release_aarch64-apple-darwin.rs
    mkdir -p "$v8_dir"
    for v8_file in "$v8_manifest" "$v8_archive" "$v8_binding"; do
        if [ ! -f "$v8_dir/$v8_file" ]; then
            gh release download rusty-v8-v152.2.0 -R openai/codex -p "$v8_file" -D "$v8_dir"
        fi
    done
    (cd "$v8_dir" && printf '%s  %s\n' 5cebc5830127b460ae8af23004430fd70b535bb22d599d68d024b60df08400d8 "$v8_manifest" | shasum -a 256 -c - && shasum -a 256 -c "$v8_manifest") >&2
    RUSTY_V8_ARCHIVE="$v8_dir/$v8_archive"
    RUSTY_V8_SRC_BINDING_PATH="$v8_dir/$v8_binding"
    export RUSTY_V8_ARCHIVE RUSTY_V8_SRC_BINDING_PATH
fi
