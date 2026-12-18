# Convex

Convex is a conversational interface for Codex. The original `./conversations` launcher remains available.

Examples use `./convex` from a source checkout. In a release, use `bin/convex` or the installed `convex` command. It uses the current directory and the usual Codex account, settings, permissions and history. Use `CODEX_CONVERSATIONS=0 ./convex` to compare with the upstream presentation.

## Accounts

Use `./convex t`, `./convex p resume --last` or `./convex f login status` with existing `codexx` profiles. Convex reads the same `~/.codex/profiles/<name>` directories and works without Nix. Each keeps its own login, history and Convex theme. Config, instructions, hooks, rules and skills are shared by default. A pre-existing local config moves to `codexx-local.config.toml` and loads as an overlay. Account `f` uses `perfake.config.toml` for runtime commands.

Local chats launched with an account name use Codex’s embedded server (`--no-daemon`) because the launcher passes per-account settings on the command line. Plain `./convex` keeps Codex’s normal shared server selection.

Use `./convex work login` to create a new account. Only existing accounts take precedence over a one-word prompt. Built-in commands always take precedence over account names. Use `./convex --account NAME` to force an account or `./convex -- t` for the literal prompt “t”. Codex’s own `--profile` selects a configuration overlay.

## Using the interface

- Click **Chats**, press **Ctrl+X** then **a**, or press **←** from an empty draft to open the session browser. Hover highlights a chat. Right or **‹** hides the browser. Choosing a session closes it and restores the draft. Press **n** in Chats to start a new chat in the selected folder, or type `/new` in the composer for checkout choices when available. The centered heading shows a shortened project path and the current chat title.
- Open **Convex settings** with **Ctrl+.**, **F5**, `/convex` or the colored dot. Appearance lists five light themes (Sora 空, Washi 和紙, Sakura 桜, Fuji 藤 and Ruri 瑠璃) and five dark themes (Yozora 夜空, Sumi 墨, Hisui 翡翠, Shinonome 東雲 and Yamabuki 山吹). With no saved choice, Convex uses Sora on light terminals and Yozora on dark or undetected backgrounds. Hover or use ↑ and ↓ to preview the palette, syntax and diff colors. Use ← and → to adjust the width in eight-column steps. Press 0 for Auto. Click a theme or press Enter to save both settings. Escape cancels the preview.
- Theme and width preferences use the existing `conversations-accent` file in the local Codex home. An old accent choice now selects its matching theme. The native `/theme` picker can override syntax highlighting until you choose another full theme. The terminal controls fonts and character cell dimensions. Full palettes require truecolor or 256 colors.
- You can start typing while Convex opens a chat. The draft stays in place when the session is ready. The surface `z = (x² + y²) / 2` rotates while loading and slows down as you draft the first message. Click it to pause or resume the animation. Disabling animations in Codex keeps the illustration still.
- Local Markdown images in completed replies, such as `![Surface](./surface.png)`, use terminal graphics when available. In a truecolor or 256-color terminal without graphics, Convex draws smaller previews with half-block characters. Web images remain clickable links. Sent attachments can appear as numbered labels.
- Run `./convex --demo-image` to replay a completed reply with a blue and yellow sample image. Pass a local path to try your own image. This uses Python 3 and a temporary session without a model request.
- Click **Sidecar**, press **Ctrl+X** then **s**, or press **→** from an empty draft to open or restore the right pane. **Ctrl+X** then **t** opens its tab list. Left from the list or an empty side chat hides the pane and returns to the parent. **›** hides it without closing any tabs. Inside a draft, arrows move the cursor. The ↻ control refreshes files and chats. Use ≡ to return to the list from a tab.
- On macOS, clicking a local document in Sidecar opens its default application. Executables, launcher files, remote documents and automatic previews stay internal. Line-specific source links in the main transcript retain navigation.
- Hover a block in a completed reply to shade it, then click to copy it as Markdown. Hard breaks split prose. Soft wraps stay together, as do fenced code blocks and tables. Drag to select text or click a link to open it. Dragging over either half of a wide character selects the whole character. Use `/copy` for the latest full reply. With a selection, Enter copies and resumes following the conversation after confirmation. Ctrl+C or right-click on a normal mouse selection copies in place.
- The header always spans the pane. In Auto, the input and stats also span the pane while the transcript stays centered up to 136 columns or your `tui.max_conversation_width`. A manual width centers the transcript, input and stats together. Full uses the entire pane.
- The **model button** shows the version, name and reasoning effort, for example `GPT-6.3-Astra (high)`. It uses the catalog default when no effort is selected and omits the suffix when no level is available. The button highlights on hover. Click to open the native picker. The bottom row is reserved for Codex notices and hints when space allows.
- **Context** shows current tokens and capacity. The full-height dot grids use five cells for the five-hour window and seven for the week. The stronger color shows how much you’ve used. The clock and date give the local reset schedule. Narrow panes switch to percentages.
- **Reset expires** shows the next reported credit expiry when there’s room. `(+1)` means one more reset credit is available. Use `/usage` for details.
- Use `/statusline` for additional fields. The header shows the repository path. Enabling `git-branch` adds the current branch there when the full title fits.
- During a turn, one row between the activity status and the input stays blank until a tip appears. Copy feedback appears above the status. Use `/ps` to inspect them.
- Press **Enter** or click **↑** beside an idle draft to send. Use Up to recall a prompt. Double Esc no longer rewinds a conversation.

