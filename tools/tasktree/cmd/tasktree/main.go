package main

import (
	"encoding/json"
	"errors"
	"flag"
	"fmt"
	"io"
	"os"
	"path/filepath"
	"strings"

	"github.com/spectre-oss/spectreos/tools/tasktree/internal/commandref"
)

const usage = "usage: tasktree [tree | init TITLE | add TITLE | new-task -title TITLE [-parent ID] [-description TEXT] [-state STATE] [-priority PRIORITY] | attach ID FILE... | switch ID | render FILE]"
const defaultState = "pending"
const file = "tasktree.json"

type task struct {
	Priority     string      `json:"priority,omitempty"`
	Objectives   []objective `json:"objectives,omitempty"`
	Deleted      bool        `json:"deleted,omitempty"`
	Notes        []string    `json:"notes,omitempty"`
	Blockers     []int       `json:"blockers,omitempty"`
	Parent       int         `json:"parent"`
	Title        string      `json:"title"`
	Description  string      `json:"description,omitempty"`
	State        string      `json:"state,omitempty"`
	Attachments  []string    `json:"attachments,omitempty"`
	RelatedFiles []string    `json:"related_files,omitempty"`
}

// IDs are one-based positions in the append-only task list.
type plan struct {
	Guides             []guide        `json:"guides,omitempty"`
	ProjectState       string         `json:"project_state,omitempty"`
	ProjectDescription string         `json:"project_description,omitempty"`
	ProjectNotes       []string       `json:"project_notes,omitempty"`
	ProjectAttachments []string       `json:"project_attachments,omitempty"`
	Sigma              *sigmaSettings `json:"sigma,omitempty"`
	Current            int            `json:"current"`
	Tasks              []task         `json:"tasks"`
}

func main() {
	if err := dispatch(os.Args[1:]); err != nil {
		fmt.Fprintln(os.Stderr, err)
		os.Exit(1)
	}
}

func run(args []string) error { return runPlan(args, file) }

func runPlan(args []string, path string) error {
	return runPlanWithSigma(args, path, nil)
}

