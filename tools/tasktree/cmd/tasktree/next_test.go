package main

import (
	"strings"
	"testing"
)

func TestExplicitBlockSurvivesDependencyCompletion(t *testing.T) {
	p := plan{Tasks: []task{
		{Title: "Project"},
		{Title: "Source review", State: "done"},
		{Title: "RAM boot", State: "blocked", Blockers: []int{2}},
		{Title: "Measure", State: "pending", Blockers: []int{3}},
		{Title: "Offline", State: "in_progress"},
		{Title: "Deleted", Deleted: true, State: "blocked"},
	}}
	check := func(want string) {
		t.Helper()
		var out strings.Builder
		p.next(&out)
		if out.String() != want {
			t.Fatalf("got %q, want %q", out.String(), want)
		}
	}
	check("Ready: 5. Offline [in_progress]\nBlocked: 3. RAM boot [blocked]\nBlocked: 4. Measure (waiting for 3. RAM boot)\n")
	p.Tasks[2].State = "pending"
	check("Ready: 3. RAM boot [pending]\nReady: 5. Offline [in_progress]\nBlocked: 4. Measure (waiting for 3. RAM boot)\n")
	p.Tasks[2].State = "done"
	check("Ready: 4. Measure [pending]\nReady: 5. Offline [in_progress]\n")
}
