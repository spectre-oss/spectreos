package main

import (
	"bytes"
	"fmt"
	"os"
	"path/filepath"
	"strings"

	tasktree "github.com/spectre-oss/spectreos/tools/tasktree"
)

func installCodexSkill(args []string) error {
	var root string
	var err error
	switch {
	case len(args) == 0:
		root, err = os.Getwd()
	case len(args) == 1 && args[0] == "--global":
		root, err = os.UserHomeDir()
	case len(args) == 1 && !strings.HasPrefix(args[0], "-"):
		root, err = filepath.Abs(args[0])
	default:
		return fmt.Errorf("usage: tasktree skill-install-codex [<workspace-path> | --global]")
	}
	if err != nil {
		return err
	}
	info, err := os.Stat(root)
	if err != nil {
		return err
	}
	if !info.IsDir() {
		return fmt.Errorf("skill destination must be a directory: %s", root)
	}
	dir := filepath.Join(root, ".agents", "skills", "tasktree")
	if err := os.MkdirAll(dir, 0755); err != nil {
		return err
	}
	path := filepath.Join(dir, "SKILL.md")
	file, err := os.OpenFile(path, os.O_WRONLY|os.O_CREATE|os.O_EXCL, 0644)
	if os.IsExist(err) {
		existing, err := os.ReadFile(path)
		if err != nil {
			return err
		}
		if !bytes.Equal(existing, tasktree.CodexSkill) {
			return fmt.Errorf("a different skill already exists at %s", path)
		}
		fmt.Println("Tasktree skill is already installed at", path)
		return nil
	}
	if err != nil {
		return err
	}
	_, writeErr := file.Write(tasktree.CodexSkill)
	closeErr := file.Close()
	if writeErr != nil || closeErr != nil {
		os.Remove(path)
		if writeErr != nil {
			return writeErr
		}
		return closeErr
	}
	fmt.Println("Installed Tasktree skill at", path)
	fmt.Println("Start a new Codex session to discover the skill.")
	return nil
}
