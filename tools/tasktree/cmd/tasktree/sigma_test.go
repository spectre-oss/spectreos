package main

import (
	"strings"
	"testing"
)

func TestStateMessageFitsNarrowASCIIDisplay(t *testing.T) {
	got := stateMessage("sunfish", 3, "Notification test A", "pending", "in_progress")
	want := "Tasktree update\nProject: sunfish\nTask 3: Notification test A\nFrom: pending\nTo: in_progress"
	if got != want {
		t.Fatalf("got %q, want %q", got, want)
	}
	long := stateMessage("sunfish", 3, strings.Repeat("x", 80)+" café", "pending", "done")
	for _, line := range strings.Split(long, "\n") {
		if len(line) > 36 {
			t.Errorf("line too wide: %q", line)
		}
		for _, character := range line {
			if character < ' ' || character > '~' {
				t.Errorf("non-ASCII character in %q", line)
			}
		}
	}
}
