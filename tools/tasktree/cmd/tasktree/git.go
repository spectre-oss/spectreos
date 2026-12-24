package main

import (
	"bytes"
	"encoding/json"
	"errors"
	"fmt"
	"io"
	"os"
	"os/exec"
	"path/filepath"
	"strings"
)

const gitHelp = `git [status]             Show local changes and the storage path.
  git init [<url>]       Start local history, optionally set origin.
  git remote [<url>]     Show or change origin (SSH, HTTPS or local path).
  git commit [<message>] Save the current plan locally.
  git log                Show recent snapshots.
  git push               Commit changes and send main to origin.
  git fetch              Refresh origin/main and show status without applying it.
  git pull               Apply a fast-forward from origin/main.
  git clone <url>        Import main into a new project ID.
  Use a dedicated private repository. History includes notes, guides and
  paths. Sigma settings and referenced file contents stay local.`

const mainRef = "refs/heads/main"

type repository string

func gitStorage(dir, id string) repository {
	return repository(filepath.Join(filepath.Dir(dir), "git", id+".git"))
}

// A private bare repository keeps the user's source tree and index untouched.
// Only tasktree.json is ever read from the remote, without checking out files.
func (r repository) run(input []byte, args ...string) (string, error) {
	options := []string{
		"--git-dir=" + string(r),
		"-c", "protocol.allow=never",
		"-c", "protocol.file.allow=always",
		"-c", "protocol.https.allow=always",
		"-c", "protocol.ssh.allow=always",
	}
	cmd := exec.Command("git", append(options, args...)...)
	for _, v := range os.Environ() {
		key, _, _ := strings.Cut(v, "=")
		switch key {
		case "GIT_DIR", "GIT_WORK_TREE", "GIT_INDEX_FILE", "GIT_COMMON_DIR", "GIT_OBJECT_DIRECTORY", "GIT_ALTERNATE_OBJECT_DIRECTORIES", "GIT_NAMESPACE", "GIT_PREFIX":
			continue
		}
		cmd.Env = append(cmd.Env, v)
	}
	cmd.Stdin = bytes.NewReader(input)
	var stderr bytes.Buffer
	cmd.Stderr = &stderr
	out, err := cmd.Output()
	if err != nil {
		return "", fmt.Errorf("git %s: %w %s", args[0], err, strings.TrimSpace(stderr.String()))
	}
	return strings.TrimSuffix(string(out), "\n"), nil
}

func (r repository) init() error {
	if err := os.MkdirAll(string(r), 0700); err != nil {
		return err
	}
	_, err := r.run(nil, "init", "--bare", "--initial-branch=main")
	return err
}

func (r repository) setRemote(url string) error {
	if strings.TrimSpace(url) == "" || strings.HasPrefix(url, "-") || strings.ContainsAny(url, "\r\n") || strings.Contains(url, "::") && !strings.Contains(url, "://") {
		return errors.New("provide a Git SSH or HTTPS URL or local repository path")
	}
	if !strings.Contains(url, ":") {
		abs, err := filepath.Abs(url)
		if err != nil {
			return err
		}
		url = abs
	}
	old, _ := r.run(nil, "config", "--get", "remote.origin.url")
	if old != url {
		if _, err := r.run(nil, "update-ref", "-d", "refs/remotes/origin/main"); err != nil {
			return err
		}
	}
	_, err := r.run(nil, "config", "remote.origin.url", url)
	if err != nil {
		return err
	}
	_, err = r.run(nil, "config", "remote.origin.fetch", "+refs/heads/main:refs/remotes/origin/main")
	return err
}

func (r repository) ref(ref string) (string, error) {
	return r.run(nil, "for-each-ref", "--format=%(objectname)", ref)
}

func decodeSnapshot(data []byte) (plan, error) {
	var p plan
	dec := json.NewDecoder(bytes.NewReader(data))
	dec.DisallowUnknownFields()
	if err := dec.Decode(&p); err != nil {
		return p, err
	}
	if err := dec.Decode(new(any)); err != io.EOF {
		return p, errors.New("unexpected data after project")
	}
	return p, p.validate()
}

func snapshotBytes(p plan) ([]byte, error) {
	p.Sigma = nil
	return json.MarshalIndent(p, "", "  ")
}

