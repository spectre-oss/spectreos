package main

import (
	"fmt"
	"os"
	"strings"
	"unicode"
)

type guide struct {
	Name string `json:"name"`
	Text string `json:"text"`
}

const guideHelp = `guide [list]
  guide add "<name>" <text | --file path | --stdin>
  guide "<name>" [update <text | --file path | --stdin> | delete]
  Names are unique within the project, ignoring case. Quote names with spaces.
  Files are imported once. Guide text is included in shared webxdc snapshots.`

func (p *plan) guideCommand(path string, args []string) error {
	if len(args) == 0 || len(args) == 1 && args[0] == "list" {
		if len(p.Guides) == 0 {
			fmt.Println("No guides. Use guide add \"Name\" --file PATH.")
		}
		for _, g := range p.Guides {
			fmt.Println(g.Name)
		}
		return nil
	}
	add := args[0] == "add"
	if add {
		args = args[1:]
	}
	if len(args) == 0 {
		return fmt.Errorf("usage: %s", guideHelp)
	}
	name := strings.TrimSpace(args[0])
	if name == "" || strings.IndexFunc(name, unicode.IsControl) >= 0 || strings.HasPrefix(name, "-") || strings.EqualFold(name, "list") || strings.EqualFold(name, "add") {
		return fmt.Errorf("provide a single-line guide name without a leading dash, other than add or list")
	}
	index := -1
	for i, g := range p.Guides {
		if strings.EqualFold(name, g.Name) {
			index = i
			break
		}
	}
	if add {
		if index >= 0 {
			return fmt.Errorf("guide %q already exists, use guide %q update", name, name)
		}
		body, err := readText("guide", args[1:], os.Stdin)
		if err != nil {
			return err
		}
		p.Guides = append(p.Guides, guide{Name: name, Text: body})
	} else {
		if index < 0 {
			return fmt.Errorf("guide %q not found, use guide list", name)
		}
		name = p.Guides[index].Name
		switch {
		case len(args) == 1:
			fmt.Print(p.Guides[index].Text)
			if !strings.HasSuffix(p.Guides[index].Text, "\n") {
				fmt.Println()
			}
			return nil
		case len(args) == 2 && args[1] == "delete":
			p.Guides = append(p.Guides[:index], p.Guides[index+1:]...)
		case args[1] == "update":
			body, err := readText("guide", args[2:], os.Stdin)
			if err != nil {
				return err
			}
			p.Guides[index].Text = body
		default:
			return fmt.Errorf("usage: %s", guideHelp)
		}
	}
	if err := p.save(path); err != nil {
		return err
	}
	if !add && args[1] == "delete" {
		fmt.Printf("Deleted guide %q.\n", name)
	} else {
		fmt.Printf("Saved guide %q.\n", name)
	}
	return nil
}

func (p plan) handoff(project string) string {
	var out strings.Builder
	fmt.Fprintf(&out, "Project: %s", project)
	if title := p.Tasks[0].Title; title != project {
		fmt.Fprintf(&out, " (%s)", title)
	}
	out.WriteByte('\n')
	out.WriteString(p.projectSummary(true))
	fmt.Fprintf(&out, "Selected task\n%s", p.taskSummary(p.Current))
	fmt.Fprintln(&out, "\nReady tasks and blockers")
	p.next(&out)
	fmt.Fprintln(&out, "\nProject guides")
	if len(p.Guides) == 0 {
		fmt.Fprintf(&out, "No guides. Use tasktree %s guide add \"Name\" --file PATH\n", project)
	}
	for _, g := range p.Guides {
		fmt.Fprintf(&out, "\nGuide: %s\n%s\n", g.Name, strings.TrimRight(g.Text, "\r\n"))
	}
	printed := 0
	for i := len(p.ProjectNotes) - 1; i >= 0; i-- {
		if p.ProjectNotes[i] == "" {
			continue
		}
		printed++
		if printed == 1 {
			continue
		}
		if printed == 2 {
			fmt.Fprintln(&out, "\nEarlier project notes")
		}
		fmt.Fprintf(&out, "Project note %d: %s\n", i+1, strings.TrimRight(p.ProjectNotes[i], "\r\n"))
	}
	return out.String()
}
