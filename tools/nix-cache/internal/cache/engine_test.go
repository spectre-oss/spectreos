package cache

import (
	"bytes"
	"context"
	"encoding/json"
	"net/http"
	"net/http/httptest"
	"path/filepath"
	"strings"
	"testing"

	"github.com/spectre-oss/spectreos/tools/nix-cache/internal/config"
	"github.com/spectre-oss/spectreos/tools/nix-cache/internal/db"
	"github.com/spectre-oss/spectreos/tools/nix-cache/internal/nix"
	"github.com/spectre-oss/spectreos/tools/nix-cache/internal/r2"
)

const (
	hUpstream = "00000000000000000000000000000001"
	hKernel   = "00000000000000000000000000000002"
	hWispV1   = "00000000000000000000000000000003"
	hWispV2   = "00000000000000000000000000000004"
	hOSV1     = "00000000000000000000000000000005"
	hOSV2     = "00000000000000000000000000000006"
	hDupA     = "00000000000000000000000000000007"
	hDupB     = "00000000000000000000000000000008"
)

func sp(hash, name string) string {
	return "/nix/store/" + hash + "-" + name
}

func newTestHarness(t *testing.T, upstreamHashes map[string]bool) (*Engine, *r2.MemoryStore, *int64) {
	t.Helper()

	sec, _, err := nix.GenerateKeyPair("cache.spectre.foo-1")
	if err != nil {
		t.Fatalf("GenerateKeyPair: %v", err)
	}
	key, err := nix.ParseSecretKey(sec)
	if err != nil {
		t.Fatalf("ParseSecretKey: %v", err)
	}

	srv := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		h := strings.TrimSuffix(strings.TrimPrefix(r.URL.Path, "/"), ".narinfo")
		if upstreamHashes[h] {
			w.WriteHeader(http.StatusOK)
			return
		}
		w.WriteHeader(http.StatusNotFound)
	}))
	t.Cleanup(srv.Close)

	cfg := &config.Config{
		R2: config.R2Config{
			Bucket:    "spectreos-nix-cache",
			Endpoint:  "https://example.r2.cloudflarestorage.com",
			PublicURL: "https://cache.spectre.foo",
		},
		Signing: config.SigningConfig{
			KeyName:   "cache.spectre.foo-1",
			SecretKey: sec,
		},
		Cache: config.CacheConfig{
			StoreDir:             "/nix/store",
			Priority:             30,
			Compression:          "zstd",
			UpstreamSubstituters: []string{srv.URL},
			GCGraceDays:          7,
			DefaultKeepReleases:  2,
			Concurrency:          2,
		},
	}

	dbPath := filepath.Join(t.TempDir(), "state.db")
	store, err := db.Open(dbPath)
	if err != nil {
		t.Fatalf("db.Open: %v", err)
	}
	t.Cleanup(func() { _ = store.Close() })

	mem := r2.NewMemoryStore()
	now := int64(1_700_000_000)

	eng := NewEngine(cfg, store, mem, key)
	eng.Now = func() int64 { return now }
	eng.DumpNAR = func(_ context.Context, _ string, storePath string) (*nix.CompressedNAR, error) {
		// Produce identical content for DupA & DupB to exercise content-addressed dedup & refcounting!
		payload := "nar-bytes-for:" + storePath
		if strings.Contains(storePath, hDupA) || strings.Contains(storePath, hDupB) {
			payload = "identical-shared-nar-content"
		}
		return nix.CompressNARReader(bytes.NewBufferString(payload))
	}
	return eng, mem, &now
}

