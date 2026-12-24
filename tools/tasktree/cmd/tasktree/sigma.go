package main

import (
	"context"
	"flag"
	"fmt"
	"io"
	"os"
	"os/exec"
	"path/filepath"
	"strings"
	"time"
)

type sigmaSettings struct {
	Webxdc   string `json:"webxdc,omitempty"`
	Disabled bool   `json:"disabled,omitempty"`
	Binary   string `json:"binary"`
	Alias    string `json:"responsible_alias"`
}

func configureSigma(binary, alias string) (*sigmaSettings, error) {
	if binary == "" && alias == "" {
		return nil, nil
	}
	if binary == "" || alias == "" {
		return nil, fmt.Errorf("provide both --sigma-bin and --sigma-responsible-alias")
	}
	if strings.HasPrefix(alias, "-") || strings.ContainsAny(alias, " \t\r\n") {
		return nil, fmt.Errorf("invalid Sigma contact alias")
	}
	path, err := filepath.Abs(binary)
	if err != nil {
		return nil, err
	}
	info, err := os.Stat(path)
	if err != nil {
		return nil, err
	}
	if !info.Mode().IsRegular() || info.Mode().Perm()&0111 == 0 {
		return nil, fmt.Errorf("Sigma binary must be an executable file: %s", path)
	}
	return &sigmaSettings{Binary: path, Alias: alias}, nil
}

func (s *sigmaSettings) notifyState(project string, id int, title, previous, state string) {
	if s == nil || s.Disabled || previous == state {
		return
	}
	ctx, cancel := context.WithTimeout(context.Background(), 15*time.Second)
	defer cancel()
	message := stateMessage(project, id, title, previous, state)
	cmd := exec.CommandContext(ctx, s.Binary, "send-message", s.Alias, message)
	if err := cmd.Run(); err != nil {
		fmt.Fprintf(os.Stderr, "Task state saved, but Sigma notification failed: %v\n", err)
	}
}

func (p *plan) notification(path string, args []string) error {
	if len(args) > 0 && args[0] == "webxdc" {
		return p.webxdc(path, args[1:])
	}
	if len(args) > 0 && args[0] == "configure" {
		return p.configureNotification(path, args[1:])
	}
	if len(args) > 1 {
		return fmt.Errorf("usage: notification [on | off | true | false | configure]")
	}
	if len(args) == 1 {
		switch args[0] {
		case "on", "true":
			if p.Sigma == nil || path == file {
				return fmt.Errorf("Sigma notifications are not configured for this project")
			}
			p.Sigma.Disabled = false
		case "off", "false":
			if p.Sigma != nil {
				p.Sigma.Disabled = true
			}
		default:
			return fmt.Errorf("usage: notification [on | off | true | false | configure]")
		}
		if p.Sigma != nil {
			if err := p.save(path); err != nil {
				return err
			}
		}
	}
	if p.Sigma == nil || p.Sigma.Disabled || path == file {
		fmt.Println("notification : off")
	} else {
		fmt.Println("notification : on")
	}
	return nil
}

func (p *plan) configureNotification(path string, args []string) error {
	if len(args) > 0 {
		if path == file {
			return fmt.Errorf("Sigma notifications require a named project")
		}
		var current sigmaSettings
		if p.Sigma != nil {
			current = *p.Sigma
		}
		options := flag.NewFlagSet("notification configure", flag.ContinueOnError)
		options.SetOutput(io.Discard)
		binary := options.String("sigma-bin", current.Binary, "Sigma executable path")
		alias := options.String("sigma-responsible-alias", current.Alias, "Sigma contact alias")
		if err := options.Parse(args); err != nil {
			return err
		}
		if options.NArg() != 0 || options.NFlag() == 0 {
			return fmt.Errorf("usage: notification configure [--sigma-bin <path>] [--sigma-responsible-alias <alias>]")
		}
		if *binary == "" || *alias == "" {
			return fmt.Errorf("provide both a Sigma binary and a recipient alias for initial configuration")
		}
		updated, err := configureSigma(*binary, *alias)
		if err != nil {
			return err
		}
		if current.Webxdc != "" && (updated.Binary != current.Binary || updated.Alias != current.Alias) {
			return fmt.Errorf("stop the linked webxdc before changing the Sigma binary or recipient")
		}
		updated.Webxdc = current.Webxdc
		updated.Disabled = current.Disabled
		p.Sigma = updated
		if err := p.save(path); err != nil {
			return err
		}
	}
	if p.Sigma == nil {
		fmt.Println("Sigma notifications are not configured.")
		return nil
	}
	fmt.Printf("Sigma binary: %s\nResponsible alias: %s\n", p.Sigma.Binary, p.Sigma.Alias)
	return p.notification(path, nil)
}

func stateMessage(project string, id int, title, previous, state string) string {
	lines := []string{
		"Tasktree update",
		"Project: " + project,
		fmt.Sprintf("Task %d: %s", id, title),
		"From: " + previous,
		"To: " + state,
	}
	var message []string
	for _, line := range lines {
		message = append(message, wrapASCII(line, 36)...)
	}
	return strings.Join(message, "\n")
}

func wrapASCII(value string, width int) []string {
	value = strings.Map(func(r rune) rune {
		switch {
		case r == '\n' || r == '\r' || r == '\t':
			return ' '
		case r < ' ' || r > '~':
			return '?'
		default:
			return r
		}
	}, value)
	value = strings.Join(strings.Fields(value), " ")
	var lines []string
	for len(value) > width {
		cut := strings.LastIndexByte(value[:width+1], ' ')
		if cut < 1 {
			cut = width
		}
		lines = append(lines, value[:cut])
		value = strings.TrimLeft(value[cut:], " ")
	}
	return append(lines, value)
}
