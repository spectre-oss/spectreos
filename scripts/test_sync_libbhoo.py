#!/usr/bin/env python3
"""Tests for scripts/sync_libbhoo.py (stdlib only)."""

import io
import json
import os
import subprocess
import sys
import tempfile
import unittest
import urllib.error
from pathlib import Path
from unittest import mock

sys.path.insert(0, str(Path(__file__).resolve().parent))

import components  # noqa: E402
import release  # noqa: E402
import sync_libbhoo  # noqa: E402


class _FakeResponse(io.BytesIO):
    def __enter__(self):
        return self

    def __exit__(self, *args):
        self.close()
        return False


class ManifestRewriteTests(unittest.TestCase):
    SAMPLE = (
        '[package]\n'
        'name = "spectre-keyboard"\n'
        'version = "0.2.1"\n'
        'edition = "2024"\n\n'
        '[dependencies]\n'
        'bhoo = { package = "libbhoo", version = "0.2.0", default-features = false }\n'
        'serde = { version = "1", features = ["derive"] }\n'
    )

    def test_updates_inline_renamed_libbhoo_version(self):
        updated, changed = sync_libbhoo.replace_libbhoo_dep_version(self.SAMPLE, "0.2.1")
        self.assertTrue(changed)
        self.assertIn('bhoo = { package = "libbhoo", version = "0.2.1", default-features = false }', updated)
        self.assertIn('version = "0.2.1"\nedition = "2024"', updated)
        self.assertIn('serde = { version = "1", features = ["derive"] }', updated)

    def test_updates_minor_and_string_form(self):
        sample = '[package]\nname = "demo"\nversion = "0.1.0"\n\n[dependencies]\nlibbhoo = "0.2.0"\n'
        updated, changed = sync_libbhoo.replace_libbhoo_dep_version(sample, "0.3.0")
        self.assertTrue(changed)
        self.assertIn('libbhoo = "0.3.0"', updated)

    def test_idempotent_and_never_downgrades(self):
        same, changed = sync_libbhoo.replace_libbhoo_dep_version(self.SAMPLE, "0.2.0")
        self.assertFalse(changed)
        self.assertEqual(same, self.SAMPLE)

        older, changed = sync_libbhoo.replace_libbhoo_dep_version(self.SAMPLE, "0.1.9")
        self.assertFalse(changed)
        self.assertEqual(older, self.SAMPLE)

    def test_rejects_path_dependency_and_missing_dep(self):
        path_dep = (
            '[package]\nname = "x"\nversion = "0.1.0"\n\n'
            '[dependencies]\nbhoo = { package = "libbhoo", path = "../../libs/libbhoo" }\n'
        )
        with self.assertRaises(release.ReleaseError):
            sync_libbhoo.replace_libbhoo_dep_version(path_dep, "0.2.1")

        no_dep = '[package]\nname = "x"\nversion = "0.1.0"\n\n[dependencies]\nserde = "1"\n'
        with self.assertRaises(release.ReleaseError):
            sync_libbhoo.replace_libbhoo_dep_version(no_dep, "0.2.1")


class CratesIndexWaitTests(unittest.TestCase):
    def test_index_contains_version_ignores_yanked_and_malformed(self):
        body = (
            'not-json\n'
            '{"name":"libbhoo","vers":"0.2.0","yanked":false}\n'
            '{"name":"libbhoo","vers":"0.2.1","yanked":true}\n'
            '{"name":"libbhoo","vers":"0.2.2","yanked":false}\n'
        )
        self.assertTrue(sync_libbhoo.index_contains_version(body, "0.2.0"))
        self.assertFalse(sync_libbhoo.index_contains_version(body, "0.2.1"))
        self.assertTrue(sync_libbhoo.index_contains_version(body, "0.2.2"))
        self.assertFalse(sync_libbhoo.index_contains_version(body, "0.3.0"))

    def test_wait_polls_until_version_appears(self):
        responses = [
            urllib.error.URLError("transient"),
            _FakeResponse(b'{"name":"libbhoo","vers":"0.2.0","yanked":false}\n'),
            _FakeResponse(
                b'{"name":"libbhoo","vers":"0.2.0","yanked":false}\n'
                b'{"name":"libbhoo","vers":"0.2.1","yanked":false}\n'
            ),
        ]
        calls = []

        def fake_open(req, timeout=15):
            calls.append(req.full_url)
            item = responses.pop(0)
            if isinstance(item, Exception):
                raise item
            return item

        sync_libbhoo.wait_for_crates_io(
            "0.2.1", timeout=10, interval=0, opener=fake_open, sleep=lambda _: None
        )
        self.assertEqual(len(calls), 3)

    def test_wait_times_out_cleanly(self):
        def fake_open(req, timeout=15):
            return _FakeResponse(b'{"name":"libbhoo","vers":"0.2.0","yanked":false}\n')

        with self.assertRaises(release.ReleaseError):
            sync_libbhoo.wait_for_crates_io(
                "0.9.0", timeout=0.01, interval=0, opener=fake_open, sleep=lambda _: None
            )


