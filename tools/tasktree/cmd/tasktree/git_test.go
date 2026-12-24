package main

import (
	"os"
	"os/exec"
	"path/filepath"
	"strings"
	"testing"
)

func TestGitStorage(t *testing.T) {
	if _, err := exec.LookPath("git"); err != nil {
		t.Skip("Git unavailable")
	}
	home := t.TempDir()
	t.Setenv("HOME", home)
	t.Setenv("GIT_CONFIG_GLOBAL", os.DevNull)
	for _, key := range []string{"GIT_AUTHOR", "GIT_COMMITTER"} {
		t.Setenv(key+"_NAME", "Tasktree Test")
		t.Setenv(key+"_EMAIL", "test@example.org")
	}
	t.Chdir(home)
	run := func(args ...string) {
		t.Helper()
		if err := dispatch(args); err != nil {
			t.Fatalf("%v: %v", args, err)
		}
	}
	refuse := func(args ...string) {
		t.Helper()
		if err := dispatch(args); err == nil {
			t.Fatalf("accepted %v", args)
		}
	}
	dir := filepath.Join(home, ".local", "share", "tasktree", "projects")
	read := func(name string) plan {
		t.Helper()
		data, err := os.ReadFile(filepath.Join(dir, name+".json"))
		if err != nil {
			t.Fatal(err)
		}
		p, err := decodeSnapshot(data)
		if err != nil {
			t.Fatal(err)
		}
		return p
	}
	remote := repository(filepath.Join(home, "remote repo.git"))
	if err := remote.init(); err != nil {
		t.Fatal(err)
	}
	run("one", "init", "Example", "-drive-path", filepath.Join(home, "custom"), "--sigma-bin", "/bin/true", "--sigma-responsible-alias", "private")
	run("one", "guide", "add", "Development guide", "Test everything")
	run("one", "git", "init")
	refuse("one", "git", "push")
	run("one", "git", "remote", "remote repo.git")
	run("one", "git", "push")
	blob, err := remote.run(nil, "show", "main:"+file)
	if err != nil || strings.Contains(blob, "sigma") || strings.Contains(blob, "private") {
		t.Fatal("unexpected snapshot", blob, err)
	}
	run("two", "git", "clone", string(remote))
	refuse("two", "git", "clone", string(remote))
	if p := read("two"); p.Sigma != nil || len(p.Guides) != 1 {
		t.Fatal(p)
	}
	run("two", "add", "Display")
	run("two", "git", "commit", "Add display")
	run("two", "git", "push")
	run("one", "git", "fetch")
	if len(read("one").Tasks) != 1 {
		t.Fatal("fetch modified live project")
	}
	run("one", "git", "pull")
	if p := read("one"); p.Sigma == nil || p.Sigma.Alias != "private" || len(p.Tasks) != 2 {
		t.Fatal(p)
	}
	run("one", "git", "log")
	run("one", "note", "my changes")
	run("two", "note", "other changes")
	run("two", "git", "push")
	refuse("one", "git", "pull")
	refuse("one", "git", "push")
	refuse("one", "git", "pull")
	if p := read("one"); p.ProjectNotes[0] != "my changes" {
		t.Fatal(p)
	}
	bad := repository(filepath.Join(home, "bad.git"))
	if err := bad.init(); err != nil {
		t.Fatal(err)
	}
	if err := bad.commit("", []byte(`{"current":99,"tasks":[]}`), "invalid"); err != nil {
		t.Fatal(err)
	}
	refuse("new", "git", "clone", string(bad))
	mixed := repository(filepath.Join(home, "mixed.git"))
	if err := mixed.init(); err != nil {
		t.Fatal(err)
	}
	blobID, err := mixed.run([]byte(blob), "hash-object", "-w", "--stdin")
	if err != nil {
		t.Fatal(err)
	}
	tree, err := mixed.run([]byte("100644 blob "+blobID+"\t"+file+"\n100644 blob "+blobID+"\tREADME.md\n"), "mktree")
	if err != nil {
		t.Fatal(err)
	}
	id, err := mixed.run(nil, "commit-tree", tree, "-m", "mixed")
	if err != nil {
		t.Fatal(err)
	}
	if _, err = mixed.run(nil, "update-ref", mainRef, id); err != nil {
		t.Fatal(err)
	}
	refuse("new", "git", "clone", string(mixed))
	run("new", "git", "clone", string(remote))
	if read("new").ProjectNotes[0] != "other changes" {
		t.Fatal("non-fast-forward push overwrote remote")
	}
}
