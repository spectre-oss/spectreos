package db

import (
	"context"
	"path/filepath"
	"testing"
)

func TestMarkAndSweepAndPinning(t *testing.T) {
	ctx := context.Background()
	st, err := Open(filepath.Join(t.TempDir(), "state.db"))
	if err != nil {
		t.Fatalf("Open: %v", err)
	}
	defer st.Close()

	// Build dependency graph:
	// root1 (v1) -> [h1 -> shared -> leaf]
	// root2 (v2) -> [h2 -> shared -> leaf]
	// orphan     -> [dead1]
	now := int64(1000)
	for _, item := range []struct {
		hash   string
		narKey string
		size   int64
	}{
		{"h1", "nar/h1.nar.zst", 100},
		{"h2", "nar/h2.nar.zst", 200},
		{"shared", "nar/shared.nar.zst", 300},
		{"leaf", "nar/leaf.nar.zst", 400},
		{"dead1", "nar/dead1.nar.zst", 500},
	} {
		if err := st.UpsertStorePath(ctx, StorePathRecord{
			StoreHash:  item.hash,
			StorePath:  "/nix/store/" + item.hash + "-pkg",
			NarKey:     item.narKey,
			FileSize:   item.size,
			Origin:     OriginUploaded,
			UploadedAt: now,
			LastSeenAt: now,
		}); err != nil {
			t.Fatalf("UpsertStorePath %s: %v", item.hash, err)
		}
	}
	_ = st.ReplaceRefs(ctx, "h1", []string{"shared"})
	_ = st.ReplaceRefs(ctx, "h2", []string{"shared"})
	_ = st.ReplaceRefs(ctx, "shared", []string{"leaf"})

	if _, err := st.RegisterRoot(ctx, RootRecord{
		App: "wisp", Version: "0.1.0", Arch: "aarch64-linux",
		RootStoreHash: "h1", RootStorePath: "/nix/store/h1-pkg", CreatedAt: 1000,
	}); err != nil {
		t.Fatal(err)
	}
	if _, err := st.RegisterRoot(ctx, RootRecord{
		App: "wisp", Version: "0.2.0", Arch: "aarch64-linux",
		RootStoreHash: "h2", RootStorePath: "/nix/store/h2-pkg", CreatedAt: 2000,
	}); err != nil {
		t.Fatal(err)
	}

	// Initially only `dead1` is dead.
	dead, err := st.FindDeadUploaded(ctx, 2000)
	if err != nil {
		t.Fatal(err)
	}
	if len(dead) != 1 || dead[0].StoreHash != "dead1" {
		t.Fatalf("expected only dead1, got %+v", dead)
	}

	// Retire older versions keeping last 1 (retires v0.1.0 -> h1 becomes dead, shared & leaf stay live via h2!).
	retired, err := st.RetireKeepLast(ctx, "wisp", "aarch64-linux", 1, false, 3000)
	if err != nil || retired != 1 {
		t.Fatalf("RetireKeepLast = %d, err=%v", retired, err)
	}
	dead, err = st.FindDeadUploaded(ctx, 3000)
	if err != nil {
		t.Fatal(err)
	}
	if len(dead) != 2 {
		t.Fatalf("expected 2 dead paths (dead1, h1), got %+v", dead)
	}

	// Grace period check: cutoff before last_seen_at (999) returns 0 dead candidates.
	deadGrace, err := st.FindDeadUploaded(ctx, 999)
	if err != nil || len(deadGrace) != 0 {
		t.Fatalf("expected grace period to protect paths, got %+v", deadGrace)
	}

	// Pinning v0.1.0 revives h1!
	if _, err := st.SetRootPinned(ctx, "wisp@0.1.0", true); err != nil {
		t.Fatal(err)
	}
	dead, err = st.FindDeadUploaded(ctx, 3000)
	if err != nil || len(dead) != 1 || dead[0].StoreHash != "dead1" {
		t.Fatalf("expected pinned root to protect h1, got %+v", dead)
	}
}
