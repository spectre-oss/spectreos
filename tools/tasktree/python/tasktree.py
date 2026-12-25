"""Interactive access to Tasktree through its installed Go CLI (Python 3.10+).

>>> from tasktree import Tasktree
>>> client = Tasktree()
>>> project = client["demo"]
>>> # project.current.info  # inspect the currently selected task
"""

from __future__ import annotations

import json
import os
import re
import shutil
import subprocess
from collections.abc import Iterable, Iterator
from pathlib import Path
from typing import Any, NamedTuple

__all__ = ["Output", "Progress", "Project", "Task", "Tasktree", "TasktreeError"]

PathArg = str | os.PathLike[str]
_RESERVED = frozenset(
    [
        "add",
        "attach",
        "bash-completion",
        "bash-completion-install",
        "description",
        "details",
        "edit",
        "git",
        "guide",
        "init",
        "list",
        "list-projects",
        "man",
        "new-task",
        "next",
        "note",
        "notification",
        "render",
        "resume",
        "skill-install-codex",
        "state",
        "switch",
        "tree",
        "webxdc-pack",
    ]
)


class Output(str):
    """CLI text that displays as lines at a Python prompt."""

    def __repr__(self) -> str:
        return self.rstrip("\n") or "''"


class Progress(NamedTuple):
    done: int
    total: int


class TasktreeError(RuntimeError):
    """An invocation failed. The exception excludes the command and its arguments."""

    def __init__(self, message: str, returncode: int | None = None):
        super().__init__(message)
        self.returncode = returncode


def _id(number: int) -> str:
    if type(number) is not int or number < 1:
        raise ValueError("expected a positive integer ID")
    return str(number)


def _value(value: PathArg) -> str:
    arg = os.fspath(value)
    if not isinstance(arg, str) or "\0" in arg:
        raise ValueError("expected text without NUL characters")
    return arg


def _option(name: str, value: str | None) -> list[str]:
    return [] if value is None else [f"-{name}={_value(value)}"]


def _optional(value: PathArg | None) -> list[str]:
    return [] if value is None else [_value(value)]


def _sigma(binary: PathArg | None, alias: str | None) -> list[str]:
    args = []
    if binary is not None:
        args.extend(("--sigma-bin", _value(binary)))
    if alias is not None:
        args.extend(("--sigma-responsible-alias", _value(alias)))
    return args


def _add(title: str, subtasks: Iterable[str]) -> list[str]:
    if isinstance(subtasks, str):
        raise TypeError("pass a sequence of subtask titles")
    args = ["add", title]
    for name in subtasks:
        args.extend(("--subtask", name))
    return args


def _new(
    title: str,
    parent: int | None,
    description: str | None,
    state: str | None,
    priority: str | None,
) -> list[str]:
    args = ["new-task", "-print-id", f"-title={_value(title)}"]
    if parent is not None:
        args.append(f"-parent={_id(parent)}")
    return (
        args
        + _option("description", description)
        + _option("state", state)
        + _option("priority", priority)
    )


def _saved_id(output: Output) -> int:
    if not re.fullmatch(r"[1-9]\d*", output.strip()):
        raise TasktreeError("expected a saved task ID from new-task -print-id")
    return int(output)


class _Commands:
    def run(self, *args: PathArg, stdin: str = "") -> Output:
        """Run any CLI command in this scope. Pass each argument separately."""
        raise NotImplementedError

    def _call(self, *args: PathArg, stdin: str = "") -> Output:
        # The CLI intercepts bare help tokens anywhere, even in a value.
        if any(_value(arg) in {"-h", "--help"} for arg in args):
            raise ValueError("reserved help token, use help() or run()")
        return self.run(*args, stdin=stdin)

    def help(self, *command: str) -> Output:
        return self.run(*command, "--help")


