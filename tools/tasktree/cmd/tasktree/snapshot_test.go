package main

import (
	"bytes"
	"encoding/json"
	"testing"
)

func TestSnapshotKeepsLiveIDsAndExcludesTransport(t *testing.T) {
	p := plan{
		Current: 3,
		Tasks: []task{
			{Title: "Project"},
			{Deleted: true, Title: "removed"},
			{Parent: 1, Title: "Test", State: "done", Notes: []string{"first", "", "third"}},
		},
		Sigma: &sigmaSettings{Alias: "example-local-alias", Binary: "example-binary"},
	}
	if err := p.validate(); err != nil {
		t.Fatal(err)
	}
	var buf bytes.Buffer
	if err := p.writeSnapshot(&buf); err != nil {
		t.Fatal(err)
	}
	var data struct {
		Current, Done, Total int
		Tasks                []struct {
			ID              int
			State, Priority string
			Notes           []string
		}
	}
	if err := json.Unmarshal(buf.Bytes(), &data); err != nil {
		t.Fatal(err)
	}
	if data.Current != 3 || data.Done != 1 || data.Total != 1 || len(data.Tasks) != 2 ||
		data.Tasks[1].ID != 3 || data.Tasks[0].State != defaultState ||
		data.Tasks[1].Priority != defaultPriority || data.Tasks[1].Notes[2] != "third" {
		t.Fatalf("unexpected snapshot: %+v", data)
	}
	for _, excluded := range []string{"removed", "sigma", "example-"} {
		if bytes.Contains(buf.Bytes(), []byte(excluded)) {
			t.Errorf("found %q in snapshot", excluded)
		}
	}
	if p.Sigma == nil || p.Tasks[1].Title != "removed" || p.Tasks[2].Priority != "" {
		t.Fatal("snapshot changed the plan")
	}
}
