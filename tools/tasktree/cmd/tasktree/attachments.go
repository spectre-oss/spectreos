package main

import (
	"fmt"
	"os"
	"path/filepath"
	"slices"
)

func addFilePaths(existing []string, sources []string) ([]string, error) {
	paths := slices.Clone(existing)
	for _, source := range sources {
		path, err := filepath.Abs(source)
		if err != nil {
			return nil, err
		}
		info, err := os.Stat(path)
		if err != nil {
			return nil, err
		}
		if !info.Mode().IsRegular() {
			return nil, fmt.Errorf("expected a regular file: %s", path)
		}
		if !slices.Contains(paths, path) {
			paths = append(paths, path)
		}
	}
	return paths, nil
}