func (r repository) changed(head string, data []byte) (bool, error) {
	if head == "" {
		return true, nil
	}
	last, err := r.run(nil, "cat-file", "blob", head+":"+file)
	if err != nil {
		return false, err
	}
	p, err := decodeSnapshot([]byte(last))
	if err != nil {
		return false, err
	}
	prior, err := snapshotBytes(p)
	return !bytes.Equal(prior, data), err
}

func (r repository) commit(head string, data []byte, message string) error {
	blob, err := r.run(append(data, '\n'), "hash-object", "-w", "--stdin")
	if err != nil {
		return err
	}
	tree, err := r.run([]byte("100644 blob "+blob+"\t"+file+"\n"), "mktree")
	if err != nil {
		return err
	}
	args := []string{"commit-tree", tree, "-m", message}
	if head != "" {
		args = append(args, "-p", head)
	}
	id, err := r.run(nil, args...)
	if err != nil {
		return err
	}
	if _, err = r.run(nil, "update-ref", mainRef, id, head); err != nil {
		return err
	}
	fmt.Println("Saved snapshot", id[:12])
	return nil
}

func (r repository) fetch() (string, plan, error) {
	var p plan
	if _, err := r.run(nil, "fetch", "--no-tags", "origin", "+"+mainRef+":refs/remotes/origin/main"); err != nil {
		return "", p, err
	}
	id, err := r.run(nil, "rev-parse", "--verify", "FETCH_HEAD^{commit}")
	if err != nil {
		return "", p, err
	}
	// A later snapshot replaces the whole tree. Never adopt a code repository.
	entries, err := r.run(nil, "ls-tree", "-z", id)
	if err != nil {
		return "", p, err
	}
	if strings.Count(entries, "\x00") != 1 || !strings.HasPrefix(entries, "100644 blob ") || !strings.HasSuffix(entries, "\t"+file+"\x00") {
		return "", p, errors.New("expected a dedicated repository containing only tasktree.json on main")
	}
	raw, err := r.run(nil, "cat-file", "blob", id+":"+file)
	if err != nil {
		return "", p, err
	}
	p, err = decodeSnapshot([]byte(raw))
	if err != nil {
		return "", p, fmt.Errorf("invalid remote plan: %w", err)
	}
	p.Sigma = nil
	return id, p, nil
}

func (r repository) pull(head, path string, original []byte, local plan) error {
	id, remote, err := r.fetch()
	if err != nil {
		return err
	}
	if id == head {
		fmt.Println("Already up to date.")
		return nil
	}
	if head != "" {
		base, err := r.run(nil, "merge-base", head, id)
		if err != nil || base != head {
			if base == id {
				fmt.Println("Local history is ahead. Use git push.")
				return nil
			}
			return errors.New("histories diverged. Clone the remote under a new ID to compare plans")
		}
	}
	remote.Sigma = local.Sigma
	current, err := os.ReadFile(path)
	if err != nil {
		return err
	}
	if !bytes.Equal(current, original) {
		return errors.New("project changed during fetch, pull cancelled")
	}
	if _, err = r.run(nil, "update-ref", mainRef, id, head); err != nil {
		return err
	}
	if err = remote.save(path); err != nil {
		_, rollback := r.run(nil, "update-ref", mainRef, head, id)
		return errors.Join(err, rollback)
	}
	fmt.Println("Updated to", id[:12])
	return nil
}