func TestIncrementalDiffPushChannelAndGC(t *testing.T) {
	ctx := context.Background()
	eng, mem, now := newTestHarness(t, map[string]bool{hUpstream: true})

	pUpstream := sp(hUpstream, "glibc-2.40")
	pKernel := sp(hKernel, "spectre-kernel-p4a-6.12")
	pWisp1 := sp(hWispV1, "wisp-0.1.0")
	pWisp2 := sp(hWispV2, "wisp-0.1.1")
	pOS1 := sp(hOSV1, "spectre-p4a-toplevel-v1")
	pOS2 := sp(hOSV2, "spectre-p4a-toplevel-v2")

	// Mock closure resolver: v1 depends on kernel + wisp1 + glibc; v2 swaps ONLY wisp2 + toplevel2!
	eng.ResolveClosure = func(_ context.Context, _ string, targets []string) ([]string, []nix.PathInfo, error) {
		switch targets[0] {
		case pOS1:
			return []string{pOS1}, []nix.PathInfo{
				{StorePath: pUpstream, StoreHash: hUpstream, NarSize: 5000},
				{StorePath: pKernel, StoreHash: hKernel, NarSize: 20000, References: []string{pUpstream}},
				{StorePath: pWisp1, StoreHash: hWispV1, NarSize: 4000, References: []string{pUpstream}},
				{StorePath: pOS1, StoreHash: hOSV1, NarSize: 1000, References: []string{pKernel, pWisp1, pUpstream}},
			}, nil
		case pOS2:
			return []string{pOS2}, []nix.PathInfo{
				{StorePath: pUpstream, StoreHash: hUpstream, NarSize: 5000},
				{StorePath: pKernel, StoreHash: hKernel, NarSize: 20000, References: []string{pUpstream}},
				{StorePath: pWisp2, StoreHash: hWispV2, NarSize: 4100, References: []string{pUpstream}},
				{StorePath: pOS2, StoreHash: hOSV2, NarSize: 1050, References: []string{pKernel, pWisp2, pUpstream}},
			}, nil
		default:
			t.Fatalf("unexpected target %q", targets[0])
			return nil, nil, nil
		}
	}

	// 1. Diff before first push: 1 upstream (glibc), 3 need upload (kernel, wisp1, os1).
	diff1, err := eng.Diff(ctx, DiffOptions{Targets: []string{pOS1}})
	if err != nil {
		t.Fatalf("Diff v1: %v", err)
	}
	if len(diff1.UpstreamCached) != 1 || len(diff1.NeedsUpload) != 3 || len(diff1.AlreadyCached) != 0 {
		t.Fatalf("unexpected diff1: cached=%d upstream=%d needs=%d", len(diff1.AlreadyCached), len(diff1.UpstreamCached), len(diff1.NeedsUpload))
	}

	// 2. Push v1 + publish channel `p4a-stable`.
	push1, err := eng.Push(ctx, PushOptions{
		Targets:        []string{pOS1},
		App:            "spectre-p4a",
		Version:        "v1",
		Arch:           "aarch64-linux",
		PublishChannel: "p4a-stable",
	})
	if err != nil {
		t.Fatalf("Push v1: %v", err)
	}
	if push1.UploadedCount != 3 || push1.SkippedUpstream != 1 || push1.SkippedCached != 0 {
		t.Fatalf("unexpected push1: %+v", push1)
	}

	// Verify upload ordering: every `nar/*.nar.zst` must be uploaded BEFORE its matching `.narinfo`.
	narPos := map[string]int{}
	infoPos := map[string]int{}
	for idx, key := range mem.Puts {
		if strings.HasPrefix(key, "nar/") {
			narPos[key] = idx
		}
		if strings.HasSuffix(key, ".narinfo") {
			infoPos[key] = idx
		}
	}
	for _, h := range []string{hKernel, hWispV1, hOSV1} {
		rec, err := eng.DB.GetStorePath(ctx, h)
		if err != nil || rec == nil {
			t.Fatalf("missing sqlite record for %s", h)
		}
		if narPos[rec.NarKey] >= infoPos[h+".narinfo"] {
			t.Fatalf("narinfo %s uploaded before nar blob %s", h, rec.NarKey)
		}
		// Verify signature on the uploaded .narinfo!
		rawInfo, _, ok, _ := mem.GetBytes(ctx, h+".narinfo")
		if !ok || !strings.Contains(string(rawInfo), "Sig: cache.spectre.foo-1:") {
			t.Fatalf("missing valid Sig in %s.narinfo: %s", h, string(rawInfo))
		}
	}

	// Verify channel manifest on R2.
	chBytes, _, ok, _ := mem.GetBytes(ctx, "channels/p4a-stable.json")
	if !ok {
		t.Fatalf("expected channels/p4a-stable.json on R2")
	}
	var chManifest ChannelManifest
	if err := json.Unmarshal(chBytes, &chManifest); err != nil {
		t.Fatalf("unmarshal channel manifest: %v", err)
	}
	if chManifest.Toplevel != pOS1 || chManifest.Version != "v1" {
		t.Fatalf("unexpected channel manifest: %+v", chManifest)
	}

	// 3. Re-diff v1: 0 new layers!
	diff1Again, err := eng.Diff(ctx, DiffOptions{Targets: []string{pOS1}})
	if err != nil {
		t.Fatalf("Diff v1 again: %v", err)
	}
	if len(diff1Again.NeedsUpload) != 0 || len(diff1Again.AlreadyCached) != 3 || len(diff1Again.UpstreamCached) != 1 {
		t.Fatalf("expected 0 needs upload on repeat diff: %+v", diff1Again)
	}

	// 4. Incremental v2 push: ONLY wisp2 and os2 upload (kernel + glibc are reused!).
	*now += 100
	push2, err := eng.Push(ctx, PushOptions{
		Targets:        []string{pOS2},
		App:            "spectre-p4a",
		Version:        "v2",
		Arch:           "aarch64-linux",
		AutoRetire:     true,
		KeepLast:       1, // retire v1 immediately
		PublishChannel: "p4a-stable",
	})
	if err != nil {
		t.Fatalf("Push v2: %v", err)
	}
	if push2.UploadedCount != 2 || push2.SkippedCached != 1 || push2.SkippedUpstream != 1 || push2.RetiredRoots != 1 {
		t.Fatalf("unexpected incremental push2: %+v", push2)
	}

	// 5. Verify local + remote integrity before GC.
	ver, err := eng.Verify(ctx, true, 2)
	if err != nil {
		t.Fatalf("Verify: %v", err)
	}
	if !ver.OK || ver.CheckedLivePaths != 3 { // kernel, wisp2, os2 are live (wisp1 & os1 are dead)
		t.Fatalf("unexpected verify: %+v", ver)
	}

	// 6. GC right away (within 7-day grace period): should delete 0 paths!
	gcEarly, err := eng.GC(ctx, GCOptions{GraceDays: 7})
	if err != nil {
		t.Fatalf("GC early: %v", err)
	}
	if gcEarly.DeadPaths != 0 {
		t.Fatalf("expected 0 dead paths inside grace period, got %+v", gcEarly)
	}

	// Inject an untracked orphan object on R2 to test `--reconcile-r2`.
	_, _ = mem.PutBytes(ctx, "nar/orphan123.nar.zst", []byte("junk"), r2.PutOptions{})
	_, _ = mem.PutBytes(ctx, "zzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzz.narinfo", []byte("junk"), r2.PutOptions{})

	// 7. Advance clock past grace period (8 days) and run GC with --reconcile-r2.
	*now += 8 * 86400
	mem.Deletes = nil
	gcRun, err := eng.GC(ctx, GCOptions{GraceDays: 7, ReconcileR2: true})
	if err != nil {
		t.Fatalf("GC execute: %v", err)
	}
	if gcRun.DeletedNarInfos != 2 || gcRun.DeletedNars != 2 || gcRun.OrphansDeleted != 2 {
		t.Fatalf("unexpected gcRun: %+v", gcRun)
	}

	// Confirm kernel, wisp2, os2, nix-cache-info, and channels/p4a-stable.json all survived!
	for _, mustExist := range []string{
		NixCacheInfoKey,
		"channels/p4a-stable.json",
		hKernel + ".narinfo",
		hWispV2 + ".narinfo",
		hOSV2 + ".narinfo",
	} {
		if _, ok, _ := mem.Head(ctx, mustExist); !ok {
			t.Fatalf("expected protected/live key %q to survive GC", mustExist)
		}
	}
	// Confirm wisp1 and os1 were deleted, and `.narinfo` was deleted BEFORE its `nar/*.nar.zst`!
	if _, ok, _ := mem.Head(ctx, hWispV1+".narinfo"); ok {
		t.Fatalf("expected retired %s.narinfo to be deleted", hWispV1)
	}
	if len(mem.Deletes) < 4 || !strings.HasSuffix(mem.Deletes[0], ".narinfo") {
		t.Fatalf("expected .narinfo deleted before nar blob; delete sequence: %v", mem.Deletes)
	}
}