func runPlanWithSigma(args []string, path string, sigma *sigmaSettings) error {
	if len(args) == 0 {
		args = []string{"tree"}
	}
	if args[0] == "--help" || args[0] == "-h" {
		fmt.Println(usage)
		return nil
	}
	if args[0] == "render" {
		if len(args) != 2 {
			return errors.New(usage)
		}
		return commandref.RenderFile(os.Stdout, args[1])
	}
	var p plan
	data, err := os.ReadFile(path)
	if errors.Is(err, os.ErrNotExist) {
		if args[0] != "init" {
			return errors.New("no plan here, run tasktree init TITLE")
		}
	} else if err != nil {
		return err
	} else {
		if args[0] == "init" {
			return errors.New("plan already exists")
		}
		if err = json.Unmarshal(data, &p); err != nil {
			return err
		}
		if err := p.validate(); err != nil {
			return err
		}
	}
	var printID bool
	switch args[0] {
	case "new-task", "new-child":
		parentID := p.Current
		flags := args[1:]
		if args[0] == "new-child" {
			id, err := p.parseID(args[1])
			if err != nil {
				return err
			}
			parentID = id
			flags = args[2:]
		}
		options := flag.NewFlagSet("new-task", flag.ContinueOnError)
		options.SetOutput(io.Discard)
		options.BoolVar(&printID, "print-id", false, "Print only the saved task ID")
		title := options.String("title", "", "Task title")
		if args[0] == "new-task" {
			options.IntVar(&parentID, "parent", parentID, "Parent task ID")
		}
		state := options.String("state", defaultState, "Task state")
		priority := options.String("priority", defaultPriority, "Task priority")
		description := options.String("description", "", "Task description")
		if err := options.Parse(flags); err != nil {
			return err
		}
		if options.NArg() != 0 || strings.TrimSpace(*title) == "" {
			return errors.New("new-task requires -title <title> and accepts no positional arguments")
		}
		if !p.hasTask(parentID) {
			return fmt.Errorf("unknown parent task ID %d", parentID)
		}
		taskState := strings.TrimSpace(*state)
		if !validState(taskState) {
			return errors.New("state must be nonempty and fit on one line")
		}
		taskPriority, err := parsePriority(*priority)
		if err != nil {
			return err
		}
		p.Tasks = append(p.Tasks, task{Parent: parentID, Title: strings.TrimSpace(*title), Description: *description, State: taskState, Priority: taskPriority})
	case "add":
		if err := p.add(args[1:]); err != nil {
			return err
		}
	case "init":
		title := strings.TrimSpace(strings.Join(args[1:], " "))
		if title == "" {
			return errors.New(usage)
		}
		p.Tasks = append(p.Tasks, task{Parent: p.Current, Title: title, State: defaultState})
		p.Current = 1
		p.Sigma = sigma
	case "resume", "next", "note", "edit", "move", "delete", "blockers", "task-description", "objective", "priority":
		return p.workflow(path, args)
	case "guide":
		return p.guideCommand(path, args[1:])
	case "details":
		if len(args) == 2 && args[1] == "--json" {
			return p.writeSnapshot(os.Stdout)
		}
		if len(args) != 1 {
			return errors.New("usage: details [--json]")
		}
		fmt.Print(p.handoff(projectIDFromPath(path)))
		return nil
	case "state", "description", "project-edit":
		return p.updateProjectMetadata(path, args)
	case "project-note":
		return p.note(path, "project", &p.ProjectNotes, args[1:])
	case "project-attach":
		if len(args) > 1 {
			updated, err := addFilePaths(p.ProjectAttachments, args[1:])
			if err != nil {
				return err
			}
			p.ProjectAttachments = updated
			if err := p.save(path); err != nil {
				return err
			}
		}
		if len(p.ProjectAttachments) == 0 {
			fmt.Println("No project attachments.")
		}
		for _, path := range p.ProjectAttachments {
			fmt.Println(path)
		}
		return nil
	case "notification":
		return p.notification(path, args[1:])
	case "task-state":
		id, err := p.parseID(args[1])
		if err != nil {
			return err
		}
		if len(args) == 2 {
			fmt.Printf("state : %s\n", p.Tasks[id-1].State)
			return nil
		}
		state := strings.TrimSpace(args[2])
		if !validState(state) {
			return errors.New("state must be nonempty and fit on one line")
		}
		previous := p.Tasks[id-1].State
		p.Tasks[id-1].State = state
		if err := p.save(path); err != nil {
			return err
		}
		if path != file {
			if p.Sigma != nil && p.Sigma.Webxdc != "" {
				if !p.Sigma.Disabled && previous != state {
					if err := p.publishWebxdc(projectIDFromPath(path), id); err != nil {
						fmt.Fprintln(os.Stderr, "Task state saved, but webxdc notification failed:", err)
					}
				}
			} else {
				p.Sigma.notifyState(p.Tasks[0].Title, id, p.Tasks[id-1].Title, previous, state)
			}
		}
		fmt.Print(p.details(id))
		return nil
	case "subtree":
		id, err := p.parseID(args[1])
		if err != nil {
			return err
		}
		fmt.Print(p.subtree(id))
		return nil
	case "view":
		id, err := p.parseID(args[1])
		if err != nil {
			return err
		}
		fmt.Print(p.details(id))
		return nil
	case "attach", "related":
		if len(args) < 2 || (args[0] == "attach" && len(args) < 3) {
			return errors.New("usage: attach <task-id> <file> [<file> ...]")
		}
		id, err := p.parseID(args[1])
		if err != nil {
			return err
		}
		task := &p.Tasks[id-1]
		paths := &task.Attachments
		if args[0] == "related" {
			paths = &task.RelatedFiles
			if len(args) == 2 {
				if len(*paths) == 0 {
					fmt.Println("No related files.")
				}
				for _, path := range *paths {
					fmt.Println(path)
				}
				return nil
			}
		}
		updated, err := addFilePaths(*paths, args[2:])
		if err != nil {
			return err
		}
		*paths = updated
		if err := p.save(path); err != nil {
			return err
		}
		fmt.Print(p.details(id))
		return nil
	case "switch":
		if len(args) != 2 {
			return errors.New(usage)
		}
		id, err := p.parseID(args[1])
		if err != nil {
			return err
		}
		p.Current = id
	case "tree":
		if len(args) != 1 {
			return errors.New(usage)
		}
	default:
		return errors.New(usage)
	}
	if args[0] != "tree" {
		if err := p.save(path); err != nil {
			return err
		}
		if printID {
			_, err := fmt.Println(len(p.Tasks))
			return err
		}
	}
	fmt.Print(p.projectDetails(), p.tree())
	return nil
}