func gitProject(r repository, path string, args []string) error {
	if len(args) == 0 {
		args = []string{"status"}
	}
	op := args[0]
	switch op {
	case "init", "remote", "commit":
		if len(args) > 2 {
			return errors.New(gitHelp)
		}
	case "log", "push", "pull", "fetch", "status":
		if len(args) != 1 {
			return errors.New(gitHelp)
		}
	default:
		return errors.New(gitHelp)
	}
	if op == "init" {
		if _, err := os.Stat(filepath.Join(string(r), "HEAD")); err == nil {
			return errors.New("Git already initialized. Use git remote to set origin")
		}
		if err := r.init(); err != nil {
			return err
		}
	} else if _, err := os.Stat(filepath.Join(string(r), "HEAD")); err != nil {
		return errors.New("Git storage is not initialized. Run git init first")
	}
	if (op == "remote" || op == "init") && len(args) == 2 {
		if err := r.setRemote(args[1]); err != nil {
			return err
		}
	}
	if op == "push" || op == "pull" || op == "fetch" {
		if _, err := r.run(nil, "remote", "get-url", "origin"); err != nil {
			return errors.New("no origin configured. Use git remote <url>")
		}
	}
	switch op {
	case "remote":
		url, err := r.run(nil, "remote", "get-url", "origin")
		if err == nil {
			fmt.Println(url)
		}
		return err
	case "log":
		log, err := r.run(nil, "log", "-20", "--oneline", mainRef)
		if err == nil {
			fmt.Println(log)
		}
		return err
	}
	raw, err := os.ReadFile(path)
	if err != nil {
		return err
	}
	p, err := decodeSnapshot(raw)
	if err != nil {
		return err
	}
	data, err := snapshotBytes(p)
	if err != nil {
		return err
	}
	head, err := r.ref(mainRef)
	if err != nil {
		return err
	}
	dirty, err := r.changed(head, data)
	if err != nil {
		return err
	}
	switch op {
	case "fetch":
		if _, _, err := r.fetch(); err != nil {
			return err
		}
		fallthrough
	case "status":
		fmt.Println("Repository:", r)
		fmt.Println("Branch: main")
		if head != "" {
			fmt.Println("Snapshot:", head[:12])
		}
		if _, err := r.run(nil, "remote", "get-url", "origin"); err != nil {
			fmt.Println("Origin: not configured")
		} else if tip, err := r.ref("refs/remotes/origin/main"); err != nil {
			return err
		} else if tip == "" || head == "" {
			fmt.Println("Origin: no comparison yet. Use git fetch or git push.")
		} else {
			counts, err := r.run(nil, "rev-list", "--left-right", "--count", head+"..."+tip)
			if err != nil {
				return err
			}
			ahead, behind, _ := strings.Cut(counts, "\t")
			fmt.Printf("Last known origin/main: %s ahead, %s behind\n", ahead, behind)
		}
		if dirty {
			fmt.Println("Local changes pending.")
		} else {
			fmt.Println("No local changes.")
		}
		return nil
	case "pull":
		if dirty {
			return errors.New("local changes pending. Commit before pulling or clone under a new ID to compare")
		}
		return r.pull(head, path, raw, p)
	}
	if dirty {
		message := "Update Tasktree plan"
		if op == "commit" && len(args) == 2 {
			message = args[1]
		}
		if err = r.commit(head, data, message); err != nil {
			return err
		}
	} else {
		fmt.Println("No local changes.")
	}
	if op == "push" {
		if _, err = r.run(nil, "push", "origin", mainRef+":"+mainRef); err != nil {
			return err
		}
		fmt.Println("Sent main to origin.")
	}
	return nil
}

func cloneProject(dir, legacy, name, url string) error {
	path := filepath.Join(dir, name+".json")
	dest := gitStorage(dir, name)
	for _, entry := range []string{path, filepath.Join(legacy, name+".json"), string(dest)} {
		if _, err := os.Lstat(entry); err == nil {
			return errors.New("project or Git history already exists. Choose a new project ID")
		} else if !os.IsNotExist(err) {
			return err
		}
	}
	if err := os.MkdirAll(dir, 0700); err != nil {
		return err
	}
	parent := filepath.Dir(string(dest))
	if err := os.MkdirAll(parent, 0700); err != nil {
		return err
	}
	tmp, err := os.MkdirTemp(parent, ".clone-*")
	if err != nil {
		return err
	}
	defer os.RemoveAll(tmp)
	r := repository(tmp)
	if err = r.init(); err != nil {
		return err
	}
	if err = r.setRemote(url); err != nil {
		return err
	}
	id, p, err := r.fetch()
	if err != nil {
		return err
	}
	if _, err = r.run(nil, "update-ref", mainRef, id); err != nil {
		return err
	}
	stage, err := os.MkdirTemp(dir, ".import-*")
	if err != nil {
		return err
	}
	defer os.RemoveAll(stage)
	source := filepath.Join(stage, file)
	if err = p.save(source); err != nil {
		return err
	}
	if err = os.Rename(tmp, string(dest)); err != nil {
		return err
	}
	// Publish only if the project ID is still free after the network round trip.

	if err = os.Link(source, path); err != nil {
		os.RemoveAll(string(dest))
		return err
	}

	fmt.Println("Cloned", name, "at", id[:12])
	return nil
}