func TestSharedNarKeyRefcountAndBackupRestore(t *testing.T) {
	ctx := context.Background()
	eng, mem, now := newTestHarness(t, nil)

	pA := sp(hDupA, "dup-a")
	pB := sp(hDupB, "dup-b")
	eng.ResolveClosure = func(_ context.Context, _ string, targets []string) ([]string, []nix.PathInfo, error) {
		switch targets[0] {
		case pA:
			return []string{pA}, []nix.PathInfo{{StorePath: pA, StoreHash: hDupA, NarSize: 28}}, nil
		case pB:
			return []string{pB}, []nix.PathInfo{{StorePath: pB, StoreHash: hDupB, NarSize: 28}}, nil
		default:
			t.Fatalf("unexpected target %q", targets[0])
			return nil, nil, nil
		}
	}

	// Push A, then Push B (identical NAR content => B should deduplicate the NAR blob upload!).
	if _, err := eng.Push(ctx, PushOptions{Targets: []string{pA}, App: "a", Version: "1", Arch: "x86_64-linux"}); err != nil {
		t.Fatalf("Push A: %v", err)
	}
	resB, err := eng.Push(ctx, PushOptions{Targets: []string{pB}, App: "b", Version: "1", Arch: "x86_64-linux"})
	if err != nil {
		t.Fatalf("Push B: %v", err)
	}
	if resB.DeduplicatedNARs != 1 {
		t.Fatalf("expected 1 deduplicated NAR upload for identical content, got %+v", resB)
	}

	recA, _ := eng.DB.GetStorePath(ctx, hDupA)
	recB, _ := eng.DB.GetStorePath(ctx, hDupB)
	if recA.NarKey != recB.NarKey {
		t.Fatalf("expected identical NarKey, got %s vs %s", recA.NarKey, recB.NarKey)
	}

	// Retire A only, run GC with grace-days=0: A's .narinfo must be deleted,
	// BUT the shared nar_key MUST remain on R2 because B is still live!
	if _, err := eng.DB.RetireByVersion(ctx, "a", "1", "x86_64-linux", false, *now); err != nil {
		t.Fatalf("Retire A: %v", err)
	}
	gcRes, err := eng.GC(ctx, GCOptions{GraceDays: 0})
	if err != nil {
		t.Fatalf("GC: %v", err)
	}
	if gcRes.DeletedNarInfos != 1 || gcRes.DeletedNars != 0 || gcRes.SharedNarsKept != 1 {
		t.Fatalf("expected shared NAR to be kept: %+v", gcRes)
	}
	if _, ok, _ := mem.Head(ctx, recB.NarKey); !ok {
		t.Fatalf("shared NAR blob %s was wrongly deleted!", recB.NarKey)
	}

	// Test BackupDB to R2 + RestoreDB into a fresh path.
	backup, err := eng.BackupDB(ctx, BackupOptions{ToR2: true})
	if err != nil {
		t.Fatalf("BackupDB: %v", err)
	}
	if backup.RemoteKey != RemoteDBKey || backup.CompressedBytes == 0 {
		t.Fatalf("unexpected backup result: %+v", backup)
	}

	restoredPath := filepath.Join(t.TempDir(), "restored.db")
	restored, err := RestoreDB(ctx, mem, restoredPath, false)
	if err != nil {
		t.Fatalf("RestoreDB: %v", err)
	}
	if restored.RestoredBytes == 0 {
		t.Fatalf("expected non-zero restored DB")
	}

	reopened, err := db.Open(restoredPath)
	if err != nil {
		t.Fatalf("open restored DB: %v", err)
	}
	defer reopened.Close()
	gotB, err := reopened.GetStorePath(ctx, hDupB)
	if err != nil || gotB == nil || gotB.NarKey != recB.NarKey {
		t.Fatalf("restored DB missing live record B: %+v, err=%v", gotB, err)
	}
}

