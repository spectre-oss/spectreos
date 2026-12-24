package tasktree

import _ "embed"

// CommandReference is generated from cmd.yml by make docs.
//
//go:embed cmd.txt
var CommandReference string

// CodexSkill is the Tasktree workflow guide shipped with the installer.
//
//go:embed skills/tasktree/SKILL.md
var CodexSkill []byte
