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
