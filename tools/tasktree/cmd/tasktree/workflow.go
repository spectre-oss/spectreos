package main

import (
	"errors"
	"flag"
	"fmt"
	"io"
	"os"
	"sort"
	"strconv"
	"strings"
	"unicode/utf8"
)

var taskActions = map[string]string{
	"priority":    priorityUsage + "\n  Show or change task priority. Defaults to normal.",
	"objective":   objectiveUsage + "\n  List or add objectives. Use the ID to view an objective, set its state, or delete it.",
	"delete":      "delete [--recursive]\n  Delete a task. Use --recursive to delete its descendants too. The root and tasks with outside dependents are protected.",
	"description": "description [<text> | append <text>]\n  Show, replace, or append to the task description.",
	"note":        "note <text> | note --file <path> | note --stdin\n  Save a handoff note from text, a file, or standard input. Use - as shorthand for --stdin.\n  note list lists note IDs. note view <note-id> prints the full note.\n  note update <note-id> <text | --file path | --stdin> replaces its text.\n  note remove <note-id> removes the note without renumbering other notes.",
	"edit":        "edit [-title <title>] [-description <text>]\n  Update the task title or description.",
	"move":        "move <parent-id>\n  Move the task under another parent.",
	"blockers":    "blockers [<task-id> ... | --clear]\n  Show or replace dependencies. Use --clear to remove them.",
}

func (p plan) workflow(path string, args []string) error {
	switch args[0] {
	case "resume":
		if len(args) != 1 {
			return errors.New("usage: resume")
		}
		fmt.Print(p.projectDetails())
		fmt.Print(p.details(p.Current))
		fmt.Println("\nReady tasks and blockers")
		p.next(os.Stdout)
		return nil
	case "next":
		if len(args) != 1 {
			return errors.New("usage: next")
		}
		p.next(os.Stdout)
		return nil
	}
	id, err := p.parseID(args[1])
	if err != nil {
		return err
	}
	t := &p.Tasks[id-1]
	values := args[2:]
	switch args[0] {
	case "priority":
		return p.taskPriority(path, t, values)
	case "objective":
		return p.objective(path, t, values)
	case "task-description":
		return p.description(path, &t.Description, "task", values)
	case "note":
		return p.note(path, fmt.Sprintf("task %d", id), &t.Notes, values)
	case "edit":
		options := flag.NewFlagSet("edit", flag.ContinueOnError)
		options.SetOutput(io.Discard)
		title := options.String("title", t.Title, "Task title")
		description := options.String("description", t.Description, "Task description")
		if err := options.Parse(values); err != nil {
			return err
		}
		if options.NFlag() == 0 || options.NArg() != 0 || strings.TrimSpace(*title) == "" {
			return errors.New("usage: edit [-title <title>] [-description <text>]")
		}
		t.Title = strings.TrimSpace(*title)
		t.Description = *description
	case "delete":
		return p.deleteTask(path, id, values)
	case "move":
		if len(values) != 1 {
			return errors.New("usage: move <parent-id>")
		}
		if id == 1 {
			return errors.New("the root task cannot be moved")
		}
		parent, err := p.parseID(values[0])
		if err != nil {
			return err
		}
		for ancestor := parent; ancestor != 0; ancestor = p.Tasks[ancestor-1].Parent {
			if ancestor == id {
				return errors.New("cannot move a task under itself or its descendants")
			}
		}
		t.Parent = parent
	case "blockers":
		if len(values) == 0 {
			fmt.Print(p.details(id))
			return nil
		}
		var blockers []int
		if len(values) != 1 || values[0] != "--clear" {
			seen := make(map[int]bool)
			for _, value := range values {
				blocker, err := p.parseID(value)
				if err != nil {
					return err
				}
				if p.dependsOn(blocker, id, map[int]bool{}) {
					return errors.New("dependency would create a cycle")
				}
				if !seen[blocker] {
					blockers = append(blockers, blocker)
					seen[blocker] = true
				}
			}
		}
		t.Blockers = blockers
	}
	if err := p.save(path); err != nil {
		return err
	}
	fmt.Print(p.details(id))
	return nil
}

func (p plan) parseID(value string) (int, error) {
	id, err := strconv.Atoi(value)
	if err != nil || !p.hasTask(id) {
		return 0, fmt.Errorf("task ID %q not found", value)
	}
	return id, nil
}

func (p plan) hasTask(id int) bool {
	return id >= 1 && id <= len(p.Tasks) && !p.Tasks[id-1].Deleted
}

func (p plan) dependsOn(from, target int, seen map[int]bool) bool {
	if from == target {
		return true
	}
	if seen[from] {
		return false
	}
	seen[from] = true
	for _, blocker := range p.Tasks[from-1].Blockers {
		if p.dependsOn(blocker, target, seen) {
			return true
		}
	}
	return false
}