## Releases

Build on Apple Silicon from a clean, pushed commit with [GitHub CLI](https://cli.github.com/) installed. The tag combines the Codex version and a Convex revision. For example, to publish revision 2 of Codex 0.177.3, run

```sh
./convex --package 2
gh release create v0.177.3-2 -R AirswitchAsa/convex --target "$(git rev-parse HEAD)" --latest \
  --title "Convex 0.177.3-2" --notes "Apple Silicon build based on Codex 0.177.3. Not notarized." \
  dist/v0.177.3-2/*.tar.gz dist/v0.177.3-2/SHA256SUMS
```

The first command builds locally, verifies the upstream runtime, tests the extracted archive and writes its checksum. Only the second command publishes. Increment the revision for each release on the same base. When updating Codex, reset the revision to 1 and refresh the Apple Silicon runtime digest in [package-convex.sh](scripts/package-convex.sh).

## Iterating

Install [rustup](https://rustup.rs/) and the [Codex build prerequisites](docs/install.md), then run `./convex` from the checkout. The first launch builds from source.

Run `./convex --build` after edits and `./convex --test` for focused checks. Both commands use the Rust workspace lockfile. A fresh checkout needs the pinned Rust toolchain on PATH. The launcher also recognizes the workspace-local toolchain under `codex-rs/target/local`. Apple Silicon builds download the upstream-pinned V8 artifacts with GitHub CLI and verify them against the upstream manifest; refresh this pin in `scripts/convex-v8.sh` when the upstream V8 version changes.

The launcher stages a versioned runtime under `codex-rs/target`. For read-only checkouts, set `CONVEX_TARGET_DIR` to a writable build directory unique to the revision. With a matching Apple Silicon Homebrew package it copies the Code Mode host, execution server, bundled search tool and voice resources. Otherwise Cargo builds the two helper binaries alongside the CLI. This fallback needs a system ripgrep and lacks the packaged voice resources.

The fork is based on upstream `rust-v0.179.0`. Keep the app server, protocol, configuration schema and persisted thread data upstream-owned. In `codex-rs/tui/src`, the main change points are

| Area | Module | Contract |
|---|---|---|
| Presentation | `conversation.rs`, `conversation/theme.rs`, `style.rs` | Activate after fullscreen ownership is resolved. Preserve theme contrast and native scrollback. |
| Welcome | `startup_draft_layout.rs`, `empty_state_animation/print.rs` | Draw only inside unused transcript space. Stop scheduling motion while paused or unfocused. |
| Navigation | `app/chat_strip.rs` | Derive the title from the current thread. Route clicks through native actions and pickers. |
| Pickers | `bottom_pane/list_selection_view.rs`, `chatwidget/interaction.rs` | Use painted row bounds for wrapped options. Mouse selection is limited to the theme and model pickers. |
| Prompt block | `transcript_view/prompt_block.rs` | Keep decoration out of source text. Recompute the same inset for paint, links and selection on reflow. |
| Reply typography | `history_cell/messages.rs`, `markdown_render.rs`, `wrapping.rs` | Keep live and completed gutters aligned. Preserve Markdown in copy metadata. |
| Composer | `bottom_pane/chat_composer/send_button.rs`, `chatwidget/status_surfaces.rs` | Read model and usage from the active session. Require matching press, release and draft revision for submission. |
| File opening | `app/open_local_file.rs` | Only user navigation may launch a document. Keep model-initiated previews internal. |
| Split view | `app/side_pane.rs`, `app/owned_transcript.rs`, `app/side_focus.rs` | Keep the parent header stable and use the same draft layout in both panes. |
| Reply copy | `transcript_view/reply_copy.rs` | Use the native response source and clipboard path. |
| Image fallback | `transcript_view/text_images.rs`, `transcript_view/image_requests.rs` | Decode only visible local images through the workspace check. Preserve source text for copy and Find. |

When moving to a new upstream tag, compare changes in these modules and their callers. Regenerate the workspace lockfile if the release tag still carries placeholder versions. Check dependency changes separately. Run the focused checks, then compare both modes with a streamed reply, a tool call, a resize, two chats, an unsent draft and a pending approval.
