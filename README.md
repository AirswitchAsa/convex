# Convex

**Conversational Codex** is a mouse-friendly fork of [OpenAI Codex](https://github.com/openai/codex) for the terminal.

I wanted long conversations to be easier to read and earlier work to be easier to find. Convex centers the conversation, renders Markdown and math, and keeps activity beside the input. Click a reply block to copy it, **Chats** to switch conversations, or **Sidecar** to open a file in its default app.

![Convex in the Sora theme, showing a question about convex functions, a Python example and a rendered inequality](docs/convex.png)

## Install

Download the [latest release](https://github.com/AirswitchAsa/convex/releases/latest) for Apple Silicon. Linux users can [build from source](CONVERSATIONS.md#iterating). Check the archive against `SHA256SUMS`, extract it, and run `bin/convex`. Keep the folder together. You can symlink `bin/convex` into your PATH. macOS builds are not notarized.

Convex uses your existing Codex login, settings and history. Open settings with the colored dot, `Ctrl+.`, `F5`, or `/convex` to preview themes and adjust the reading width.

[Profiles, controls and development](CONVERSATIONS.md) · [Upstream v0.179.0](https://github.com/openai/codex/tree/rust-v0.179.0) · [Apache 2.0](LICENSE)
