# Convex

**Conversational Codex** is a mouse-friendly fork of [OpenAI Codex](https://github.com/openai/codex) for the terminal.

I wanted long conversations to be easier to read and earlier work to be easier to find. Convex centers the conversation, renders Markdown and math, and keeps activity beside the input. Click a reply block to copy it, **Chats** to switch conversations, or **Sidecar** to open a file in its default app.

![Convex in the Sora theme, showing a question about convex functions, a Python example and a rendered inequality](docs/convex.png)

## Run

With [rustup](https://rustup.rs/) and the [Codex build prerequisites](docs/install.md) installed, run the following in a terminal.

```sh
git clone https://github.com/AirswitchAsa/convex.git
cd convex
./convex
```

The first launch builds from source. Convex uses your existing Codex login, settings and history. Open settings with the colored dot, `Ctrl+.`, `F5`, or `/convex` to preview themes and adjust the reading width.

[Profiles, controls and development](CONVERSATIONS.md) · [Upstream v0.177.3](https://github.com/openai/codex/tree/rust-v0.177.3) · [Apache 2.0](LICENSE)