func (p plan) next(out io.Writer) {
	var ready []int
	var blocked strings.Builder
	for i, t := range p.Tasks {
		if i == 0 || t.Deleted || t.State == "done" {
			continue
		}
		var pending []string
		for _, blocker := range t.Blockers {
			if p.Tasks[blocker-1].State != "done" {
				pending = append(pending, fmt.Sprintf("%d. %s", blocker, p.Tasks[blocker-1].Title))
			}
		}
		if len(pending) > 0 {
			fmt.Fprintf(&blocked, "Blocked: %d. %s (waiting for %s)%s\n", i+1, t.Title, strings.Join(pending, ", "), t.priorityLabel())
		} else if t.State == "blocked" {
			fmt.Fprintf(&blocked, "Blocked: %d. %s [blocked]%s\n", i+1, t.Title, t.priorityLabel())
		} else {
			ready = append(ready, i)
		}
	}
	sort.SliceStable(ready, func(i, j int) bool {
		return priorityRank(p.Tasks[ready[i]].priority()) > priorityRank(p.Tasks[ready[j]].priority())
	})
	for _, index := range ready {
		t := p.Tasks[index]
		fmt.Fprintf(out, "Ready: %d. %s [%s]%s\n", index+1, t.Title, t.State, t.priorityLabel())
	}
	if len(ready) == 0 && blocked.Len() == 0 {
		fmt.Fprintln(out, "No open tasks.")
	}
	fmt.Fprint(out, blocked.String())
}

func readText(kind string, args []string, stdin io.Reader) (string, error) {
	if len(args) == 0 {
		return "", fmt.Errorf("%s requires text, --file <path>, or --stdin", kind)
	}
	var note string
	switch args[0] {
	case "--file":
		if len(args) != 2 {
			return "", fmt.Errorf("usage: %s --file <path>", kind)
		}
		data, err := os.ReadFile(args[1])
		if err != nil {
			return "", err
		}
		note = string(data)
	case "--stdin", "-":
		if len(args) != 1 {
			return "", fmt.Errorf("usage: %s --stdin", kind)
		}
		data, err := io.ReadAll(stdin)
		if err != nil {
			return "", err
		}
		note = string(data)
	default:
		note = strings.Join(args, " ")
	}
	if !utf8.ValidString(note) || strings.ContainsRune(note, 0) {
		return "", fmt.Errorf("%s requires UTF-8 text without NUL bytes", kind)
	}
	if strings.TrimSpace(note) == "" {
		return "", fmt.Errorf("%s must contain text", kind)
	}
	return note, nil
}

func (p *plan) note(path, scope string, notes *[]string, values []string) error {
	if len(values) == 0 || (len(values) == 1 && values[0] == "list") {
		found := false
		for i, note := range *notes {
			if note == "" {
				continue
			}
			found = true
			fmt.Printf("%d. %s\n", i+1, notePreview(note))
		}
		if !found {
			fmt.Println("No notes.")
		}
		return nil
	}
	switch values[0] {
	case "view", "update", "remove":
		action := values[0]
		if len(values) < 2 || (action != "update" && len(values) != 2) {
			return fmt.Errorf("usage: note %s <note-id>", action)
		}
		noteID, err := strconv.Atoi(values[1])
		if err != nil || noteID < 1 || noteID > len((*notes)) || (*notes)[noteID-1] == "" {
			return fmt.Errorf("note ID %q not found for %s", values[1], scope)
		}
		switch action {
		case "view":
			note := (*notes)[noteID-1]
			fmt.Print(note)
			if !strings.HasSuffix(note, "\n") {
				fmt.Println()
			}
			return nil
		case "update":
			note, err := readText("note", values[2:], os.Stdin)
			if err != nil {
				return err
			}
			(*notes)[noteID-1] = note
		case "remove":
			// Keep the slot so existing note IDs never change or get reused.
			(*notes)[noteID-1] = ""
		}
		if err := p.save(path); err != nil {
			return err
		}
		if action == "remove" {
			fmt.Printf("Removed note %d from %s.\n", noteID, scope)
		} else {
			fmt.Printf("Updated note %d on %s.\n", noteID, scope)
		}
		return nil
	}
	note, err := readText("note", values, os.Stdin)
	if err != nil {
		return err
	}
	(*notes) = append((*notes), note)
	if err := p.save(path); err != nil {
		return err
	}
	fmt.Printf("Saved note %d on %s.\n", len(*notes), scope)
	return nil
}

func notePreview(note string) string {
	line, _, _ := strings.Cut(strings.TrimSpace(note), "\n")
	runes := []rune(line)
	if len(runes) > 80 {
		return string(runes[:80]) + "…"
	}
	return line
}
