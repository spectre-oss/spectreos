package main

import (
	"fmt"
	"os"
	"path/filepath"
	"strings"
)

func initProject(entry, legacy string, args []string) error {
	var title []string
	var drive, binary, alias string
	for i := 0; i < len(args); i++ {
		var target *string
		switch args[i] {
		case "-drive-path":
			target = &drive
		case "--sigma-bin":
			target = &binary
		case "--sigma-responsible-alias":
			target = &alias
		default:
			title = append(title, args[i])
			continue
		}
		if *target != "" || i+1 == len(args) || args[i+1] == "" || strings.HasPrefix(args[i+1], "-") {
			return fmt.Errorf("provide one value for %s", args[i])
		}
		i++
		*target = args[i]
	}
	sigma, err := configureSigma(binary, alias)
	if err != nil {
		return err
	}
	for _, path := range []string{entry, legacy} {
		if _, err := os.Lstat(path); err == nil {
			return fmt.Errorf("project already exists")
		} else if !os.IsNotExist(err) {
			return err
		}
	}
	if err := os.MkdirAll(filepath.Dir(entry), 0700); err != nil {
		return err
	}
	path := entry
	if drive != "" {
		absolute, err := filepath.Abs(drive)
		if err != nil {
			return err
		}
		if err = os.MkdirAll(absolute, 0700); err != nil {
			return err
		}
		path = filepath.Join(absolute, filepath.Base(entry))
	}
	if path == entry {
		return runPlanWithSigma(append([]string{"init"}, title...), path, sigma)
	}
	if err := os.Symlink(path, entry); err != nil {
		return err
	}
	if err := runPlanWithSigma(append([]string{"init"}, title...), path, sigma); err != nil {
		os.Remove(entry)
		return err
	}
	return nil
}