// Keep local transport settings out of exported project data. IDs refer to
// the original task positions even when a deleted row is omitted.
func (p plan) writeSnapshot(w io.Writer) error {
	type row struct {
		ID int `json:"id"`
		task
	}
	tasks := make([]row, 0, len(p.Tasks))
	for i, t := range p.Tasks {
		if t.Deleted {
			continue
		}
		t.Priority = t.priority()
		tasks = append(tasks, row{i + 1, t})
	}
	done, total := p.progress()
	return json.NewEncoder(w).Encode(map[string]any{
		"current": p.Current, "done": done, "total": total, "tasks": tasks,
		"project_state": p.projectState(), "project_description": p.ProjectDescription,
		"project_notes": p.ProjectNotes, "project_attachments": p.ProjectAttachments,
		"guides": p.Guides,
	})
}

func (p *plan) add(args []string) error {
	titleEnd := len(args)
	for i, arg := range args {
		if arg == "--subtask" {
			titleEnd = i
			break
		}
	}
	title := strings.TrimSpace(strings.Join(args[:titleEnd], " "))
	if title == "" {
		return errors.New("add requires a task title")
	}
	children := args[titleEnd:]
	for i := 0; i < len(children); i += 2 {
		if children[i] != "--subtask" || i+1 == len(children) ||
			children[i+1] == "--subtask" || strings.TrimSpace(children[i+1]) == "" {
			return errors.New("use --subtask <title> for each subtask")
		}
	}
	p.Tasks = append(p.Tasks, task{Parent: p.Current, Title: title, State: defaultState})
	parent := len(p.Tasks)
	for i := 1; i < len(children); i += 2 {
		p.Tasks = append(p.Tasks, task{Parent: parent, Title: strings.TrimSpace(children[i]), State: defaultState})
	}
	return nil
}

func (p plan) save(path string) error {
	data, err := json.MarshalIndent(p, "", "  ")
	if err != nil {
		return err
	}
	tmp, err := os.CreateTemp(filepath.Dir(path), ".tasktree-*")
	if err != nil {
		return err
	}
	defer os.Remove(tmp.Name())
	_, err = tmp.Write(append(data, '\n'))
	closeErr := tmp.Close()
	if err != nil {
		return err
	}
	if closeErr != nil {
		return closeErr
	}
	return os.Rename(tmp.Name(), path)
}

func (p plan) tree() string { return p.subtree(1) }

func (p plan) subtree(root int) string { return p.renderTree(root, true) }

func (p plan) renderTree(root int, includeRoot bool) string {
	children := make([][]int, len(p.Tasks)+1)
	for i, t := range p.Tasks {
		if !t.Deleted {
			children[t.Parent] = append(children[t.Parent], i+1)
		}
	}
	var out strings.Builder
	var visit func(int, string)
	visit = func(id int, indent string) {
		marker := " "
		if id == p.Current {
			marker = ">"
		}
		title := p.Tasks[id-1].Title
		if state := p.Tasks[id-1].State; state != "" {
			title += " [" + state + "]"
		}
		fmt.Fprintf(&out, "%s %s%d. %s\n", marker, indent, id, title+p.Tasks[id-1].priorityLabel())
		if description := p.Tasks[id-1].Description; description != "" {
			for _, line := range strings.Split(description, "\n") {
				fmt.Fprintf(&out, "  %s  %s\n", indent, line)
			}
		}
		task := p.Tasks[id-1]
		for i := len(task.Notes) - 1; i >= 0; i-- {
			if task.Notes[i] != "" {
				fmt.Fprintf(&out, "  %s  Latest note %d: %s\n", indent, i+1, notePreview(task.Notes[i]))
				break
			}
		}
		for _, dependency := range task.Blockers {
			blocker := p.Tasks[dependency-1]
			label := "Blocked by"
			if blocker.State == "done" {
				label = "Dependency satisfied"
			}
			fmt.Fprintf(&out, "  %s  %s: %d. %s [%s]\n", indent, label, dependency, blocker.Title, blocker.State)
		}
		for _, attachment := range p.Tasks[id-1].Attachments {
			fmt.Fprintf(&out, "  %s  Attachment: %s\n", indent, attachment)
		}
		for _, related := range p.Tasks[id-1].RelatedFiles {
			fmt.Fprintf(&out, "  %s  Related file: %s\n", indent, related)
		}
		for _, child := range children[id] {
			visit(child, indent+"  ")
		}
	}
	if includeRoot {
		visit(root, "")
	} else {
		for _, child := range children[root] {
			visit(child, "")
		}
	}
	return out.String()
}

