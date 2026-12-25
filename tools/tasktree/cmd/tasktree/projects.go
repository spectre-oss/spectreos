package main

import (
	"encoding/json"
	"fmt"
	"os"
	"path/filepath"
	"regexp"
	"strconv"
	"strings"
)

var projectID = regexp.MustCompile(`^[A-Za-z0-9][A-Za-z0-9_-]*$`)

var commandHelp = map[string]string{
	"git":                     gitHelp,
	"guide":                   guideHelp,
	"details":                 "details [--json]\n  Read the project handoff. Use --json for project data and live tasks with stable IDs, excluding notification settings.",
	"webxdc-pack":             "webxdc-pack <output.xdc>\n  Export the bundled Tasktree webxdc.",
	"state":                   "state [<state>]\n  Show or change the project state. The default is pending.",
	"description":             "description [append] [<text> | --file path | --stdin]\n  Show, replace, or append to the project description. Use an empty string to clear it.",
	"edit":                    "edit -description <text>\n  Replace the project description.",
	"note":                    taskActions["note"],
	"notification":            "notification [on | off | true | false]\n  Show or change whether the project sends Sigma notifications.\n  notification configure [--sigma-bin <path>] [--sigma-responsible-alias <alias>]\n  Show or update the Sigma executable and recipient.\n  notification webxdc [start | sync | stop]\n  Share the viewer and publish durable Sigma updates.",
	"skill-install-codex":     "skill-install-codex [<workspace-path> | --global]\n  Install the Tasktree workflow skill for Codex. Defaults to the current workspace.",
	"man":                     "man\n  Read the full Tasktree manual and command reference.",
	"resume":                  "resume\n  Show the selected task, its latest note, and ready or blocked work.",
	"next":                    "next\n  List open tasks and their unfinished dependencies.",
	"bash-completion-install": "bash-completion-install\n  Enable Tasktree completion in future Bash sessions.",
	"attach":                  "attach <task-id> <file> [<file> ...]\n  Save attachment paths on a task. With a project and no task ID, add or list project attachments.",
	"new-task":                "new-task -title <title> [-parent <task-id>] [-description <text>] [-state <state>] [-priority <priority>] [-print-id]\n  Create a task. Defaults are the selected parent, an empty description, pending state, and normal priority. Use -print-id for just the saved ID.",
	"list":                    "list\n  Show all saved task trees, or the selected project tree.",
	"init":                    "init <title> [-drive-path <directory>] [--sigma-bin <path> --sigma-responsible-alias <alias>]\n  Create a plan. The optional Sigma pair enables notifications for task state changes.",
	"tree":                    "tree\n  Show the task tree and its selected task.",
	"add":                     "add <title> [--subtask <title>]...\n  Add a child under the selected task. Repeat --subtask to give the new task children.",
	"switch":                  "switch <id>\n  Select a task by its numeric ID.",
	"list-projects":           "list-projects\n  List saved project IDs.",
	"render":                  "render <blueprint.yml>\n  Render a command reference to standard output.",
	"bash-completion":         "bash-completion\n  Print Bash completion code. Load with source <(~/tasktree bash-completion).",
}

func wantsHelp(args []string) bool {
	for _, arg := range args {
		if arg == "--help" || arg == "-h" {
			return true
		}
	}
	return false
}

