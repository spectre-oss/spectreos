"""Offline integration tests against the local CLI, with no user projects."""

import os
import shutil
import subprocess
import unittest
import zipfile
from pathlib import Path
from tempfile import TemporaryDirectory
from unittest.mock import patch

from tasktree import Output, Progress, Tasktree, TasktreeError

ROOT = Path(__file__).resolve().parents[1]
BINARY = ROOT / "bin" / "tasktree"


class BindingTest(unittest.TestCase):
    def setUp(self):
        directory = TemporaryDirectory()
        self.addCleanup(directory.cleanup)
        self.home = Path(directory.name).resolve()
        self.client = Tasktree(BINARY, home=self.home, cwd=self.home, timeout=10)
        self.p = self.client.init(
            "sample", "Sample project", drive_path=self.home / "drive"
        )
        self.file = self.home / "input file.txt"
        self.file.write_text("Body from file\n", encoding="utf-8")

    def test_project_and_cli_interoperate(self):
        client, p = self.client, self.p
        self.assertEqual(client.list_projects(), ["sample"])
        self.assertIn("Sample project", client.list())
        self.assertEqual(p.tree(), p.list())
        self.assertIn("-print-id", p.help("new-task"))
        self.assertIn("--json", p.help("details"))
        self.assertIn("Sample project", p.details())
        self.assertEqual(p.progress, Progress(0, 0))
        title = 'Δ 🗺 $(touch injected) "quote"'
        task = p.new_task(
            title, description="a\nb", state="in_progress", priority="urgent"
        )
        self.assertEqual(task.id, 2)
        self.assertEqual(p[2].info["title"], title)
        self.assertFalse((self.home / "injected").exists())
        self.assertEqual(task.info["description"], "a\nb")
        child = task.new_task("Check")
        self.assertEqual(child.info["parent"], 2)
        self.assertIn("Check", task.list())
        self.assertIn("Check", task.details())
        self.assertIn("Check", p.next())
        child.switch()
        self.assertEqual(p.current.id, child.id)
        self.assertIn("Check", p.resume())
        self.assertIn("pending", child.state())
        client.run("sample", "3", "state", "done")
        self.assertEqual(child.info["state"], "done")
        self.assertEqual(client["sample"].progress, (1, 2))
        self.assertIsInstance(task.help(), Output)
        self.assertIn("objective", task.help())
        self.assertIn("tasktree", client.help())
        self.assertIn("new-task", client.man())
        self.assertIn("new-task", client.bash_completion())
        self.assertEqual(
            client.render(ROOT / "cmd.yml"), (ROOT / "cmd.txt").read_text()
        )
        self.assertEqual(repr(Output("a\nb\n")), "a\nb")

    def test_changes_and_dependencies(self):
        p = self.p
        p.state("in_progress")
        self.assertIn("in_progress", p.state())
        p.add("Parent", subtasks=["One", "Two"])
        one, two = p[3], p[4]
        self.assertEqual(one.info["parent"], 2)
        two.blockers(3, 3)
        self.assertEqual(two.info["blockers"], [3])
        self.assertIn("One", two.blockers())
        with self.assertRaises(TasktreeError):
            one.blockers(4)
        two.blockers(clear=True)
        self.assertFalse(two.info.get("blockers"))
        two.priority("high")
        self.assertIn("high", two.priority())
        two.edit(title="Two revised", description="before")
        two.append_description("after")
        self.assertEqual(two.info["description"], "before\nafter")
        two.description("append")
        self.assertEqual(two.info["description"], "append")
        two.move(1)
        self.assertEqual(two.info["parent"], 1)
        with self.assertRaises(TasktreeError):
            p[2].delete()
        p[2].delete(recursive=True)
        self.assertEqual([task.id for task in p], [1, 4])
        self.assertEqual(p.progress.total, 1)
        with self.assertRaises(KeyError):
            _ = one.info
        self.assertEqual(p.new_task("New", parent=4).id, 5)
        self.assertEqual(p[5].info["parent"], 4)
        p[5].delete()

    def test_objectives(self):
        task = self.p.new_task("Test")
        task.add_objective("Check input")
        task.add_objective("Check output")
        self.assertIn("Check input", task.objectives())
        self.assertIn("pending", task.objective(1))
        task.objective(1, "done")
        self.assertEqual(task.info["objectives"][0]["state"], "done")
        task.delete_objective(1)
        self.assertIn("Check output", task.objective(2))
        with self.assertRaises(TasktreeError):
            task.objective(1)

    def test_text_inputs(self):
        p = self.p
        p.description("append")
        p.append_description(file=self.file)
        self.assertEqual(
            p.snapshot()["project_description"], "append\nBody from file\n"
        )
        p.edit(description="--help")
        self.assertIn("--help", p.description())
        p.description("")
        self.assertEqual(p.snapshot()["project_description"], "")
        p.add_guide("Test guide", "--help")
        self.assertIn("Test guide", p.guides())
        self.assertEqual(p.guide("test guide"), "--help\n")
        p.update_guide("Test guide", file=self.file)
        self.assertEqual(p.guide("Test guide"), "Body from file\n")
        p.delete_guide("Test guide")
        self.assertFalse(p.snapshot()["guides"])
        for target in (p, p[1]):
            with self.subTest(target=target):
                target.note("list")
                self.assertIn("list", target.notes())
                target.note(file=self.file)
                target.update_note(1, "--stdin\nΔ")
                self.assertEqual(target.view_note(1), "--stdin\nΔ\n")
                target.remove_note(1)
                self.assertEqual(target.view_note(2), "Body from file\n")
                with self.assertRaises(TasktreeError):
                    target.view_note(1)
                with self.assertRaises(ValueError):
                    target.note("x", file=self.file)
                with self.assertRaises(ValueError):
                    target.note()

    def test_paths(self):
        p = self.p
        (self.home / "2").touch()
        p.attach("2", self.file)
        self.assertIn(str(self.file), p.attach())
        self.assertEqual(len(p.snapshot()["project_attachments"]), 2)
        p[1].attach(self.file)
        p[1].related(self.file, self.file)
        self.assertEqual(p[1].info["attachments"], [str(self.file)])
        self.assertEqual(p[1].info["related_files"], [str(self.file)])
        self.assertIn(str(self.file), p[1].related())
        with self.assertRaises(TasktreeError):
            p[1].attach("absent")

    def test_errors(self):
        for name in ["..", "bad/id", "init", "new-task", "list", "git", "foo\n"]:
            with self.assertRaises(ValueError):
                self.client.project(name)
        for task_id in (0, -1, "1", True):
            with self.assertRaises(ValueError):
                self.p.task(task_id)
        with self.assertRaises(TasktreeError) as error:
            self.p.new_task("Invalid", priority="other")
        self.assertNotEqual(error.exception.returncode, 0)
        self.assertEqual(self.p.progress.total, 0)
        with self.assertRaises(TasktreeError):
            Tasktree(self.home / "missing", home=self.home).list_projects()
        with self.assertRaises(ValueError):
            self.p[1].blockers(2, clear=True)
        with self.assertRaises(TypeError):
            self.p[1].delete(recursive="false")
        with self.assertRaises(ValueError):
            self.p.new_task("invalid\0title")
        with self.assertRaises(TypeError):
            self.p.add("x", subtasks="one")
        with patch(
            "subprocess.run", side_effect=subprocess.TimeoutExpired("private", 1)
        ):
            with self.assertRaisesRegex(TasktreeError, "timed out") as deadline:
                self.p.details()
            self.assertNotIn("private", str(deadline.exception))

    def test_notification_and_pack(self):
        # No client is invoked and no message is sent.
        self.p.configure_notification(
            sigma_bin=BINARY, sigma_responsible_alias="local-test"
        )
        self.p.notification(False)
        self.assertIn("off", self.p.notification().lower())
        self.p.notification(True)
        self.assertNotIn("sigma", self.p.snapshot())
        self.assertNotIn("local-test", self.p.run("details", "--json"))
        with patch.object(self.p, "run") as run:
            for action in ("start", "sync", "stop"):
                self.p.webxdc(action)
                run.assert_called_with("notification", "webxdc", action)
        packed = self.home / "example.xdc"
        self.client.webxdc_pack(packed)
        self.assertTrue(zipfile.is_zipfile(packed))

    def test_local_plan(self):
        # Exercise the supported legacy cwd commands with a fixture in the test home.
        plan = self.home / "tasktree.json"
        plan.write_text('{"current":1,"tasks":[{"parent":0,"title":"Legacy"}]}')
        self.assertIn("Legacy", self.client.tree())
        item = self.client.new_task("Child")
        self.client.switch(item)
        self.client.add("Test", subtasks=["A", "B"])
        self.assertIn("Test", self.client.tree())
        self.assertIn(str(self.file), self.client.attach(item, self.file))
        self.assertEqual(self.p.progress.total, 0)

    @unittest.skipUnless(shutil.which("git"), "Git is unavailable")
    def test_git_in_temporary_repositories(self):
        env = {
            "HOME": str(self.home),
            "GIT_CONFIG_GLOBAL": os.devnull,
            "GIT_CONFIG_NOSYSTEM": "1",
            "GIT_ALLOW_PROTOCOL": "file",
        }
        for role in ("AUTHOR", "COMMITTER"):
            env[f"GIT_{role}_NAME"] = "Tasktree Test"
            env[f"GIT_{role}_EMAIL"] = "tasktree@example.org"
        with patch.dict(os.environ, env):
            remote = str(self.home / "test remote.git")
            subprocess.run(
                ["git", "init", "-q", "--bare", "-b", "main", remote], check=True
            )
            self.p.git_init()
            self.p.git_remote(remote)
            self.p.git_status()
            self.p.git_push()
            other = self.client["other"]
            other.git_clone(remote)
            other.new_task("Test Git")
            other.git_commit("Add example")
            self.assertIn("Add example", other.git_log())
            other.git_push()
            self.p.git_fetch()
            self.assertEqual(self.p.progress, (0, 0))
            self.p.git_pull()
            self.assertEqual(self.p.progress, (0, 1))

    def test_install_commands(self):
        with patch.object(self.client, "run") as run:
            self.client.skill_install_codex(global_install=True)
            run.assert_called_with("skill-install-codex", "--global", stdin="")
            self.client.skill_install_codex(self.home)
            run.assert_called_with("skill-install-codex", str(self.home), stdin="")
            self.client.bash_completion_install()
            run.assert_called_with("bash-completion-install")
        with self.assertRaises(ValueError):
            self.client.skill_install_codex(self.home, global_install=True)


if __name__ == "__main__":
    unittest.main()
