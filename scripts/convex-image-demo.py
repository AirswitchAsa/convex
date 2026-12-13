"""Replay a local Markdown image in a disposable Convex session."""

import json
import os
import shutil
import subprocess
import sys
import tempfile
import uuid
from pathlib import Path


def replay(binary, image):
    with tempfile.TemporaryDirectory(prefix="convex-image-") as directory:
        home = Path(directory).resolve()
        work = home / "preview"
        work.mkdir()
        name = "sample" + image.suffix.lower()
        shutil.copyfile(image, work / name)
        (home / "config.toml").write_text(f"""
model_provider = "preview"
check_for_update_on_startup = false
[model_providers.preview]
name = "Offline preview"
base_url = "http://127.0.0.1:1/v1"
wire_api = "responses"
[projects.{json.dumps(str(work))}]
trust_level = "trusted"
[tui]
fullscreen_transcript = true
alternate_screen = "always"
""")
        thread = str(uuid.uuid4())
        stamp = "2026-01-01T12:00:00Z"
        path = (
            home / "sessions/2026/01/01" / f"rollout-2026-01-01T12-00-00-{thread}.jsonl"
        )
        path.parent.mkdir(parents=True)
        body = f"![Preview](./{name})\n\nLocal Markdown image · `{name}`"
        with path.open("w") as stream:

            def write(record, **payload):
                print(
                    json.dumps(
                        {"timestamp": stamp, "type": record, "payload": payload}
                    ),
                    file=stream,
                )

            write(
                "session_meta",
                id=thread,
                session_id=thread,
                timestamp=stamp,
                cwd=str(work),
                originator="codex",
                cli_version="0.0.0",
                source="cli",
                model_provider="preview",
            )
            write("event_msg", type="task_started", turn_id=thread)
            write(
                "event_msg",
                type="user_message",
                message="Inline image preview",
                kind="plain",
            )
            write("event_msg", type="agent_message", message=body)
            write(
                "event_msg",
                type="task_complete",
                turn_id=thread,
                last_agent_message=body,
            )

        env = dict(os.environ, HOME=str(home), CODEX_HOME=str(home))
        return subprocess.call(
            [binary, "--no-daemon", "resume", thread], cwd=work, env=env
        )


if __name__ == "__main__":
    if len(sys.argv) > 3:
        sys.exit("Usage: convex --demo-image [image]")
    sample = (
        Path(__file__).resolve().parents[1]
        / "codex-rs/skills/src/assets/samples/imagegen/assets/imagegen.png"
    )
    image = Path(sys.argv[2]) if len(sys.argv) == 3 else sample
    if not image.is_file() or image.suffix.lower() not in {
        ".png",
        ".jpg",
        ".jpeg",
        ".webp",
        ".gif",
    }:
        sys.exit(f"Expected a local image file, got {image}")
    sys.exit(replay(sys.argv[1], image))
