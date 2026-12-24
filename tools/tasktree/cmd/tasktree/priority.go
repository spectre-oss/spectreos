package main

import (
	"fmt"
	"strings"
)

const defaultPriority = "normal"
const priorityUsage = "priority [low | normal | high | urgent]"

func priorityRank(value string) int {
	switch value {
	case "low":
		return 1
	case "normal", "":
		return 2
	case "high":
		return 3
	case "urgent":
		return 4
	default:
		return 0
	}
}

func parsePriority(value string) (string, error) {
	priority := strings.ToLower(strings.TrimSpace(value))
	if priority == "" || priorityRank(priority) == 0 {
		return "", fmt.Errorf("invalid priority %q; choose low, normal, high, or urgent", value)
	}
	return priority, nil
}

func (t task) priority() string {
	if t.Priority == "" {
		return defaultPriority
	}
	return t.Priority
}

func (t task) priorityLabel() string {
	if t.priority() == defaultPriority {
		return ""
	}
	return " [priority: " + t.priority() + "]"
}

func (p plan) taskPriority(path string, t *task, args []string) error {
	if len(args) > 1 {
		return fmt.Errorf("usage: %s", priorityUsage)
	}
	if len(args) == 1 {
		value, err := parsePriority(args[0])
		if err != nil {
			return err
		}
		t.Priority = value
		if err := p.save(path); err != nil {
			return err
		}
	}
	fmt.Printf("priority : %s\n", t.priority())
	return nil
}