func TestBuildLayersCrossPortReuseAndGC(t *testing.T) {
	ctx := context.Background()
	eng, mem, now := newTestHarness(t, map[string]bool{hUpstream: true})

	const (
		hBuildLib = "00000000000000000000000000000010"
		hP4aImg   = "00000000000000000000000000000011"
		hF1Img    = "00000000000000000000000000000012"
		hWipDrv   = "00000000000000000000000000000013"
	)
	pUp := sp(hUpstream, "glibc-2.40")
	pLib := sp(hBuildLib, "webkitgtk-6.0-dev")
	pP4a := sp(hP4aImg, "spectre-p4a-toplevel")
	pF1 := sp(hF1Img, "spectre-f1-toplevel")
	pWipDrv := sp(hWipDrv, "spectre-p4a-wip.drv")

	// Neither p4a nor f1 has a runtime reference to pLib, ONLY a build-time dependency!
	eng.ResolveBuildClosure = func(_ context.Context, _ string, targets []string) ([]string, []nix.PathInfo, []nix.PathInfo, error) {
		switch targets[0] {
		case pP4a:
			return []string{pP4a},
				[]nix.PathInfo{{StorePath: pP4a, StoreHash: hP4aImg, NarSize: 1000}},
				[]nix.PathInfo{
					{StorePath: pLib, StoreHash: hBuildLib, NarSize: 9000, References: []string{pUp}},
					{StorePath: pUp, StoreHash: hUpstream, NarSize: 5000},
				},
				nil
		case pF1:
			return []string{pF1},
				[]nix.PathInfo{{StorePath: pF1, StoreHash: hF1Img, NarSize: 1200}},
				[]nix.PathInfo{
					{StorePath: pLib, StoreHash: hBuildLib, NarSize: 9000, References: []string{pUp}},
					{StorePath: pUp, StoreHash: hUpstream, NarSize: 5000},
				},
				nil
		case pWipDrv:
			// Simulate a failed/partial build where only the build-time library finished!
			return []string{pWipDrv},
				nil,
				[]nix.PathInfo{{StorePath: pLib, StoreHash: hBuildLib, NarSize: 9000, References: []string{pUp}}},
				nil
		default:
			t.Fatalf("unexpected target %q", targets[0])
			return nil, nil, nil, nil
		}
	}

	// 1. Push p4a with --include-build-deps: uploads BOTH pP4a AND build-time pLib (skips upstream pUp).
	resP4a, err := eng.Push(ctx, PushOptions{
		Targets:          []string{pP4a},
		App:              "spectre-p4a",
		Version:          "v1",
		Arch:             "aarch64-linux",
		IncludeBuildDeps: true,
	})
	if err != nil {
		t.Fatalf("Push p4a: %v", err)
	}
	if resP4a.UploadedCount != 2 || resP4a.BuildLayers != 2 || resP4a.SkippedUpstream != 1 {
		t.Fatalf("unexpected resP4a: %+v", resP4a)
	}

	// 2. Push f1 with --include-build-deps: REUSES build-time pLib from R2 (uploads only pF1!).
	resF1, err := eng.Push(ctx, PushOptions{
		Targets:          []string{pF1},
		App:              "spectre-f1",
		Version:          "v1",
		Arch:             "aarch64-linux",
		IncludeBuildDeps: true,
	})
	if err != nil {
		t.Fatalf("Push f1: %v", err)
	}
	if resF1.UploadedCount != 1 || resF1.SkippedCached != 1 || resF1.SkippedUpstream != 1 {
		t.Fatalf("expected f1 to reuse pLib from p4a: %+v", resF1)
	}

	// 3. Retire p4a only + GC(grace=0): pP4a is deleted, but pLib MUST stay alive for f1!
	if _, err := eng.DB.RetireByVersion(ctx, "spectre-p4a", "v1", "aarch64-linux", false, *now); err != nil {
		t.Fatalf("retire p4a: %v", err)
	}
	gc1, err := eng.GC(ctx, GCOptions{GraceDays: 0})
	if err != nil {
		t.Fatalf("gc1: %v", err)
	}
	if gc1.DeletedNarInfos != 1 {
		t.Fatalf("expected only pP4a deleted, got %+v", gc1)
	}
	if _, ok, _ := mem.Head(ctx, hBuildLib+".narinfo"); !ok {
		t.Fatalf("shared build layer %s was deleted while f1 still needed it!", hBuildLib)
	}

	// 4. Push partial `.drv` WIP root & verify graph integrity passes (no false positive on `.drv`).
	if _, err := eng.Push(ctx, PushOptions{
		Targets:          []string{pWipDrv},
		App:              "spectre-p4a-wip",
		Version:          "wip-1",
		Arch:             "aarch64-linux",
		IncludeBuildDeps: true,
	}); err != nil {
		t.Fatalf("Push wip drv: %v", err)
	}
	ver, err := eng.Verify(ctx, true, 2)
	if err != nil || !ver.OK {
		t.Fatalf("Verify failed with .drv root: ver=%+v err=%v", ver, err)
	}

	// 5. Retire both f1 and wip root + GC(grace=0): NOW pF1 and pLib both become dead and are reclaimed!
	_, _ = eng.DB.RetireByVersion(ctx, "spectre-f1", "v1", "aarch64-linux", false, *now)
	_, _ = eng.DB.RetireByVersion(ctx, "spectre-p4a-wip", "wip-1", "aarch64-linux", false, *now)
	gc2, err := eng.GC(ctx, GCOptions{GraceDays: 0})
	if err != nil {
		t.Fatalf("gc2: %v", err)
	}
	if gc2.DeletedNarInfos != 2 {
		t.Fatalf("expected both pF1 and pLib reclaimed after all owners retired, got %+v", gc2)
	}
	if _, ok, _ := mem.Head(ctx, hBuildLib+".narinfo"); ok {
		t.Fatalf("expected pLib to be deleted after all owners retired")
	}
}

