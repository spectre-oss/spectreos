# tasktree

Run `~/tasktree man` for the offline user manual and command reference.

Run `tasktree` at the start of each session to see the plan. The arrow
marks the current task. Run `tasktree switch ID` when changing focus.

Run `make build` with Go 1.26 or newer to build `bin/tasktree`.
Run `make test check-docs` to test the CLI and verify the command reference.
Run `make install` to copy the executable to `~/tasktree`.

The CLI lives in `cmd/tasktree` and the renderer in `internal/commandref`.
Edit [cmd.yml](cmd.yml) and run `make docs` to regenerate [cmd.txt](cmd.txt).
The binary can also render a blueprint directly with `~/tasktree render cmd.yml`.

## Interactive Python

Run `make test-python` and `make install-python` with Python 3.10 or newer.
The install target builds the matching Go CLI in `~/tasktree` and copies
`tasktree.py` to Python's user site. The module uses only the standard
library. To try it from this checkout without installation, run `make build`,
start `PYTHONPATH=python python3` and use `Tasktree("./bin/tasktree")`.

```python
from tasktree import Tasktree

client = Tasktree()
client.list_projects()
p = client.init("demo", "Example project")  # create once
p = client["demo"]                          # reopen by ID
task = p.new_task("Check startup", priority="high")
child = task.new_task("Record a baseline")
child.switch()
child.state("in_progress")
child.note("Repeat with a fresh process.")
p.current.info
p.progress
p.next()
child.state("done")
p.tree()
```

Each operation runs the CLI with separate arguments and reads current
project state. `Tasktree()` tries `tasktree` on PATH, then `~/tasktree`.
Pass `executable=`, `cwd=`, `home=` or `timeout=` to choose a specific build,
working directory, project home or timeout in seconds. Use `help(p)`,
`help(child)` and tab completion to explore the methods.

| Scope | Available operations |
| --- | --- |
| Client | `init`, `project`, `list_projects`, `list`, `man`, `render`, `webxdc_pack`, `skill_install_codex`, `bash_completion`, `bash_completion_install` and working directory plan commands |
| Project | `p[id]`, `current`, `progress`, `snapshot()`, iteration, `tree`, `details`, `switch`, `resume`, `next`, `add`, `new_task`, `guides`, `guide`, `add_guide`, `update_guide`, `delete_guide` |
| Project and task | `list`, `state`, `edit`, `description`, `append_description`, `attach`, `notes`, `note`, `view_note`, `update_note`, `remove_note` |
| Task | `id`, `info`, `details`, `switch`, `new_task`, `priority`, `move`, `delete`, `related`, `blockers`, `objectives`, `objective`, `add_objective`, `delete_objective` |
| Project sharing | `notification`, `configure_notification`, `webxdc`, `git_init`, `git_remote`, `git_status`, `git_commit`, `git_log`, `git_push`, `git_fetch`, `git_pull`, `git_clone` |

Use `p.snapshot()["tasks"]` for one read of all live tasks and `p[2].info`
for a fresh dictionary. Task and note IDs start at 1. `p.new_task()` and
`task.new_task()` return a task handle. Most other commands return printable
text. All three scopes also support `.help(...)` and `.run(..., stdin="...")`,
for example `p[2].run("note", "--stdin", stdin="First line\nSecond line")`.
Catch `TasktreeError` on CLI failure and check its `returncode`.

The CLI's normal sharing and notification settings apply to Python edits.
Keep project data, including snapshots, notes and file paths, private unless
you intend to share it. The tests use temporary projects and local Git remotes.

## Named projects

```bash
~/tasktree pixel4a init "Pixel 4a drivers"
~/tasktree pixel4a add Display --subtask "Identify panel" --subtask "Check backlight"
~/tasktree pixel4a switch 2
~/tasktree list-projects
~/tasktree list
~/tasktree pixel4a
~/tasktree pixel4a switch --help
```

Project IDs start with a letter or digit and can contain letters, digits,
hyphens, and underscores. Built-in command names are reserved. Projects are stored under `~/.local/share/tasktree/projects/` by default.
Use `~/tasktree pixel4a init "Pixel 4a drivers" -drive-path /path/to/data`
to save `pixel4a.json` in a custom directory. Existing local plans still use
`tasktree.json` in their original directory. If a named project is missing, its ID can also open a local plan whose root title
matches exactly. Adding a child keeps its parent selected.

Every command accepts `--help` and `-h`. To enable completion in Bash, run this
command or add it to `~/.bashrc`.

```bash
source <(~/tasktree bash-completion)
```

## Git storage

Use a dedicated empty private Git remote for each plan. Git commands use
the installed Git client and your usual SSH keys or HTTPS credential helper.

```bash
~/tasktree pixel4a git init git@example.org:team/pixel4a-plan.git
~/tasktree pixel4a git push

# On another machine
~/tasktree pixel4a git clone git@example.org:team/pixel4a-plan.git
~/tasktree pixel4a details

# Before subsequent edits
~/tasktree pixel4a git pull
```

Push commits pending plan changes. Pull accepts clean fast-forwards only.
Use `git fetch` to check for remote updates and `git status` for offline
status. History includes guides, notes and paths. Sigma settings and the
contents of referenced files stay local. See `~/tasktree pixel4a git --help`.
