package main

import (
	"context"
	"encoding/base64"
	"encoding/json"
	"errors"
	"fmt"
	"os"
	"os/exec"
	"path/filepath"
	"strconv"
	"strings"
	"time"

	"github.com/spectre-oss/spectreos/tools/tasktree/internal/projectxdc"
)

const snapshotPartBytes = 48000
const snapshotPartsLimit = 64

type snapshotPart struct {
	Type     string `json:"type"`
	Revision string `json:"revision"`
	Part     int    `json:"part"`
	Total    int    `json:"total"`
	Data     string `json:"data"`
}

type webxdcUpdate struct {
	Payload snapshotPart      `json:"payload"`
	Summary string            `json:"summary,omitempty"`
	Info    string            `json:"info,omitempty"`
	Href    string            `json:"href,omitempty"`
	Notify  map[string]string `json:"notify,omitempty"`
}

func (p plan) snapshotUpdates(project string, taskID int, now time.Time) ([]webxdcUpdate, error) {
	p.Sigma = nil
	snapshot, err := json.Marshal(struct {
		Project string    `json:"project"`
		Time    time.Time `json:"time"`
		Plan    plan      `json:"plan"`
	}{project, now.UTC(), p})
	if err != nil {
		return nil, err
	}
	total := (len(snapshot) + snapshotPartBytes - 1) / snapshotPartBytes
	if total > snapshotPartsLimit {
		return nil, errors.New("project snapshot exceeds the webxdc limit of 3072000 bytes")
	}
	revision := fmt.Sprintf("%019d", now.UnixNano())
	updates := make([]webxdcUpdate, 0, total)
	for part := range total {
		begin := part * snapshotPartBytes
		end := min(begin+snapshotPartBytes, len(snapshot))
		updates = append(updates, webxdcUpdate{
			Payload: snapshotPart{
				Type: "tasktree.snapshot.v1", Revision: revision, Part: part, Total: total,
				Data: base64.StdEncoding.EncodeToString(snapshot[begin:end]),
			},
		})
	}
	last := &updates[len(updates)-1]
	done, totalTasks := p.progress()
	last.Summary = fmt.Sprintf("%d/%d done", done, totalTasks)
	if taskID != 0 {
		task := p.Tasks[taskID-1]
		last.Info = fmt.Sprintf("Task %d: %s", taskID, task.State)
		last.Notify = map[string]string{"*": last.Info}
		last.Href = "index.html#task-" + strconv.Itoa(taskID)
	}
	return updates, nil
}

func (s *sigmaSettings) appCommand(timeout time.Duration, args ...string) error {
	ctx, cancel := context.WithTimeout(context.Background(), timeout)
	defer cancel()
	cmd := exec.CommandContext(ctx, s.Binary, args...)
	out, err := cmd.CombinedOutput()
	if err != nil {
		if ctx.Err() != nil {
			return fmt.Errorf("Sigma %s: %w", args[0], ctx.Err())
		}
		if detail := strings.TrimSpace(string(out)); detail != "" {
			return fmt.Errorf("Sigma %s: %s", args[0], detail)
		}
		return fmt.Errorf("Sigma %s: %w", args[0], err)
	}
	return nil
}

func (p plan) publishWebxdc(project string, taskID int) error {
	updates, err := p.snapshotUpdates(project, taskID, time.Now())
	if err != nil {
		return err
	}
	if err := p.Sigma.appCommand(20*time.Second, "app-start", p.Sigma.Webxdc, "--no-hook"); err != nil {
		return err
	}
	for i, update := range updates {
		data, err := json.Marshal(update)
		if err != nil {
			return err
		}
		if err := p.Sigma.appCommand(20*time.Second, "app-update", p.Sigma.Webxdc, string(data)); err != nil {
			return fmt.Errorf("update part %d/%d: %w", i+1, len(updates), err)
		}
	}
	return nil
}

func projectIDFromPath(path string) string {
	return strings.TrimSuffix(filepath.Base(path), ".json")
}

func (p *plan) webxdc(path string, args []string) error {
	if len(args) == 0 {
		if p.Sigma == nil || p.Sigma.Webxdc == "" {
			fmt.Println("No Tasktree webxdc is linked.")
		} else {
			fmt.Println("Linked webxdc:", p.Sigma.Webxdc)
		}
		return nil
	}
	if len(args) != 1 {
		return errors.New("usage: notification webxdc [start | sync | stop]")
	}
	if p.Sigma == nil || path == file {
		return errors.New("configure Sigma for a named project first")
	}
	project := projectIDFromPath(path)
	switch args[0] {
	case "start":
		if p.Sigma.Disabled {
			return errors.New("enable notifications before sharing a webxdc")
		}
		if p.Sigma.Webxdc == "" {
			if _, err := p.snapshotUpdates(project, 0, time.Now()); err != nil {
				return err
			}
			dir, err := os.MkdirTemp("", "tasktree-webxdc-")
			if err != nil {
				return err
			}
			defer os.RemoveAll(dir)
			pkg := filepath.Join(dir, "tasktree.xdc")
			if err := exportWebxdc(pkg); err != nil {
				return err
			}
			name := fmt.Sprintf("tasktree-%s-%d", project, time.Now().UnixNano())
			if err := p.Sigma.appCommand(45*time.Second, "send-webxdc", p.Sigma.Alias, pkg, "--app", name, "--caption", "Tasktree project: "+p.Tasks[0].Title, "--timeout", "40"); err != nil {
				return err
			}
			p.Sigma.Webxdc = name
			if err := p.save(path); err != nil {
				return fmt.Errorf("app %s was sent, but its link could not be saved: %w", name, err)
			}
			fmt.Println("Sent Tasktree webxdc:", name)
		}
		fallthrough
	case "sync":
		if p.Sigma.Disabled || p.Sigma.Webxdc == "" {
			return errors.New("enable notifications and start the project webxdc before syncing")
		}
		if err := p.publishWebxdc(project, 0); err != nil {
			return err
		}
		fmt.Println("Queued a durable project update.")
		return nil
	case "stop":
		if p.Sigma.Webxdc == "" {
			return errors.New("no Tasktree webxdc is linked")
		}
		if err := p.Sigma.appCommand(20*time.Second, "app-stop", p.Sigma.Webxdc); err != nil {
			return err
		}
		p.Sigma.Webxdc = ""
		if err := p.save(path); err != nil {
			return err
		}
		fmt.Println("Stopped sharing updates with this webxdc.")
		return nil
	default:
		return errors.New("usage: notification webxdc [start | sync | stop]")
	}
}

func exportWebxdc(path string) error {
	file, err := os.OpenFile(path, os.O_WRONLY|os.O_CREATE|os.O_EXCL, 0644)
	if err != nil {
		return err
	}
	packErr := projectxdc.Pack(file)
	closeErr := file.Close()
	if packErr != nil || closeErr != nil {
		os.Remove(path)
	}
	return errors.Join(packErr, closeErr)
}
