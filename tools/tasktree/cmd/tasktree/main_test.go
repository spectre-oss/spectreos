package main

import (
	"encoding/json"
	"os"
	"testing"
)

func TestResume(t *testing.T) {
	t.Chdir(t.TempDir())
	for _, args := range [][]string{{"init", "Pixel 4a"}, {"add", "Display"}, {"add", "Audio"}, {"switch", "2"}, {"add", "Panel"}, nil} {
		if err := run(args); err != nil {
			t.Fatal(err)
		}
	}
	for _, args := range [][]string{{"init", "Replacement"}, {"switch", "99"}} {
		if run(args) == nil {
			t.Fatalf("accepted %v", args)
		}
	}
	data, err := os.ReadFile(file)
	if err != nil {
		t.Fatal(err)
	}
	var p plan
	if err = json.Unmarshal(data, &p); err != nil {
		t.Fatal(err)
	}
	if got := p.tree(); got != "  1. Pixel 4a [pending]\n>   2. Display [pending]\n      4. Panel [pending]\n    3. Audio [pending]\n" {
		t.Fatal(got)
	}
}
