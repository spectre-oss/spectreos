package main

import (
	"encoding/json"
	"os"
	"path/filepath"
	"reflect"
	"testing"
)

func TestDeleteBranchPreservesIDsAndSelection(t *testing.T) {
	path := filepath.Join(t.TempDir(), "project.json")
	run := func(args ...string) {
		t.Helper()
		if err := runPlan(args, path); err != nil {
			t.Fatal(err)
		}
	}
	reject := func(args ...string) {
		t.Helper()
		before, err := os.ReadFile(path)
		if err != nil {
			t.Fatal(err)
		}
		if err := runPlan(args, path); err == nil {
			t.Fatalf("unexpected success for %v", args)
		}
		after, err := os.ReadFile(path)
		if err != nil || !reflect.DeepEqual(before, after) {
			t.Fatalf("plan changed after rejecting %v, error %v", args, err)
		}
	}

	run("init", "Project")
	run("add", "Branch", "--subtask", "Child")
	run("add", "Dependent")
	run("blockers", "4", "3")
	reject("delete", "1", "--recursive")
	reject("delete", "2")
	reject("delete", "2", "--recursive")
	run("blockers", "4", "--clear")
	run("switch", "3")
	run("delete", "2", "--recursive")
	reject("view", "3")
	reject("switch", "2")
	reject("new-task", "-title", "Incorrect parent", "-parent", "2")
	run("new-task", "-title", "Survivor")
	var stored plan
	data, err := os.ReadFile(path)
	if err != nil {
		t.Fatal(err)
	}
	if err := json.Unmarshal(data, &stored); err != nil {
		t.Fatal(err)
	}
	if stored.Current != 1 || stored.hasTask(2) || stored.hasTask(3) ||
		len(stored.Tasks) != 5 || stored.Tasks[3].Title != "Dependent" || stored.Tasks[4].Title != "Survivor" {
		t.Fatalf("unexpected plan after deletion: %+v", stored)
	}
	if done, total := stored.progress(); done != 0 || total != 2 {
		t.Fatalf("unexpected progress: %d/%d", done, total)
	}
}