class SyncGitRepoTests(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.root = Path(self.tmp.name) / "repo"
        self.remote = Path(self.tmp.name) / "remote.git"
        self.root.mkdir()
        self._git(self.remote.parent, "init", "--bare", str(self.remote))
        self._git(self.root, "init", "-b", "main")
        self._git(self.root, "config", "user.name", "Test")
        self._git(self.root, "config", "user.email", "test@example.com")
        self._git(self.root, "remote", "add", "origin", str(self.remote))

        for name in ("keyboard", "settings"):
            manifest = self.root / f"codes/apps/{name}/Cargo.toml"
            lock = self.root / f"codes/apps/{name}/Cargo.lock"
            manifest.parent.mkdir(parents=True, exist_ok=True)
            manifest.write_text(
                f'[package]\nname = "spectre-{name}"\nversion = "0.2.0"\n\n'
                f'[dependencies]\nbhoo = {{ package = "libbhoo", version = "0.2.0", default-features = false }}\n',
                encoding="utf-8",
            )
            lock.write_text(
                'version = 4\n\n[[package]]\nname = "libbhoo"\nversion = "0.2.0"\n'
                'source = "registry+https://github.com/rust-lang/crates.io-index"\n',
                encoding="utf-8",
            )
        self._git(self.root, "add", ".")
        self._git(self.root, "commit", "-m", "chore: initial")
        self._git(self.root, "push", "-u", "origin", "main")
        self.consumers = ("codes/apps/keyboard/Cargo.toml", "codes/apps/settings/Cargo.toml")

    def tearDown(self):
        self.tmp.cleanup()

    @staticmethod
    def _git(cwd, *args):
        return subprocess.check_output(["git", *args], cwd=cwd, text=True).strip()

    def test_dry_run_and_write_and_idempotent_push(self):
        dry = sync_libbhoo.sync_libbhoo(
            self.root, "0.2.1", write=False, consumers=self.consumers
        )
        self.assertTrue(dry["dry_run"])
        self.assertEqual(dry["files"], list(self.consumers))
        self.assertIn('version = "0.2.0"', (self.root / self.consumers[0]).read_text())

        res = sync_libbhoo.sync_libbhoo(
            self.root, "0.2.1", write=True, push=True, wait_seconds=0,
            consumers=self.consumers, skip_cargo_update=True, verify=False,
        )
        self.assertTrue(res["updated"])
        self.assertEqual(res["files"], list(self.consumers))
        self.assertEqual(
            self._git(self.root, "log", "-1", "--format=%s"),
            "chore(deps): update libbhoo to 0.2.1 [skip ci]",
        )
        self.assertEqual(
            self._git(self.root, "rev-parse", "HEAD"),
            self._git(self.remote, "rev-parse", "refs/heads/main"),
        )
        for path in self.consumers:
            self.assertIn('version = "0.2.1"', (self.root / path).read_text())

        # Second run is a no-op.
        again = sync_libbhoo.sync_libbhoo(
            self.root, "0.2.1", write=True, push=True, wait_seconds=0,
            consumers=self.consumers, skip_cargo_update=True, verify=False,
        )
        self.assertFalse(again["updated"])
        self.assertEqual(again["files"], [])

    def test_refuses_pull_request_event_and_non_main_branch(self):
        with mock.patch.dict(os.environ, {"GITHUB_EVENT_NAME": "pull_request"}):
            with self.assertRaises(release.ReleaseError):
                sync_libbhoo.sync_libbhoo(
                    self.root, "0.2.1", write=True, wait_seconds=0,
                    consumers=self.consumers, skip_cargo_update=True, verify=False,
                )

        self._git(self.root, "checkout", "-b", "feature")
        with self.assertRaises(release.ReleaseError):
            sync_libbhoo.sync_libbhoo(
                self.root, "0.2.1", write=True, wait_seconds=0,
                consumers=self.consumers, skip_cargo_update=True, verify=False,
            )

    def test_retries_when_origin_main_advances_concurrently(self):
        # Advance origin/main from a separate clone before sync pushes.
        other = Path(self.tmp.name) / "other"
        self._git(self.tmp.name, "clone", "-b", "main", str(self.remote), str(other))
        self._git(other, "config", "user.name", "Other")
        self._git(other, "config", "user.email", "other@example.com")
        (other / "README.md").write_text("concurrent commit\n", encoding="utf-8")
        self._git(other, "add", "README.md")
        self._git(other, "commit", "-m", "docs: update readme")
        self._git(other, "push", "origin", "main")

        res = sync_libbhoo.sync_libbhoo(
            self.root, "0.3.0", write=True, push=True, wait_seconds=0,
            consumers=self.consumers, skip_cargo_update=True, verify=False,
        )
        self.assertTrue(res["updated"])
        self.assertTrue((self.root / "README.md").is_file())
        self.assertEqual(
            self._git(self.root, "rev-parse", "HEAD"),
            self._git(self.remote, "rev-parse", "refs/heads/main"),
        )


class RealConsumersSanityTests(unittest.TestCase):
    def test_all_registered_consumers_declare_crates_io_libbhoo(self):
        root = Path(__file__).resolve().parents[1]
        current_libbhoo = (root / "codes/libs/libbhoo/.version").read_text(encoding="utf-8").strip()
        self.assertTrue(components.LIBBHOO_CONSUMERS)
        for manifest in components.LIBBHOO_CONSUMERS:
            text = (root / manifest).read_text(encoding="utf-8")
            _, changed = sync_libbhoo.replace_libbhoo_dep_version(text, current_libbhoo)
            self.assertFalse(changed, f"{manifest} is behind libbhoo {current_libbhoo}")
            updated, bump_changed = sync_libbhoo.replace_libbhoo_dep_version(text, "99.0.0")
            self.assertTrue(bump_changed, f"{manifest} did not update for 99.0.0")
            self.assertIn('version = "99.0.0"', updated, manifest)


if __name__ == "__main__":
    unittest.main()
