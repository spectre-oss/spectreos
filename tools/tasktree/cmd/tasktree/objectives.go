package main

import (
	"fmt"
	"strconv"
	"strings"
)

type objective struct {
	Text  string `json:"text,omitempty"`
	State string `json:"state,omitempty"`
	Done  bool   `json:"done,omitempty"` // Legacy objective format.
}

const objectiveUsage = "objective [list | add <text> | <id> [<state> | delete]]"

func (item objective) state() string {
	if item.State != "" {
		return item.State
	}
	if item.Done {
		return "done"
	}
	return defaultState
}

func (t task) objectiveList() string {
	var out strings.Builder
	for i, item := range t.Objectives {
		if item.Text != "" {
			fmt.Fprintf(&out, "%d. [%s] %s\n", i+1, item.state(), item.Text)
		}
	}
	return out.String()
}

func (p plan) objective(path string, t *task, args []string) error {
	if len(args) == 0 || (len(args) == 1 && args[0] == "list") {
		if list := t.objectiveList(); list != "" {
			fmt.Print(list)
		} else {
			fmt.Println("No objectives.")
		}
		return nil
	}

	var id int
	if args[0] == "add" {
		text := strings.TrimSpace(strings.Join(args[1:], " "))
		if text == "" {
			return fmt.Errorf("usage: objective add <text>")
		}
		t.Objectives = append(t.Objectives, objective{Text: text, State: defaultState})
		id = len(t.Objectives)
	} else {
		var err error
		id, err = strconv.Atoi(args[0])
		if err != nil {
			return fmt.Errorf("usage: %s", objectiveUsage)
		}
		if id < 1 || id > len(t.Objectives) || t.Objectives[id-1].Text == "" {
			return fmt.Errorf("objective ID %q not found", args[0])
		}
		item := &t.Objectives[id-1]
		if len(args) == 1 {
			printObjective(id, *item)
			return nil
		}
		if len(args) != 2 {
			return fmt.Errorf("usage: objective <id> [<state> | delete]")
		}
		state := strings.TrimSpace(args[1])
		if state == "delete" {
			// Retain the position so remaining IDs stay stable.
			*item = objective{}
		} else {
			if !validState(state) {
				return fmt.Errorf("state must be nonempty and fit on one line")
			}
			item.State = state
			item.Done = false
		}
	}

	if err := p.save(path); err != nil {
		return err
	}
	if item := t.Objectives[id-1]; item.Text != "" {
		printObjective(id, item)
	} else {
		fmt.Printf("Deleted objective %d.\n", id)
	}
	return nil
}

func printObjective(id int, item objective) {
	fmt.Printf("Objective %d: %s\nstate : %s\n", id, item.Text, item.state())
}
