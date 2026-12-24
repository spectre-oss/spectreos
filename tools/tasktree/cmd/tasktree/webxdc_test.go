package main

import (
	"encoding/base64"
	"encoding/json"
	"strings"
	"testing"
	"time"
)

func TestWebxdcSnapshotParts(t *testing.T) {
	longNote := strings.Repeat("Display café\n", 6000)
	p := plan{
		Current: 2,
		Guides:  []guide{{Name: "Build", Text: "Run tests"}},
		Sigma:   &sigmaSettings{Alias: "private-recipient", Binary: "private-path"},
		Tasks: []task{
			{Title: "Sunfish", State: "pending"},
			{Parent: 1, Title: "Display", State: "done", Notes: []string{longNote}},
		},
	}
	updates, err := p.snapshotUpdates("sunfish", 2, time.Unix(1750000000, 0))
	if err != nil {
		t.Fatal(err)
	}
	if len(updates) < 2 {
		t.Fatal("expected the long note to be split across updates")
	}
	var snapshot []byte
	for i, update := range updates {
		data, err := json.Marshal(update)
		if err != nil || len(data) > 128000 || update.Payload.Part != i || update.Payload.Total != len(updates) {
			t.Fatalf("invalid update part %d, size %d, error %v", i, len(data), err)
		}
		if (len(update.Notify) > 0) != (i == len(updates)-1) {
			t.Fatalf("unexpected notification in part %d", i)
		}
		part, err := base64.StdEncoding.DecodeString(update.Payload.Data)
		if err != nil {
			t.Fatal(err)
		}
		snapshot = append(snapshot, part...)
	}
	var decoded struct{ Plan plan }
	if err := json.Unmarshal(snapshot, &decoded); err != nil {
		t.Fatal(err)
	}
	if len(decoded.Plan.Guides) != 1 || decoded.Plan.Guides[0] != p.Guides[0] || decoded.Plan.Sigma != nil || decoded.Plan.Tasks[1].Notes[0] != longNote ||
		updates[len(updates)-1].Href != "index.html#task-2" {
		t.Fatal("snapshot lost task information or exposed notification configuration")
	}
}