class Tasktree(_Commands):
    """Open Tasktree. Each call uses the CLI and reads the current saved state.

    Set executable to select a build, home to use separate project storage,
    cwd to set the CLI working directory, and timeout to bound calls in seconds.
    """

    def __init__(
        self,
        executable: PathArg | None = None,
        *,
        home: PathArg | None = None,
        cwd: PathArg | None = None,
        timeout: float | None = None,
    ):
        if executable is None:
            executable = shutil.which("tasktree") or Path.home() / "tasktree"
        self.executable = _value(executable)
        self.home = Path(home).absolute() if home is not None else None
        self.cwd = Path(cwd).absolute() if cwd is not None else None
        self.timeout = timeout

    def run(self, *args: PathArg, stdin: str = "") -> Output:
        """Run a CLI command without a shell or interactive input prompts."""
        env = os.environ.copy()
        if self.home is not None:
            env["HOME"] = str(self.home)
        env["GIT_TERMINAL_PROMPT"] = "0"
        try:
            result = subprocess.run(
                [self.executable, *map(_value, args)],
                cwd=self.cwd,
                env=env,
                input=stdin,
                encoding="utf-8",
                capture_output=True,
                check=False,
                timeout=self.timeout,
            )
        except subprocess.TimeoutExpired:
            raise TasktreeError("Tasktree timed out") from None
        except OSError as exc:
            raise TasktreeError(f"could not start Tasktree: {exc}") from exc
        if result.returncode:
            raise TasktreeError(
                result.stderr.strip() or "Tasktree failed", result.returncode
            )
        return Output(result.stdout)

    def project(self, name: str) -> Project:
        return Project(self, name)

    __getitem__ = project

    def init(
        self,
        name: str,
        title: str | None = None,
        *,
        drive_path: PathArg | None = None,
        sigma_bin: PathArg | None = None,
        sigma_responsible_alias: str | None = None,
    ) -> Project:
        project = self.project(name)
        return project.init(
            title,
            drive_path=drive_path,
            sigma_bin=sigma_bin,
            sigma_responsible_alias=sigma_responsible_alias,
        )

    def list_projects(self) -> list[str]:
        return self.run("list-projects").splitlines()

    def list(self) -> Output:
        return self.run("list")

    def man(self) -> Output:
        return self.run("man")

    def render(self, blueprint: PathArg) -> Output:
        return self._call("render", blueprint)

    def skill_install_codex(
        self, workspace: PathArg | None = None, *, global_install: bool = False
    ) -> Output:
        if global_install and workspace is not None:
            raise ValueError("specify either workspace or global_install")
        return self._call(
            "skill-install-codex",
            *(["--global"] if global_install else _optional(workspace)),
        )

    def webxdc_pack(self, output: PathArg) -> Output:
        return self._call("webxdc-pack", output)

    def bash_completion(self) -> Output:
        return self.run("bash-completion")

    def bash_completion_install(self) -> Output:
        return self.run("bash-completion-install")

    # The unscoped CLI supports a legacy tasktree.json in cwd.
    def tree(self) -> Output:
        return self.run("tree")

    def add(self, title: str, *, subtasks: Iterable[str] = ()) -> Output:
        return self._call(*_add(title, subtasks))

    def new_task(
        self,
        title: str,
        *,
        parent: int | None = None,
        description: str | None = None,
        state: str | None = None,
        priority: str | None = None,
    ) -> int:
        return _saved_id(self._call(*_new(title, parent, description, state, priority)))

    def switch(self, task_id: int) -> Output:
        return self.run("switch", _id(task_id))

    def attach(self, task_id: int, *files: PathArg) -> Output:
        return self._call("attach", _id(task_id), *files)


class _PlanCommands(_Commands):
    def list(self) -> Output:
        return self.run("list")

    def state(self, value: str | None = None) -> Output:
        return self._call("state", *_optional(value))

    def _text(self, *args: str, text: str | None, file: PathArg | None) -> Output:
        if (text is None) == (file is None):
            raise ValueError("supply exactly one of text or file")
        if file is not None:
            return self._call(*args, "--file", file)
        return self._call(*args, "--stdin", stdin=_value(text))

    def note(self, text: str | None = None, *, file: PathArg | None = None) -> Output:
        """Save a note. Use notes() to list existing notes."""
        return self._text("note", text=text, file=file)

    def notes(self) -> Output:
        return self.run("note", "list")

    def view_note(self, note_id: int) -> Output:
        return self.run("note", "view", _id(note_id))

    def update_note(
        self, note_id: int, text: str | None = None, *, file: PathArg | None = None
    ) -> Output:
        return self._text("note", "update", _id(note_id), text=text, file=file)

    def remove_note(self, note_id: int) -> Output:
        return self.run("note", "remove", _id(note_id))