func TestBudgetKillSwitchAndMaxStorageCap(t *testing.T) {
	ctx := context.Background()
	eng, mem, _ := newTestHarness(t, nil)

	const hBig = "00000000000000000000000000000099"
	pBig := sp(hBig, "huge-layer")
	eng.ResolveClosure = func(_ context.Context, _ string, _ []string) ([]string, []nix.PathInfo, error) {
		return []string{pBig}, []nix.PathInfo{{StorePath: pBig, StoreHash: hBig, NarSize: 2_000_000_000}}, nil
	}

	// 1. Storage cap strictly blocks oversized push before touching R2.
	eng.Cfg.Cache.MaxStorageGB = 1.0
	if _, err := eng.Push(ctx, PushOptions{Targets: []string{pBig}, App: "test", Version: "1", Arch: "x86_64-linux"}); err == nil || !strings.Contains(err.Error(), "budget cap exceeded") {
		t.Fatalf("expected budget cap exceeded error, got: %v", err)
	}

	// 2. Kill-switch marker `_meta/budget-killed.json` strictly blocks all pushes.
	eng.Cfg.Cache.MaxStorageGB = 1100
	_, _ = mem.PutBytes(ctx, BudgetKilledKey, []byte(`{"killed":true,"reason":"test"}`), r2.PutOptions{})
	if _, err := eng.Push(ctx, PushOptions{Targets: []string{pBig}, App: "test", Version: "1", Arch: "x86_64-linux"}); err == nil || !strings.Contains(err.Error(), "kill-switch is ACTIVE") {
		t.Fatalf("expected kill-switch error, got: %v", err)
	}
}