func dispatch(args []string) error {
	if len(args) == 0 {
		fmt.Println("Tasktree manual: ~/tasktree man")
		return dispatch([]string{"list"})
	}
	if wantsHelp(args[:1]) {
		fmt.Println("Usage: tasktree PROJECT-ID [init | tree | list | add | new-task | attach | switch | git | details | guide | resume | next | notification | note | state | description | edit]\n       tasktree [list | list-projects | man | skill-install-codex | webxdc-pack | render | bash-completion | bash-completion-install]\nProject IDs use letters, digits, hyphens, and underscores and start with a letter or digit.\nUse --help after any command for details. Run tasktree man for the full manual.")
		return nil
	}
	name := args[0]
	if help, ok := commandHelp[name]; ok && wantsHelp(args[1:]) {
		fmt.Println("Usage: tasktree " + help)
		return nil
	}
	switch name {
	case "webxdc-pack":
		if len(args) != 2 {
			return fmt.Errorf("usage: tasktree webxdc-pack <output.xdc>")
		}
		return exportWebxdc(args[1])
	case "skill-install-codex":
		return installCodexSkill(args[1:])
	case "man":
		if len(args) != 1 {
			return fmt.Errorf("usage: tasktree man")
		}
		return printManual()
	case "bash-completion-install":
		if len(args) != 1 {
			return fmt.Errorf("usage: tasktree bash-completion-install")
		}
		return installCompletion()
	case "bash-completion":
		if len(args) != 1 {
			return fmt.Errorf("usage: tasktree bash-completion")
		}
		_, err := fmt.Printf("%s", completion)
		return err
	case "init":
		if len(args) < 2 {
			return fmt.Errorf("usage: tasktree init <project-id> [-drive-path <directory>]")
		}
		if _, reserved := commandHelp[args[1]]; reserved || !projectID.MatchString(args[1]) {
			return fmt.Errorf("init requires a project ID without spaces. Use tasktree PROJECT-ID init <title> for a separate title")
		}
		return dispatch(append([]string{args[1], "init", args[1]}, args[2:]...))
	case "render", "tree", "add", "new-task", "attach", "switch":
		return run(args)
	}
	if name != "list-projects" && !projectID.MatchString(name) {
		return fmt.Errorf("invalid project ID %q: use letters, digits, hyphens, and underscores", name)
	}
	if (name == "list-projects" || name == "list") && len(args) != 1 {
		return fmt.Errorf("usage: tasktree %s", name)
	}
	home, err := os.UserHomeDir()
	if err != nil {
		return err
	}
	dir := filepath.Join(home, ".local", "share", "tasktree", "projects")
	legacy := filepath.Join(home, ".tasktree", "projects")
	if name == "list" {
		if _, err := os.Stat(file); err == nil {
			fmt.Printf("Local plan (%s)\n", file)
			if err := run([]string{"tree"}); err != nil {
				return err
			}
		} else if !os.IsNotExist(err) {
			return err
		}
	}
	if name == "list-projects" || name == "list" {
		seen := make(map[string]bool)
		for _, storage := range []string{dir, legacy} {
			entries, err := os.ReadDir(storage)
			if os.IsNotExist(err) {
				continue
			}
			if err != nil {
				return err
			}
			for _, entry := range entries {
				id := strings.TrimSuffix(entry.Name(), ".json")
				if seen[id] || id == entry.Name() || !projectID.MatchString(id) ||
					(!entry.Type().IsRegular() && entry.Type() != os.ModeSymlink) {
					continue
				}
				seen[id] = true
				fmt.Println(id)
				if name == "list" {
					if err := runPlan([]string{"tree"}, filepath.Join(storage, entry.Name())); err != nil {
						return fmt.Errorf("%s: %w", id, err)
					}
				}
			}
		}
		return nil
	}
	sub := args[1:]
	if len(sub) == 0 {
		sub = []string{"tree"}
	}
	if wantsHelp(sub[:1]) {
		printProjectHelp(name)
		return nil
	}
	switch sub[0] {
	case "init", "tree", "list", "add", "new-task", "attach", "switch", "git", "guide", "details", "resume", "next", "notification", "note", "state", "description", "edit":
		if wantsHelp(sub[1:]) {
			if sub[0] == "attach" {
				fmt.Printf("Usage: tasktree %s attach [<file> ...]\n  Add or list project attachments.\n", name)
			} else {
				fmt.Println("Usage: tasktree " + name + " " + commandHelp[sub[0]])
			}
			return nil
		}
		switch sub[0] {
		case "edit":
			sub = append([]string{"project-edit"}, sub[1:]...)
		case "note":
			sub = append([]string{"project-note"}, sub[1:]...)
		case "attach":
			// Preserve the older project-first attachment syntax with a numeric task ID.
			if len(sub) < 2 {
				sub = []string{"project-attach"}
			} else if _, err := strconv.Atoi(sub[1]); err != nil {
				sub = append([]string{"project-attach"}, sub[1:]...)
			}
		}
	default:
		if _, err := strconv.Atoi(sub[0]); err != nil {
			return fmt.Errorf("unknown project command %q", sub[0])
		}
		id := sub[0]
		switch {
		case len(sub) > 1 && sub[1] == "list":
			if wantsHelp(sub[2:]) {
				fmt.Printf("Usage: tasktree %s %s list\n  Show this task and all its descendants.\n", name, id)
				return nil
			}
			if len(sub) != 2 {
				return fmt.Errorf("usage: tasktree %s %s list", name, id)
			}
			sub = []string{"subtree", id}
		case len(sub) > 1 && taskActions[sub[1]] != "":
			if wantsHelp(sub[2:]) {
				fmt.Printf("Usage: tasktree %s %s %s\n", name, id, taskActions[sub[1]])
				return nil
			}
			action := sub[1]
			if action == "description" {
				action = "task-description"
			}
			sub = append([]string{action, id}, sub[2:]...)
		case len(sub) > 1 && sub[1] == "new-task":
			if wantsHelp(sub[2:]) {
				fmt.Printf("Usage: tasktree %s %s new-task -title <title> [-description <text>] [-state <state>] [-priority <priority>] [-print-id]\n  Create a child of task %s. State defaults to pending and priority to normal. Use -print-id for just the saved ID.\n", name, id, id)
				return nil
			}
			sub = append([]string{"new-child", id}, sub[2:]...)
		case len(sub) > 1 && sub[1] == "state":
			if wantsHelp(sub[2:]) {
				fmt.Printf("Usage: tasktree %s %s state [<state>]\n  Print the current state as state : <value>, or save a new one.\n", name, id)
				return nil
			}
			if len(sub) > 3 {
				return fmt.Errorf("usage: tasktree %s %s state [<state>]", name, id)
			}
			sub = append([]string{"task-state", id}, sub[2:]...)
		case len(sub) > 1 && (sub[1] == "attach" || sub[1] == "related"):
			action := sub[1]
			if wantsHelp(sub[2:]) {
				if action == "related" {
					fmt.Printf("Usage: tasktree %s %s related [<file> ...]\n  Track file paths separately from attachments. Omit paths to list them.\n", name, id)
				} else {
					fmt.Printf("Usage: tasktree %s %s attach <file> [<file> ...]\n  Save one or more attachment paths and show the task details.\n", name, id)
				}
				return nil
			}
			if action == "attach" && len(sub) < 3 {
				return fmt.Errorf("usage: tasktree %s %s attach <file> [<file> ...]", name, id)
			}
			sub = append([]string{action, id}, sub[2:]...)
		case wantsHelp(sub[1:]):
			fmt.Printf(`Task %s in project %s

Usage:
  tasktree %[2]s %[1]s                 Show details, attachments, and the subtask tree.
  tasktree %[2]s %[1]s new-task -title <title> [-description <text>] [-state <state>] [-priority <priority>] [-print-id]
                                     Create a child of this task.
  tasktree %[2]s %[1]s list            Show this task and all its descendants.
  tasktree %[2]s %[1]s note <text> | --file <path> | --stdin
                                     Save a handoff note.
  tasktree %[2]s %[1]s note list       List note IDs and previews.
  tasktree %[2]s %[1]s note view <note-id>
                                     Print the full note.
  tasktree %[2]s %[1]s note update <note-id> <text | --file path | --stdin>
                                     Replace the note text.
  tasktree %[2]s %[1]s note remove <note-id>
                                     Remove a note.
  tasktree %[2]s %[1]s description [<text> | append <text>]
                                     Show, replace, or append to the description.
  tasktree %[2]s %[1]s edit [-title <title>] [-description <text>]
  tasktree %[2]s %[1]s priority [low | normal | high | urgent]
                                     Show or set task priority.
  tasktree %[2]s %[1]s objective [list | add <text> | <id> [<state> | delete]]
                                     Manage the task objectives checklist.
  tasktree %[2]s %[1]s move <parent-id>
  tasktree %[2]s %[1]s delete [--recursive]
  tasktree %[2]s %[1]s blockers [<task-id> ... | --clear]
  tasktree %[2]s %[1]s state [<state>]   Print the current state as state : <value>, or save a new one.
  tasktree %[2]s %[1]s attach <file> [<file> ...]
                                     Add attachment paths.
  tasktree %[2]s %[1]s related [<file> ...]
                                     Add or list related file paths.

Options:
  -h, --help    Show this help. Run tasktree man for the full manual.

Example:
  tasktree %[2]s %[1]s attach "./boot_log.txt"
`, id, name)
			return nil
		case len(sub) == 1:
			sub = []string{"view", id}
		default:
			return fmt.Errorf("usage: tasktree %s <task-id> [attach <file> ... | related [<file> ...] | state [<state>] | new-task -title <title>]", name)
		}
	}
	path := filepath.Join(dir, name+".json")
	if sub[0] == "git" && len(sub) > 1 && sub[1] == "clone" {
		if len(sub) != 3 {
			return fmt.Errorf("usage: git clone <url>")
		}
		return cloneProject(dir, legacy, name, sub[2])
	}
	if sub[0] == "init" {
		return initProject(path, filepath.Join(legacy, name+".json"), sub[1:])
	}
	if _, err := os.Lstat(path); os.IsNotExist(err) {
		old := filepath.Join(legacy, name+".json")
		if _, err := os.Stat(old); err == nil {
			path = old
		} else if !os.IsNotExist(err) {
			return err
		}
	}
	if resolved, err := filepath.EvalSymlinks(path); err == nil {
		path = resolved
	} else if !os.IsNotExist(err) {
		return err
	}
	{
		if _, err := os.Stat(path); os.IsNotExist(err) {
			data, readErr := os.ReadFile(file)
			var local plan
			if readErr == nil && json.Unmarshal(data, &local) == nil &&
				len(local.Tasks) > 0 && local.Tasks[0].Title == name {
				path = file
			} else {
				return fmt.Errorf("project %q not found. Run tasktree list to see saved plans, or tasktree %s init <title> to create it", name, name)
			}
		} else if err != nil {
			return err
		}
	}
	if sub[0] == "git" {
		return gitProject(gitStorage(dir, name), path, sub[1:])
	}
	if sub[0] == "list" {
		return runPlan([]string{"tree"}, path)
	}
	return runPlan(sub, path)
}