class Project(_PlanCommands):
    """A named project. Index by task ID or iterate over live tasks."""

    def __init__(self, client: Tasktree, name: str):
        if not re.fullmatch(r"[A-Za-z0-9][A-Za-z0-9_-]*", name) or name in _RESERVED:
            raise ValueError("invalid or reserved project ID")
        self.client, self.name = client, name

    def __repr__(self) -> str:
        return f"Project({self.name!r})"

    def run(self, *args: PathArg, stdin: str = "") -> Output:
        return self.client.run(self.name, *args, stdin=stdin)

    def init(
        self,
        title: str | None = None,
        *,
        drive_path: PathArg | None = None,
        sigma_bin: PathArg | None = None,
        sigma_responsible_alias: str | None = None,
    ) -> Project:
        args = ["init", self.name if title is None else title]
        if drive_path is not None:
            args.extend(("-drive-path", _value(drive_path)))
        self._call(*args, *_sigma(sigma_bin, sigma_responsible_alias))
        return self

    def tree(self) -> Output:
        return self.run("tree")

    def details(self) -> Output:
        return self.run("details")

    def snapshot(self) -> dict[str, Any]:
        """Get all live tasks and project metadata in one read, without Sigma settings."""
        return json.loads(self.run("details", "--json"))

    @property
    def progress(self) -> Progress:
        snapshot = self.snapshot()
        return Progress(snapshot["done"], snapshot["total"])

    @property
    def current(self) -> Task:
        return self.task(self.snapshot()["current"])

    def task(self, task_id: int) -> Task:
        return Task(self, task_id)

    __getitem__ = task

    def __iter__(self) -> Iterator[Task]:
        return (self.task(row["id"]) for row in self.snapshot()["tasks"])

    def switch(self, task_id: int) -> Output:
        return self.run("switch", _id(task_id))

    def next(self) -> Output:
        return self.run("next")

    def resume(self) -> Output:
        return self.run("resume")

    def add(self, title: str, *, subtasks: Iterable[str] = ()) -> Output:
        return self._call(*_add(title, subtasks))

    def new_task(
        self,
        title: str,
        *,
        parent: int | None = None,
        description: str | None = None,
        state: str | None = None,
        priority: str | None = None,
    ) -> Task:
        args = _new(title, parent, description, state, priority)
        return self.task(_saved_id(self._call(*args)))

    def description(
        self, text: str | None = None, *, file: PathArg | None = None
    ) -> Output:
        if text is None and file is None:
            return self.run("description")
        if file is None and text == "":
            return self.edit(description="")
        return self._text("description", text=text, file=file)

    def append_description(
        self, text: str | None = None, *, file: PathArg | None = None
    ) -> Output:
        return self._text("description", "append", text=text, file=file)

    def edit(self, *, description: str) -> Output:
        if description in {"--help", "-h"}:
            return self.description(description)
        return self._call("edit", "-description", description)

    def attach(self, *files: PathArg) -> Output:
        """Save project attachment paths. No arguments lists existing paths."""
        # A leading integer is otherwise interpreted as a task ID.
        args = list(map(_value, files))
        if args and re.fullmatch(r"[+-]?[0-9]+", args[0]):
            args[0] = "./" + args[0]
        return self._call("attach", *args)

    def guides(self) -> Output:
        return self.run("guide", "list")

    def guide(self, name: str) -> Output:
        return self._call("guide", name)

    def add_guide(
        self, name: str, text: str | None = None, *, file: PathArg | None = None
    ) -> Output:
        return self._text("guide", "add", name, text=text, file=file)

    def update_guide(
        self, name: str, text: str | None = None, *, file: PathArg | None = None
    ) -> Output:
        return self._text("guide", name, "update", text=text, file=file)

    def delete_guide(self, name: str) -> Output:
        return self._call("guide", name, "delete")

    def notification(self, enabled: bool | None = None) -> Output:
        if enabled is None:
            return self.run("notification")
        if not isinstance(enabled, bool):
            raise TypeError("enabled must be a bool")
        return self.run("notification", "on" if enabled else "off")

    def configure_notification(
        self,
        *,
        sigma_bin: PathArg | None = None,
        sigma_responsible_alias: str | None = None,
    ) -> Output:
        return self._call(
            "notification", "configure", *_sigma(sigma_bin, sigma_responsible_alias)
        )

    def webxdc(self, action: str | None = None) -> Output:
        if action not in (None, "start", "sync", "stop"):
            raise ValueError("expected start, sync or stop")
        return self.run("notification", "webxdc", *_optional(action))

    def git_init(self, url: str | None = None) -> Output:
        return self._call("git", "init", *_optional(url))

    def git_remote(self, url: str | None = None) -> Output:
        return self._call("git", "remote", *_optional(url))

    def git_status(self) -> Output:
        return self.run("git", "status")

    def git_commit(self, message: str | None = None) -> Output:
        return self._call("git", "commit", *_optional(message))

    def git_log(self) -> Output:
        return self.run("git", "log")

    def git_push(self) -> Output:
        return self.run("git", "push")

    def git_fetch(self) -> Output:
        return self.run("git", "fetch")

    def git_pull(self) -> Output:
        return self.run("git", "pull")

    def git_clone(self, url: str) -> Output:
        return self._call("git", "clone", url)


