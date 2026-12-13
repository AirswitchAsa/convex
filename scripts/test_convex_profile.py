"""Check the profile launcher's account boundary without opening a real login."""

import os
import subprocess
import tempfile
import unittest
from pathlib import Path


class ConvexProfileTests(unittest.TestCase):
    def setUp(self):
        directory = tempfile.TemporaryDirectory()
        self.addCleanup(directory.cleanup)
        self.home = Path(directory.name)
        self.shared = self.home / ".codex"
        self.profile = self.shared / "profiles" / "work"
        self.profile.mkdir(parents=True)
        self.cli = self.home / "codex"
        self.cli.write_text('#!/bin/sh\nprintf "%s\\n" "$CODEX_HOME" "$@"\n')
        self.cli.chmod(0o700)

    def launch(self, *args, status=0):
        result = subprocess.run(
            ["sh", Path(__file__).with_name("convex-profile.sh"), self.cli, *args],
            env={"HOME": str(self.home), "PATH": os.environ["PATH"]},
            check=False,
            text=True,
            capture_output=True,
        )
        self.assertEqual(result.returncode, status, result.stderr)
        return result.stdout.splitlines()

    def test_runtime_keeps_local_settings_and_arguments(self):
        config = self.profile / "config.toml"
        config.write_text('model = "local"')
        (self.profile / "theme").write_text("github\n")
        args = ["exec", "two words", "-c", 'tui.theme="nord"']
        result = self.launch("work", *args)
        self.assertEqual(result, self.launch("work", *args))
        self.assertEqual(result[:3], [str(self.profile), "--profile", "codexx-local"])
        self.assertIn('tui.theme="github"', result)
        self.assertEqual(result[-len(args) :], args)
        self.assertEqual(config.resolve(), self.shared.resolve() / "config.toml")
        self.assertEqual(
            (self.profile / "codexx-local.config.toml").read_text(), 'model = "local"'
        )

    def test_local_chats_explicitly_use_the_required_embedded_server(self):
        for args in ([], ["resume", "--last"], ["fork"], ["agents"], ["--", "--remote"]):
            with self.subTest(args=args):
                result = self.launch("work", *args)
                self.assertEqual(result.count("--no-daemon"), 1)
                self.assertIn('cli_auth_credentials_store="file"', result)
                self.assertEqual(result[result.index("--no-daemon") + 1 :], args)
        self.assertIn('approvals_reviewer="auto_review"', self.launch("work"))
        self.assertNotIn('approvals_reviewer="auto_review"', self.launch("work", "agents"))

    def test_preserves_explicit_server_selection_and_noninteractive_commands(self):
        for args in (
            ["--remote", "unix://"],
            ["resume", "--remote=unix://", "--last"],
            ["agents", "--cloud"],
            ["fork", "--no-daemon"],
            ["exec", "two words"],
            ["queue", "list"],
        ):
            with self.subTest(args=args):
                result = self.launch("work", *args)
                self.assertEqual(result.count("--no-daemon"), args.count("--no-daemon"))
                self.assertEqual(result[-len(args) :], args)

    def test_login_uses_the_same_account_without_runtime_settings(self):
        path = str(self.profile.parent / "f")
        self.assertEqual(self.launch("f", "resume")[:3], [path, "--profile", "perfake"])
        self.assertEqual(
            self.launch("f", "login", "status"),
            [path, "-c", 'cli_auth_credentials_store="file"', "login", "status"],
        )

    def test_rejects_traversal_and_preserves_conflicting_configs(self):
        self.launch("../escape", status=2)
        self.assertFalse((self.shared / "escape").exists())
        config = self.profile / "config.toml"
        config.write_text("original")
        (self.profile / "codexx-local.config.toml").write_text("second")
        self.launch("work", status=1)
        self.assertEqual(config.read_text(), "original")


if __name__ == "__main__":
    unittest.main()
