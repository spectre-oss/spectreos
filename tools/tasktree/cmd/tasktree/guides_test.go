package main

import (
	"encoding/json"
	"os"
	"strings"
	"testing"
)

func TestGuideHandoff(t *testing.T) {
	t.Chdir(t.TempDir())
	if err := os.WriteFile("source.md", []byte("Build\nTest\n"), 0600); err != nil {
		t.Fatal(err)
	}
	for _, args := range [][]string{
		{"init", "Example"}, {"guide", "add", "Development guide", "--file", "source.md"},
		{"guide", "add", "Naming", "first"}, {"guide", "naming", "update", "snake_case"},
		{"description", "--file", "source.md"}, {"description", "append", "Next step"},
		{"project-note", "earlier"}, {"project-note", "removed"}, {"project-note", "latest"},
		{"project-note", "remove", "2"}, {"guide", "Naming"}, {"details"},
	} {
		if err := run(args); err != nil {
			t.Fatalf("%v: %v", args, err)
		}
	}
	if err := os.Remove("source.md"); err != nil {
		t.Fatal(err)
	}
	for _, args := range [][]string{
		{"add", " Naming ", "duplicate"}, {"add", " ", "text"}, {"add", "bad\nname", "body"},
		{"add", "empty", " "}, {"missing", "delete"}, {"Naming", "update", "--file", "source.md"},
		{"Naming", "delete", "oops"}, {"Naming", "update"},
	} {
		if run(append([]string{"guide"}, args...)) == nil {
			t.Fatalf("accepted %v", args)
		}
	}
	read := func() plan {
		data, err := os.ReadFile(file)
		if err != nil {
			t.Fatal(err)
		}
		var p plan
		if err = json.Unmarshal(data, &p); err != nil {
			t.Fatal(err)
		}
		return p
	}
	p := read()
	out := p.handoff("example")
	for _, want := range []string{"Build\nTest\nNext step", "Guide: Development guide\nBuild\nTest", "Guide: Naming\nsnake_case", "Project note 1: earlier", "latest", "Selected task", "No open tasks."} {
		if !strings.Contains(out, want) {
			t.Fatalf("missing %q in %s", want, out)
		}
	}
	if strings.Contains(out, "removed") || strings.Count(out, "latest") != 1 || strings.Contains(p.projectDetails(), "snake_case") {
		t.Fatal(out)
	}
	if err := run([]string{"guide", "Naming", "delete"}); err != nil {
		t.Fatal(err)
	}
	if len(read().Guides) != 1 {
		t.Fatal("delete failed")
	}
}

func TestGuideStdin(t *testing.T) {
	text, err := readText("guide", []string{"--stdin"}, strings.NewReader("one\ntwo\n"))
	if err != nil || text != "one\ntwo\n" {
		t.Fatal(text, err)
	}
}