class Task(_PlanCommands):
    """A stable task ID in a named project. Reads are always fresh."""

    def __init__(self, project: Project, task_id: int):
        _id(task_id)
        self.project, self.id = project, task_id

    def __repr__(self) -> str:
        return f"Task({self.project.name!r}, {self.id})"

    def run(self, *args: PathArg, stdin: str = "") -> Output:
        return self.project.run(str(self.id), *args, stdin=stdin)

    @property
    def info(self) -> dict[str, Any]:
        for row in self.project.snapshot()["tasks"]:
            if row["id"] == self.id:
                return row
        raise KeyError(self.id)

    def details(self) -> Output:
        return self.run()

    def switch(self) -> Output:
        return self.project.switch(self.id)

    def new_task(
        self,
        title: str,
        *,
        description: str | None = None,
        state: str | None = None,
        priority: str | None = None,
    ) -> Task:
        args = _new(title, None, description, state, priority)
        return self.project.task(_saved_id(self._call(*args)))

    def priority(self, value: str | None = None) -> Output:
        return self._call("priority", *_optional(value))

    def edit(
        self, *, title: str | None = None, description: str | None = None
    ) -> Output:
        return self._call(
            "edit", *_option("title", title), *_option("description", description)
        )

    def description(self, text: str | None = None) -> Output:
        if text is not None:
            return self.edit(description=text)
        return self.run("description")

    def append_description(self, text: str) -> Output:
        return self._call("description", "append", text)

    def attach(self, *files: PathArg) -> Output:
        return self._call("attach", *files)

    def related(self, *files: PathArg) -> Output:
        return self._call("related", *files)

    def move(self, parent_id: int) -> Output:
        return self.run("move", _id(parent_id))

    def delete(self, *, recursive: bool = False) -> Output:
        if not isinstance(recursive, bool):
            raise TypeError("recursive must be a bool")
        return self.run("delete", *(["--recursive"] if recursive else []))

    def blockers(self, *task_ids: int, clear: bool = False) -> Output:
        """Show blockers, supply a new set of IDs, or explicitly clear them."""
        if not isinstance(clear, bool):
            raise TypeError("clear must be a bool")
        if clear and task_ids:
            raise ValueError("use clear=True without IDs")
        args = ["--clear"] if clear else [_id(i) for i in task_ids]
        return self.run("blockers", *args)

    def objectives(self) -> Output:
        return self.run("objective", "list")

    def add_objective(self, text: str) -> Output:
        return self._call("objective", "add", text)

    def objective(self, objective_id: int, state: str | None = None) -> Output:
        if state == "delete":
            raise ValueError("use delete_objective() to remove an objective")
        return self._call("objective", _id(objective_id), *_optional(state))

    def delete_objective(self, objective_id: int) -> Output:
        return self.run("objective", _id(objective_id), "delete")
