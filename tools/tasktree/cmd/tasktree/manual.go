package main

import (
	_ "embed"
	"fmt"

	tasktree "github.com/spectre-oss/spectreos/tools/tasktree"
)

//go:embed manual.txt
var manual string

func printManual() error {
	_, err := fmt.Print(manual, "\nCOMMAND REFERENCE\n\n", tasktree.CommandReference)
	return err
}
