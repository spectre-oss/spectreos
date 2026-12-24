package main

import (
	"fmt"
	"os"
	"strings"
)

func (p plan) projectState() string {
	if p.ProjectState == "" {
		return defaultState
	}
	return p.ProjectState
}

func (p *plan) updateProjectMetadata(path string, args []string) error {
	switch args[0] {
	case "state":
		if len(args) > 2 {
			return fmt.Errorf("usage: state [<state>]")
		}
		if len(args) == 2 {
			state := strings.TrimSpace(args[1])
			if !validState(state) {
				return fmt.Errorf("state must be nonempty and fit on one line")
			}
			p.ProjectState = state
			if err := p.save(path); err != nil {
				return err
			}
		}
		fmt.Printf("state : %s\n", p.projectState())
	case "description", "project-edit":
		if args[0] == "project-edit" {
			if len(args) != 3 || args[1] != "-description" {
				return fmt.Errorf("usage: edit -description <text>")
			}
			p.ProjectDescription = args[2]
			if err := p.save(path); err != nil {
				return err
			}
			return p.description(path, &p.ProjectDescription, "project", nil)
		}
		return p.description(path, &p.ProjectDescription, "project", args[1:])
	}
	return nil
}

func (p *plan) description(path string, value *string, scope string, args []string) error {
	if len(args) > 0 {
		appendMode := args[0] == "append"
		if appendMode {
			args = args[1:]
		}
		var body string
		switch {
		case scope == "project" && len(args) > 0 && (args[0] == "--file" || args[0] == "--stdin"):
			var err error
			body, err = readText("description", args, os.Stdin)
			if err != nil {
				return err
			}
		case appendMode:
			body = strings.Join(args, " ")
			if strings.TrimSpace(body) == "" {
				return fmt.Errorf("usage: description append <text>")
			}
		case len(args) == 1:
			body = args[0]
		default:
			return fmt.Errorf("usage: description [<text> | append <text>]")
		}
		if appendMode {
			if *value != "" && !strings.HasSuffix(*value, "\n") && !strings.HasPrefix(body, "\n") {
				*value += "\n"
			}
			*value += body
		} else {
			*value = body
		}
		if err := p.save(path); err != nil {
			return err
		}
	}
	if *value == "" {
		fmt.Printf("No %s description.\n", scope)
	} else {
		fmt.Println(*value)
	}
	return nil
}