func (p plan) taskSummary(id int) string {
	task := p.Tasks[id-1]
	var out strings.Builder
	fmt.Fprintf(&out, "Task %d: %s\n", id, task.Title)
	if task.Parent > 0 {
		fmt.Fprintf(&out, "Parent: %d. %s\n", task.Parent, p.Tasks[task.Parent-1].Title)
	}
	if task.State != "" {
		fmt.Fprintf(&out, "State: %s\n", task.State)
	}
	fmt.Fprintf(&out, "Priority: %s\n", task.priority())
	if task.Description != "" {
		fmt.Fprintf(&out, "\n%s\n", task.Description)
	}
	if objectives := task.objectiveList(); objectives != "" {
		fmt.Fprintf(&out, "\nObjectives\n%s", objectives)
	}
	for i := len(task.Notes) - 1; i >= 0; i-- {
		if task.Notes[i] != "" {
			fmt.Fprintf(&out, "\nLatest note %d: %s\n", i+1, task.Notes[i])
			break
		}
	}
	for _, blocker := range task.Blockers {
		dependency := p.Tasks[blocker-1]
		fmt.Fprintf(&out, "Dependency: %d. %s [%s]\n", blocker, dependency.Title, dependency.State)
	}
	for _, attachment := range task.Attachments {
		fmt.Fprintf(&out, "Attachment: %s\n", attachment)
	}
	for _, related := range task.RelatedFiles {
		fmt.Fprintf(&out, "Related file: %s\n", related)
	}
	return out.String()
}
func (p plan) details(id int) string {
	var out strings.Builder
	out.WriteString(p.taskSummary(id))
	if subtree := p.renderTree(id, false); subtree != "" {
		fmt.Fprintf(&out, "\nSubtasks\n%s", subtree)
	}
	return out.String()
}

func validState(state string) bool { return state != "" && !strings.ContainsAny(state, "\r\n") }

func (p plan) projectDetails() string { return p.projectSummary(false) }
func (p plan) projectSummary(full bool) string {
	var out strings.Builder
	fmt.Fprintf(&out, "Project state: %s\n", p.projectState())
	done, total := p.progress()
	fmt.Fprintf(&out, "Progress: %d/%d tasks done\n", done, total)
	if p.ProjectDescription != "" {
		description := strings.TrimRight(p.ProjectDescription, "\r\n")
		if strings.Contains(description, "\n") {
			fmt.Fprintf(&out, "\nProject description\n%s\n\n", description)
		} else {
			fmt.Fprintf(&out, "Project description: %s\n", description)
		}
	}
	for i := len(p.ProjectNotes) - 1; i >= 0; i-- {
		if p.ProjectNotes[i] != "" {
			fmt.Fprintf(&out, "Latest project note %d: %s\n", i+1, p.ProjectNotes[i])
			break
		}
	}
	if !full && len(p.Guides) > 0 {
		fmt.Fprintln(&out, "Project guides (run details for full text):")
		for _, g := range p.Guides {
			fmt.Fprintf(&out, "  - %s\n", g.Name)
		}
	}
	for _, path := range p.ProjectAttachments {
		fmt.Fprintf(&out, "Project attachment: %s\n", path)
	}
	if out.Len() > 0 {
		out.WriteByte('\n')
	}
	return out.String()
}

func (p plan) progress() (done, total int) {
	for _, task := range p.Tasks[1:] {
		if task.Deleted {
			continue
		}
		total++
		if task.State == "done" {
			done++
		}
	}
	return done, total
}

func (p *plan) validate() error {
	if !p.hasTask(p.Current) {
		return errors.New("invalid current task")
	}
	for i, t := range p.Tasks {
		if t.Deleted {
			if i == 0 {
				return errors.New("root task is deleted")
			}
			continue
		}
		if strings.TrimSpace(t.State) == "" {
			p.Tasks[i].State = defaultState
		}
		if (i == 0 && t.Parent != 0) || (i > 0 && !p.hasTask(t.Parent)) || strings.TrimSpace(t.Title) == "" {
			return fmt.Errorf("invalid task %d", i+1)
		}
	}
	for i, t := range p.Tasks {
		if t.Deleted {
			continue
		}
		for range p.Tasks {
			if t.Parent == 0 {
				break
			}
			t = p.Tasks[t.Parent-1]
		}
		if t.Parent != 0 {
			return fmt.Errorf("parent cycle at task %d", i+1)
		}
		for _, blocker := range p.Tasks[i].Blockers {
			if !p.hasTask(blocker) {
				return fmt.Errorf("invalid blocker on task %d", i+1)
			}
		}
	}
	return nil
}