func printProjectHelp(id string) {
	fmt.Printf(`Tasktree project %s

Usage:
  tasktree %s [command] [options]
  tasktree %[2]s <task-id> [attach <file> ... | related [<file> ...] | state [<state>] | new-task -title <title>]

Commands:
  init <title> [-drive-path <directory>] [--sigma-bin <path> --sigma-responsible-alias <alias>]
                                              Create a project with optional Sigma state notifications.
  <task-id>                                 Show task details without changing selection.
  tree, list                                 Show the full tree. > marks the selected task.
  add <title> [--subtask <title>]...          Add a child and optionally give it subtasks.
  new-task -title <title> [-parent <task-id>] [-description <text>] [-state <state>] [-priority <priority>] [-print-id]
                                             Add a child. Only the title is required.
  <task-id> priority                        Show or set task priority.
  <task-id> objective                       Manage the task objectives checklist.
  <task-id> delete [--recursive]           Delete a task or an explicit branch.
  <task-id> list                            Show the task and all its descendants.
  <task-id> new-task -title <title>          Create a child of the given task.
  <task-id> state [<state>]                    Show or change the task state.
  <task-id> attach <file> [<file> ...]       Add attachment paths.
  <task-id> related [<file> ...]             Add or list related file paths.
  note [list | view <id> | update <id> | remove <id> | <text>]
                                              Manage project notes.
  attach [<file> ...]                        Add or list project attachments.
  state [<state>]                            Show or change the project state.
  description [append] [<text> | --file path | --stdin]  Show, replace, or append to the project description.
  edit -description <text>                   Replace the project description.
  notification [on | off | true | false]     Show or change Sigma notifications.
  notification configure [--sigma-bin <path>] [--sigma-responsible-alias <alias>]
                                              Show or update the Sigma configuration.
  notification webxdc [start | sync | stop]  Share and update the phone-friendly project viewer.
  git [status | init | remote | commit | log | push | fetch | pull | clone]
                                             Manage Git storage. Use git --help for syntax.
  details [--json]                           Read the full handoff or a structured snapshot.
  guide [list]                               List guides. Use guide --help to add, read, update or delete.
  resume                                     Show the selected task and latest handoff.
  next                                       Show ready and blocked work.
  switch <task-id>                           Select a task by its numeric ID.

Running without a command shows the tree. The add command uses the selected task as parent.
Use -print-id on new-task for only the new ID once saved.
For new-task, the parent defaults to the selected task, the description
is empty by default, and the state defaults to pending. The selection is saved between sessions.

Options:
  -h, --help    Show this help. Use <command> --help for command details.

Storage:
  Projects default to ~/.local/share/tasktree/projects/.
  Use init -drive-path to store a project in another directory.
  A local tasktree.json can also be opened by its exact root title.

Examples:
  tasktree %[2]s list
  tasktree %[2]s new-task -title "Display driver" -parent 1 -description "Identify the panel" -state in_progress
  tasktree %[2]s add "Bring-up" --subtask "Capture boot logs"
  tasktree %[2]s switch 2

Run tasktree list-projects to see named project IDs.
Run tasktree man for the full manual.
`, id, id)
}
