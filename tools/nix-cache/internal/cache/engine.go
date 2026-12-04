package cache

import (
	"bytes"
	"context"
	"encoding/json"
	"fmt"
	"io"
	"os"
	"path/filepath"
	"runtime"
	"sort"
	"strings"
	"sync"
	"time"

	"github.com/klauspost/compress/zstd"

	"github.com/spectre-oss/spectreos/tools/nix-cache/internal/config"
	"github.com/spectre-oss/spectreos/tools/nix-cache/internal/db"
	"github.com/spectre-oss/spectreos/tools/nix-cache/internal/nix"
	"github.com/spectre-oss/spectreos/tools/nix-cache/internal/r2"
)

const (
	NixCacheInfoKey = "nix-cache-info"
	RemoteDBKey     = "_meta/state.db.zst"
	BudgetKilledKey = "_meta/budget-killed.json"
	ChannelPrefix   = "channels/"
)

// Engine orchestrates Nix closure inspection, signing, R2 uploads, SQLite state tracking,
// channel publishing, mark-and-sweep GC, verification, and DB snapshots.
type Engine struct {
	Cfg      *config.Config
	DB       *db.Store
	R2       r2.ObjectStore
	Key      *nix.SigningKey
	Upstream *nix.UpstreamChecker
	Now      func() int64
	Log      io.Writer

	// Injectable Nix CLI hooks (defaulting to real `nix` / `nix-store` subprocesses).
	ResolveClosure      func(ctx context.Context, storeRoot string, targets []string) ([]string, []nix.PathInfo, error)
	ResolveBuildClosure func(ctx context.Context, storeRoot string, targets []string) ([]string, []nix.PathInfo, []nix.PathInfo, error)
	DumpNAR             func(ctx context.Context, storeRoot string, storePath string) (*nix.CompressedNAR, error)
}

func NewEngine(cfg *config.Config, store *db.Store, objectStore r2.ObjectStore, key *nix.SigningKey) *Engine {
	return &Engine{
		Cfg:                 cfg,
		DB:                  store,
		R2:                  objectStore,
		Key:                 key,
		Upstream:            nix.NewUpstreamChecker(cfg.Cache.UpstreamSubstituters),
		Now:                 db.NowUnix,
		Log:                 os.Stderr,
		ResolveClosure:      nix.ResolveClosure,
		ResolveBuildClosure: nix.ResolveBuildClosure,
		DumpNAR:             nix.DumpAndCompressNAR,
	}
}

func (e *Engine) now() int64 {
	if e.Now != nil {
		return e.Now()
	}
	return db.NowUnix()
}

func (e *Engine) concurrency(override int) int {
	if override > 0 {
		return override
	}
	if e.Cfg != nil && e.Cfg.Cache.Concurrency > 0 {
		return e.Cfg.Cache.Concurrency
	}
	return 6
}

func DefaultNixArch() string {
	switch runtime.GOARCH {
	case "amd64":
		return "x86_64-linux"
	case "arm64":
		return "aarch64-linux"
	default:
		return runtime.GOARCH + "-linux"
	}
}

// Init uploads the `nix-cache-info` descriptor to R2.
func (e *Engine) Init(ctx context.Context) error {
	content := fmt.Sprintf(
		"StoreDir: %s\nWantMassQuery: 1\nPriority: %d\n",
		e.Cfg.Cache.StoreDir,
		e.Cfg.Cache.Priority,
	)
	_, err := e.R2.PutBytes(ctx, NixCacheInfoKey, []byte(content), r2.PutOptions{
		ContentType:  "text/x-nix-cache-info",
		CacheControl: "public, max-age=300",
	})
	return err
}

func (e *Engine) ensureCacheInfo(ctx context.Context) error {
	_, found, err := e.R2.Head(ctx, NixCacheInfoKey)
	if err != nil {
		return err
	}
	if found {
		return nil
	}
	return e.Init(ctx)
}

type DiffOptions struct {
	Targets          []string
	StoreRoot        string
	NoDeps           bool
	IncludeBuildDeps bool
	IncludeUpstream  bool
	Concurrency      int
}

type DiffEntry struct {
	StorePath   string `json:"store_path"`
	StoreHash   string `json:"store_hash"`
	NarSize     int64  `json:"nar_size"`
	LayerKind   string `json:"layer_kind,omitempty"`
	UpstreamURL string `json:"upstream_url,omitempty"`
}

type DiffReport struct {
	Roots                []string    `json:"roots"`
	AlreadyCached        []DiffEntry `json:"already_cached"`
	UpstreamCached       []DiffEntry `json:"upstream_cached"`
	NeedsUpload          []DiffEntry `json:"needs_upload"`
	TotalClosurePaths    int         `json:"total_closure_paths"`
	RuntimeClosurePaths  int         `json:"runtime_closure_paths"`
	BuildLayerPaths      int         `json:"build_layer_paths"`
	TotalClosureNarBytes int64       `json:"total_closure_nar_bytes"`
	NewNarBytes          int64       `json:"new_nar_bytes"`
}

// Diff inspects the closure of targets and classifies every store path into:
// already cached on R2 (tracked in state.db), available on upstream substituters,
// or new delta layers that need to be uploaded.
func (e *Engine) Diff(ctx context.Context, opts DiffOptions) (*DiffReport, error) {
	roots, runtimePaths, buildPaths, err := e.resolveTargets(ctx, opts.StoreRoot, opts.Targets, opts.NoDeps, opts.IncludeBuildDeps)
	if err != nil {
		return nil, err
	}
	closure, kindByHash := combineLayers(runtimePaths, buildPaths)

	report := &DiffReport{
		Roots:               roots,
		TotalClosurePaths:   len(closure),
		RuntimeClosurePaths: len(runtimePaths),
		BuildLayerPaths:     len(buildPaths),
	}

	var unknown []nix.PathInfo
	for _, info := range closure {
		report.TotalClosureNarBytes += info.NarSize
		rec, err := e.DB.GetStorePath(ctx, info.StoreHash)
		if err != nil {
			return nil, fmt.Errorf("lookup %s in state.db: %w", info.StoreHash, err)
		}
		if rec != nil {
			if rec.Origin == db.OriginUploaded {
				report.AlreadyCached = append(report.AlreadyCached, DiffEntry{
					StorePath: info.StorePath,
					StoreHash: info.StoreHash,
					NarSize:   info.NarSize,
					LayerKind: kindByHash[info.StoreHash],
				})
				continue
			}
			if rec.Origin == db.OriginUpstreamSkipped && !opts.IncludeUpstream {
				report.UpstreamCached = append(report.UpstreamCached, DiffEntry{
					StorePath:   info.StorePath,
					StoreHash:   info.StoreHash,
					NarSize:     info.NarSize,
					LayerKind:   kindByHash[info.StoreHash],
					UpstreamURL: rec.UpstreamURL,
				})
				continue
			}
		}
		unknown = append(unknown, info)
	}

	upstreamHits, misses := e.checkUpstreamParallel(ctx, unknown, opts.IncludeUpstream, e.concurrency(opts.Concurrency))
	for _, hit := range upstreamHits {
		report.UpstreamCached = append(report.UpstreamCached, DiffEntry{
			StorePath:   hit.info.StorePath,
			StoreHash:   hit.info.StoreHash,
			NarSize:     hit.info.NarSize,
			LayerKind:   kindByHash[hit.info.StoreHash],
			UpstreamURL: hit.url,
		})
	}
	for _, info := range misses {
		report.NeedsUpload = append(report.NeedsUpload, DiffEntry{
			StorePath: info.StorePath,
			StoreHash: info.StoreHash,
			NarSize:   info.NarSize,
			LayerKind: kindByHash[info.StoreHash],
		})
		report.NewNarBytes += info.NarSize
	}

	sortDiffEntries(report.AlreadyCached)
	sortDiffEntries(report.UpstreamCached)
	sortDiffEntries(report.NeedsUpload)
	return report, nil
}

func sortDiffEntries(entries []DiffEntry) {
	sort.Slice(entries, func(i, j int) bool {
		return entries[i].StorePath < entries[j].StorePath
	})
}

type PushOptions struct {
	Targets          []string
	StoreRoot        string
	App              string
	Version          string
	Arch             string
	Pin              bool
	NoDeps           bool
	IncludeBuildDeps bool
	IncludeUpstream  bool
	AutoRetire       bool
	KeepLast         int
	PublishChannel   string
	DryRun           bool
	Concurrency      int
}

type PushReport struct {
	DryRun           bool     `json:"dry_run"`
	App              string   `json:"app"`
	Version          string   `json:"version"`
	Arch             string   `json:"arch"`
	Roots            []string `json:"roots"`
	TotalClosure     int      `json:"total_closure"`
	RuntimeClosure   int      `json:"runtime_closure"`
	BuildLayers      int      `json:"build_layers"`
	UploadedCount    int      `json:"uploaded_count"`
	UploadedBytes    int64    `json:"uploaded_bytes"`
	DeduplicatedNARs int      `json:"deduplicated_nars"`
	SkippedCached    int      `json:"skipped_cached"`
	SkippedUpstream  int      `json:"skipped_upstream"`
	RetiredRoots     int64    `json:"retired_roots"`
	PublishedChannel string   `json:"published_channel,omitempty"`
}

// Push resolves the closure, skips already-cached and upstream nixpkgs paths,
// compresses/signs/uploads only delta layers to R2, records the dependency graph
// and GC root(s) in SQLite, and optionally auto-retires old releases or publishes
// an OTA channel manifest.
func (e *Engine) Push(ctx context.Context, opts PushOptions) (*PushReport, error) {
	if len(opts.Targets) == 0 {
		return nil, fmt.Errorf("at least one store path, result symlink, or flake target is required")
	}
	if opts.Arch == "" {
		opts.Arch = DefaultNixArch()
	}
	if opts.DryRun {
		diff, err := e.Diff(ctx, DiffOptions{
			Targets:          opts.Targets,
			StoreRoot:        opts.StoreRoot,
			NoDeps:           opts.NoDeps,
			IncludeBuildDeps: opts.IncludeBuildDeps,
			IncludeUpstream:  opts.IncludeUpstream,
			Concurrency:      opts.Concurrency,
		})
		if err != nil {
			return nil, err
		}
		return &PushReport{
			DryRun:           true,
			App:              opts.App,
			Version:          opts.Version,
			Arch:             opts.Arch,
			Roots:            diff.Roots,
			TotalClosure:     diff.TotalClosurePaths,
			RuntimeClosure:   diff.RuntimeClosurePaths,
			BuildLayers:      diff.BuildLayerPaths,
			UploadedCount:    len(diff.NeedsUpload),
			UploadedBytes:    diff.NewNarBytes,
			SkippedCached:    len(diff.AlreadyCached),
			SkippedUpstream:  len(diff.UpstreamCached),
			PublishedChannel: opts.PublishChannel,
		}, nil
	}

	if strings.TrimSpace(opts.App) == "" {
		return nil, fmt.Errorf("--app is required for push")
	}
	if strings.TrimSpace(opts.Version) == "" {
		return nil, fmt.Errorf("--version is required for push")
	}

	unlock, err := AcquireLock(e.DB.Path())
	if err != nil {
		return nil, err
	}
	defer unlock()

	// Abort immediately if the Cloudflare R2 €20 budget kill-switch has tripped.
	if markerBytes, _, killed, err := e.R2.GetBytes(ctx, BudgetKilledKey); err != nil {
		return nil, fmt.Errorf("check budget kill-switch: %w", err)
	} else if killed {
		return nil, fmt.Errorf("R2 budget kill-switch is ACTIVE (%s); uploads blocked to stay within monthly budget: %s",
			BudgetKilledKey, strings.TrimSpace(string(markerBytes)))
	}

	if err := e.ensureCacheInfo(ctx); err != nil {
		return nil, fmt.Errorf("ensure nix-cache-info: %w", err)
	}

	roots, runtimePaths, buildPaths, err := e.resolveTargets(ctx, opts.StoreRoot, opts.Targets, opts.NoDeps, opts.IncludeBuildDeps)
	if err != nil {
		return nil, err
	}
	closure, _ := combineLayers(runtimePaths, buildPaths)
	if opts.PublishChannel != "" && len(roots) != 1 {
		return nil, fmt.Errorf("--publish-channel requires exactly 1 root target (got %d)", len(roots))
	}

	now := e.now()
	report := &PushReport{
		App:            opts.App,
		Version:        opts.Version,
		Arch:           opts.Arch,
		Roots:          roots,
		TotalClosure:   len(closure),
		RuntimeClosure: len(runtimePaths),
		BuildLayers:    len(buildPaths),
	}

	var unknown []nix.PathInfo
	for _, info := range closure {
		rec, err := e.DB.GetStorePath(ctx, info.StoreHash)
		if err != nil {
			return nil, fmt.Errorf("lookup %s in state.db: %w", info.StoreHash, err)
		}
		if rec != nil {
			if rec.Origin == db.OriginUploaded {
				if err := e.DB.TouchStorePath(ctx, info.StoreHash, now); err != nil {
					return nil, err
				}
				if err := e.DB.ReplaceRefs(ctx, info.StoreHash, extractRefHashes(info.References)); err != nil {
					return nil, err
				}
				report.SkippedCached++
				continue
			}
			if rec.Origin == db.OriginUpstreamSkipped && !opts.IncludeUpstream {
				if err := e.DB.TouchStorePath(ctx, info.StoreHash, now); err != nil {
					return nil, err
				}
				if err := e.DB.ReplaceRefs(ctx, info.StoreHash, extractRefHashes(info.References)); err != nil {
					return nil, err
				}
				report.SkippedUpstream++
				continue
			}
		}
		unknown = append(unknown, info)
	}

	workers := e.concurrency(opts.Concurrency)
	upstreamHits, toUpload := e.checkUpstreamParallel(ctx, unknown, opts.IncludeUpstream, workers)

	// Record newly discovered upstream-skipped paths in SQLite so future pushes skip them offline.
	for _, hit := range upstreamHits {
		if err := e.DB.UpsertStorePath(ctx, db.StorePathRecord{
			StoreHash:   hit.info.StoreHash,
			StorePath:   hit.info.StorePath,
			NarHash:     hit.info.NarHash,
			NarSize:     hit.info.NarSize,
			Deriver:     hit.info.Deriver,
			Origin:      db.OriginUpstreamSkipped,
			UpstreamURL: hit.url,
			UploadedAt:  now,
			LastSeenAt:  now,
		}); err != nil {
			return nil, fmt.Errorf("record upstream path %s: %w", hit.info.StoreHash, err)
		}
		if err := e.DB.ReplaceRefs(ctx, hit.info.StoreHash, extractRefHashes(hit.info.References)); err != nil {
			return nil, fmt.Errorf("record refs for %s: %w", hit.info.StoreHash, err)
		}
		report.SkippedUpstream++
	}

	// Upload missing delta paths in parallel, committing each path to SQLite immediately on completion.
	if len(toUpload) > 0 {
		// Enforce strict local storage ceiling so uploads cannot push monthly R2 storage cost past budget.
		if e.Cfg != nil && e.Cfg.Cache.MaxStorageGB > 0 {
			st, err := e.DB.Stats(ctx)
			if err != nil {
				return nil, fmt.Errorf("check current storage stats: %w", err)
			}
			var incomingBytes int64
			for _, item := range toUpload {
				incomingBytes += item.NarSize
			}
			currentBytes := st.LiveUploadedBytes + st.DeadUploadedBytes
			maxBytes := int64(e.Cfg.Cache.MaxStorageGB * 1e9)
			if currentBytes+incomingBytes > maxBytes {
				return nil, fmt.Errorf(
					"budget cap exceeded: current R2 tracked storage (%s) + incoming layers (~%s) exceeds max_storage_gb (%.1f GB); run `retire` and `gc` first",
					formatBytesPlain(currentBytes), formatBytesPlain(incomingBytes), e.Cfg.Cache.MaxStorageGB,
				)
			}
		}

		if workers > len(toUpload) {
			workers = len(toUpload)
		}
		ctxUpload, cancel := context.WithCancel(ctx)
		defer cancel()

		jobs := make(chan nix.PathInfo, len(toUpload))
		for _, item := range toUpload {
			jobs <- item
		}
		close(jobs)

		var (
			wg       sync.WaitGroup
			dbMu     sync.Mutex
			statMu   sync.Mutex
			firstErr error
		)

		setErr := func(err error) {
			statMu.Lock()
			if firstErr == nil {
				firstErr = err
				cancel()
			}
			statMu.Unlock()
		}

		for i := 0; i < workers; i++ {
			wg.Add(1)
			go func() {
				defer wg.Done()
				for info := range jobs {
					if ctxUpload.Err() != nil {
						return
					}
					uploadedBytes, dedup, err := e.uploadOnePath(ctxUpload, opts.StoreRoot, info, now, &dbMu)
					if err != nil {
						setErr(err)
						return
					}
					statMu.Lock()
					report.UploadedCount++
					report.UploadedBytes += uploadedBytes
					if dedup {
						report.DeduplicatedNARs++
					}
					statMu.Unlock()
				}
			}()
		}
		wg.Wait()
		if firstErr != nil {
			return nil, firstErr
		}
	}

	// Register GC root(s) after all closure paths are safely uploaded and tracked.
	runtimeHashes := make([]string, 0, len(runtimePaths))
	for _, p := range runtimePaths {
		runtimeHashes = append(runtimeHashes, p.StoreHash)
	}
	buildHashes := make([]string, 0, len(buildPaths))
	for _, p := range buildPaths {
		buildHashes = append(buildHashes, p.StoreHash)
	}

	registeredApps := map[string]struct{}{}
	nameCounts := map[string]int{}
	for _, rootPath := range roots {
		rootHash, err := nix.ExtractStoreHash(rootPath)
		if err != nil {
			return nil, err
		}
		appName := opts.App
		if len(roots) > 1 {
			label := storeLabelWithoutHash(rootPath)
			nameCounts[label]++
			if nameCounts[label] > 1 {
				label = fmt.Sprintf("%s-%d", label, nameCounts[label])
			}
			appName = fmt.Sprintf("%s#%s", opts.App, label)
		}
		rootID, err := e.DB.RegisterRoot(ctx, db.RootRecord{
			App:           appName,
			Version:       opts.Version,
			Arch:          opts.Arch,
			RootStoreHash: rootHash,
			RootStorePath: rootPath,
			Pinned:        opts.Pin,
			CreatedAt:     now,
		})
		if err != nil {
			return nil, fmt.Errorf("register root %s: %w", rootPath, err)
		}
		registeredApps[appName] = struct{}{}
		// Attach build layers (and runtime layers) so GC retains every build-time dependency
		// (libs, -dev headers, cross-compiled packages, vendor layers) while this root is active,
		// and cleanly reclaims them once the root is retired.
		if opts.IncludeBuildDeps {
			if err := e.DB.ReplaceRootLayers(ctx, rootID, runtimeHashes, buildHashes); err != nil {
				return nil, fmt.Errorf("record root layers for %s: %w", rootPath, err)
			}
		}
	}

	if opts.AutoRetire || opts.KeepLast > 0 {
		keep := opts.KeepLast
		if keep <= 0 {
			keep = e.Cfg.Cache.DefaultKeepReleases
		}
		for appName := range registeredApps {
			retired, err := e.DB.RetireKeepLast(ctx, appName, opts.Arch, keep, false, now)
			if err != nil {
				return nil, fmt.Errorf("auto-retire %s: %w", appName, err)
			}
			report.RetiredRoots += retired
		}
	}

	if opts.PublishChannel != "" {
		rootPath := roots[0]
		rootHash, err := nix.ExtractStoreHash(rootPath)
		if err != nil {
			return nil, err
		}
		if err := e.PublishChannel(ctx, db.ChannelRecord{
			Name:          opts.PublishChannel,
			App:           opts.App,
			Version:       opts.Version,
			Arch:          opts.Arch,
			RootStoreHash: rootHash,
			RootStorePath: rootPath,
			UpdatedAt:     now,
		}); err != nil {
			return nil, err
		}
		report.PublishedChannel = opts.PublishChannel
	}

	return report, nil
}

func (e *Engine) uploadOnePath(ctx context.Context, storeRoot string, info nix.PathInfo, now int64, dbMu *sync.Mutex) (int64, bool, error) {
	nar, err := e.DumpNAR(ctx, storeRoot, info.StorePath)
	if err != nil {
		return 0, false, fmt.Errorf("dump/compress %s: %w", info.StorePath, err)
	}
	defer nar.Cleanup()

	ni := nix.NarInfo{
		StorePath:   info.StorePath,
		URL:         nar.NarKey,
		Compression: e.Cfg.Cache.Compression,
		FileHash:    nar.FileHash,
		FileSize:    nar.FileSize,
		NarHash:     nar.NarHash,
		NarSize:     nar.NarSize,
		References:  info.References,
		Deriver:     info.Deriver,
	}
	ni.Sig = e.Key.Sign(ni)

	// Upload content-addressed NAR blob first (deduping if R2 already has the exact FileHash).
	_, exists, err := e.R2.Head(ctx, nar.NarKey)
	if err != nil {
		return 0, false, fmt.Errorf("head %s: %w", nar.NarKey, err)
	}
	dedup := exists
	var uploadedBytes int64
	if !exists {
		if _, err := e.R2.PutFile(ctx, nar.NarKey, nar.TempFile, nar.FileSize, r2.PutOptions{
			ContentType:  "application/x-nix-nar",
			CacheControl: "public, max-age=31536000, immutable",
		}); err != nil {
			return 0, false, fmt.Errorf("upload nar %s: %w", nar.NarKey, err)
		}
		uploadedBytes = nar.FileSize
	}

	// Publish `.narinfo` ONLY AFTER the `.nar.zst` blob exists on R2 so clients never see a dangling narinfo.
	narinfoKey := info.StoreHash + ".narinfo"
	if _, err := e.R2.PutBytes(ctx, narinfoKey, []byte(ni.Render()), r2.PutOptions{
		ContentType:  "text/x-nix-narinfo",
		CacheControl: "public, max-age=300",
	}); err != nil {
		return 0, false, fmt.Errorf("upload narinfo %s: %w", narinfoKey, err)
	}

	dbMu.Lock()
	defer dbMu.Unlock()
	if err := e.DB.UpsertStorePath(ctx, db.StorePathRecord{
		StoreHash:   info.StoreHash,
		StorePath:   info.StorePath,
		NarHash:     nar.NarHash,
		NarSize:     nar.NarSize,
		FileHash:    nar.FileHash,
		FileSize:    nar.FileSize,
		NarKey:      nar.NarKey,
		Compression: e.Cfg.Cache.Compression,
		Deriver:     info.Deriver,
		Signature:   ni.Sig,
		Origin:      db.OriginUploaded,
		UploadedAt:  now,
		LastSeenAt:  now,
	}); err != nil {
		return 0, false, fmt.Errorf("save store_path %s: %w", info.StoreHash, err)
	}
	if err := e.DB.ReplaceRefs(ctx, info.StoreHash, extractRefHashes(info.References)); err != nil {
		return 0, false, fmt.Errorf("save store_refs %s: %w", info.StoreHash, err)
	}
	return uploadedBytes, dedup, nil
}

type ChannelManifest struct {
	Channel       string `json:"channel"`
	App           string `json:"app"`
	Version       string `json:"version"`
	Arch          string `json:"arch"`
	Toplevel      string `json:"toplevel"`
	RootStoreHash string `json:"root_store_hash"`
	CacheURL      string `json:"cache_url,omitempty"`
	UpdatedAt     int64  `json:"updated_at"`
	UpdatedAtISO  string `json:"updated_at_iso"`
}

// PublishChannel uploads `channels/<name>.json` to R2 and records it in SQLite so
// SpectreOS devices can discover the latest OTA toplevel closure path.
func (e *Engine) PublishChannel(ctx context.Context, ch db.ChannelRecord) error {
	name := strings.TrimSpace(ch.Name)
	if name == "" || strings.Contains(name, "/") || strings.Contains(name, "..") {
		return fmt.Errorf("invalid channel name %q", ch.Name)
	}
	if ch.UpdatedAt == 0 {
		ch.UpdatedAt = e.now()
	}
	manifest := ChannelManifest{
		Channel:       name,
		App:           ch.App,
		Version:       ch.Version,
		Arch:          ch.Arch,
		Toplevel:      ch.RootStorePath,
		RootStoreHash: ch.RootStoreHash,
		CacheURL:      e.Cfg.R2.PublicURL,
		UpdatedAt:     ch.UpdatedAt,
		UpdatedAtISO:  time.Unix(ch.UpdatedAt, 0).UTC().Format(time.RFC3339),
	}
	payload, err := json.MarshalIndent(manifest, "", "  ")
	if err != nil {
		return err
	}
	payload = append(payload, '\n')

	key := ChannelPrefix + name + ".json"
	if _, err := e.R2.PutBytes(ctx, key, payload, r2.PutOptions{
		ContentType:  "application/json",
		CacheControl: "no-cache, max-age=60",
	}); err != nil {
		return fmt.Errorf("upload channel manifest %s: %w", key, err)
	}
	return e.DB.UpsertChannel(ctx, ch)
}

type SignResult struct {
	StorePath   string `json:"store_path"`
	StoreHash   string `json:"store_hash"`
	NarHash     string `json:"nar_hash"`
	NarSize     int64  `json:"nar_size"`
	Fingerprint string `json:"fingerprint"`
	Signature   string `json:"signature"`
}

// Sign computes canonical Nix Ed25519 signatures for one or more targets using the embedded key.
func (e *Engine) Sign(ctx context.Context, storeRoot string, targets []string, recursive bool) ([]SignResult, error) {
	_, items, err := e.resolveFiltered(ctx, storeRoot, targets, !recursive)
	if err != nil {
		return nil, err
	}
	results := make([]SignResult, 0, len(items))
	for _, info := range items {
		narHash := info.NarHash
		narSize := info.NarSize
		if narHash != "" {
			if norm, err := nix.NormalizeSHA256ToNixBase32(narHash); err == nil {
				narHash = norm
			} else {
				narHash = ""
			}
		}
		if narHash == "" || narSize == 0 {
			nar, err := e.DumpNAR(ctx, storeRoot, info.StorePath)
			if err != nil {
				return nil, fmt.Errorf("compute nar hash for %s: %w", info.StorePath, err)
			}
			narHash = nar.NarHash
			narSize = nar.NarSize
			nar.Cleanup()
		}
		ni := nix.NarInfo{
			StorePath:  info.StorePath,
			NarHash:    narHash,
			NarSize:    narSize,
			References: info.References,
		}
		sig := e.Key.Sign(ni)
		results = append(results, SignResult{
			StorePath:   info.StorePath,
			StoreHash:   info.StoreHash,
			NarHash:     narHash,
			NarSize:     narSize,
			Fingerprint: ni.Fingerprint(),
			Signature:   sig,
		})
	}
	return results, nil
}

type GCOptions struct {
	DryRun      bool
	GraceDays   int // < 0 means use cfg.Cache.GCGraceDays
	ReconcileR2 bool
}

type GCReport struct {
	DryRun          bool     `json:"dry_run"`
	GraceDays       int      `json:"grace_days"`
	DeadPaths       int64    `json:"dead_paths"`
	DeletedNarInfos int64    `json:"deleted_narinfos"`
	DeletedNars     int64    `json:"deleted_nars"`
	SharedNarsKept  int64    `json:"shared_nars_kept"`
	OrphansDeleted  int64    `json:"orphans_deleted"`
	ReclaimedBytes  int64    `json:"reclaimed_bytes"`
	DeadStorePaths  []string `json:"dead_store_paths,omitempty"`
	OrphanKeys      []string `json:"orphan_keys,omitempty"`
}

// GC performs mark-and-sweep garbage collection over unreachable store paths whose
// grace period has expired, always deleting `.narinfo` before `.nar.zst` and checking
// shared `nar_key` refcounts before removing any blob.
func (e *Engine) GC(ctx context.Context, opts GCOptions) (*GCReport, error) {
	if !opts.DryRun {
		unlock, err := AcquireLock(e.DB.Path())
		if err != nil {
			return nil, err
		}
		defer unlock()
	}

	graceDays := opts.GraceDays
	if graceDays < 0 {
		graceDays = e.Cfg.Cache.GCGraceDays
	}
	now := e.now()
	cutoff := now - int64(graceDays)*86400

	dead, err := e.DB.FindDeadUploaded(ctx, cutoff)
	if err != nil {
		return nil, fmt.Errorf("find dead store paths: %w", err)
	}

	report := &GCReport{
		DryRun:    opts.DryRun,
		GraceDays: graceDays,
		DeadPaths: int64(len(dead)),
	}

	// Build a local refcount map for dry-run accuracy when multiple dead paths share one nar_key.
	dryNarRemaining := map[string]int64{}
	if opts.DryRun {
		allUploaded, err := e.DB.ListUploadedPaths(ctx, false, false)
		if err != nil {
			return nil, err
		}
		for _, rec := range allUploaded {
			if rec.NarKey != "" {
				dryNarRemaining[rec.NarKey]++
			}
		}
	}

	for _, rec := range dead {
		report.DeadStorePaths = append(report.DeadStorePaths, rec.StorePath)
		if opts.DryRun {
			report.DeletedNarInfos++
			if rec.NarKey != "" {
				dryNarRemaining[rec.NarKey]--
				if dryNarRemaining[rec.NarKey] <= 0 {
					report.DeletedNars++
					report.ReclaimedBytes += rec.FileSize
				} else {
					report.SharedNarsKept++
				}
			}
			continue
		}

		// Step 1: Delete `.narinfo` first so clients immediately stop resolving this store path.
		if err := e.R2.Delete(ctx, rec.StoreHash+".narinfo"); err != nil {
			return nil, fmt.Errorf("delete narinfo %s: %w", rec.StoreHash, err)
		}
		report.DeletedNarInfos++

		// Step 2: Only delete the content-addressed `.nar.zst` blob if no other active path shares it.
		if rec.NarKey != "" {
			refs, err := e.DB.LiveNarKeyRefCount(ctx, rec.NarKey, rec.StoreHash)
			if err != nil {
				return nil, fmt.Errorf("check nar_key refcount %s: %w", rec.NarKey, err)
			}
			if refs == 0 {
				if err := e.R2.Delete(ctx, rec.NarKey); err != nil {
					return nil, fmt.Errorf("delete nar blob %s: %w", rec.NarKey, err)
				}
				report.DeletedNars++
				report.ReclaimedBytes += rec.FileSize
			} else {
				report.SharedNarsKept++
			}
		}

		// Step 3: Mark deleted in SQLite.
		if err := e.DB.MarkDeleted(ctx, rec.StoreHash, now); err != nil {
			return nil, fmt.Errorf("mark deleted %s: %w", rec.StoreHash, err)
		}
	}

	if opts.ReconcileR2 {
		objs, err := e.R2.ListKeys(ctx, "")
		if err != nil {
			return nil, fmt.Errorf("list R2 objects for reconcile: %w", err)
		}
		// Any non-deleted uploaded row in SQLite (live OR dead-still-in-grace-period) is tracked.
		trackedRows, err := e.DB.ListUploadedPaths(ctx, false, false)
		if err != nil {
			return nil, err
		}
		deadInDryRun := map[string]struct{}{}
		if opts.DryRun {
			for _, d := range dead {
				deadInDryRun[d.StoreHash] = struct{}{}
			}
		}
		trackedKeys := map[string]struct{}{}
		for _, rec := range trackedRows {
			if _, willDie := deadInDryRun[rec.StoreHash]; willDie {
				continue
			}
			trackedKeys[rec.StoreHash+".narinfo"] = struct{}{}
			if rec.NarKey != "" {
				trackedKeys[rec.NarKey] = struct{}{}
			}
		}

		var orphanNarInfos []r2.ObjectInfo
		var orphanOthers []r2.ObjectInfo
		for _, obj := range objs {
			if isProtectedKey(obj.Key) {
				continue
			}
			if _, ok := trackedKeys[obj.Key]; ok {
				continue
			}
			if strings.HasSuffix(obj.Key, ".narinfo") {
				orphanNarInfos = append(orphanNarInfos, obj)
			} else {
				orphanOthers = append(orphanOthers, obj)
			}
		}

		// Delete orphan `.narinfo` objects before orphan `nar/` blobs.
		orderedOrphans := append(orphanNarInfos, orphanOthers...)
		for _, obj := range orderedOrphans {
			report.OrphanKeys = append(report.OrphanKeys, obj.Key)
			report.OrphansDeleted++
			report.ReclaimedBytes += obj.Size
			if !opts.DryRun {
				if err := e.R2.Delete(ctx, obj.Key); err != nil {
					return nil, fmt.Errorf("delete orphan %s: %w", obj.Key, err)
				}
			}
		}
	}

	if !opts.DryRun {
		if err := e.DB.RecordGCRun(ctx, now, report.DeletedNarInfos, report.DeletedNars, report.ReclaimedBytes, report.OrphansDeleted); err != nil {
			return nil, fmt.Errorf("record gc run: %w", err)
		}
	}

	return report, nil
}

func isProtectedKey(key string) bool {
	return key == NixCacheInfoKey ||
		strings.HasPrefix(key, ChannelPrefix) ||
		strings.HasPrefix(key, "_meta/")
}

func formatBytesPlain(n int64) string {
	return fmt.Sprintf("%.2f GB", float64(n)/1e9)
}

type VerifyReport struct {
	OK                 bool     `json:"ok"`
	SQLiteIntegrityOK  bool     `json:"sqlite_integrity_ok"`
	MissingGraphHashes []string `json:"missing_graph_hashes,omitempty"`
	RemoteChecked      bool     `json:"remote_checked"`
	CheckedLivePaths   int      `json:"checked_live_paths"`
	MissingRemoteKeys  []string `json:"missing_remote_keys,omitempty"`
}

// Verify checks SQLite integrity, local dependency-graph completeness, and optionally
// verifies via R2 HEAD requests that every live `.narinfo`, `.nar.zst`, channel manifest,
// and `nix-cache-info` exists remotely.
func (e *Engine) Verify(ctx context.Context, remote bool, concurrency int) (*VerifyReport, error) {
	report := &VerifyReport{
		RemoteChecked: remote,
	}
	if err := e.DB.IntegrityCheck(ctx); err != nil {
		return nil, err
	}
	report.SQLiteIntegrityOK = true

	missingGraph, err := e.DB.CheckGraphIntegrity(ctx)
	if err != nil {
		return nil, fmt.Errorf("check graph integrity: %w", err)
	}
	report.MissingGraphHashes = missingGraph

	if remote {
		keysToCheck := []string{NixCacheInfoKey}
		live, err := e.DB.ListUploadedPaths(ctx, true, false)
		if err != nil {
			return nil, err
		}
		report.CheckedLivePaths = len(live)

		seenKeys := map[string]struct{}{NixCacheInfoKey: {}}
		addKey := func(k string) {
			if k == "" {
				return
			}
			if _, ok := seenKeys[k]; !ok {
				seenKeys[k] = struct{}{}
				keysToCheck = append(keysToCheck, k)
			}
		}
		for _, rec := range live {
			addKey(rec.StoreHash + ".narinfo")
			addKey(rec.NarKey)
		}
		channels, err := e.DB.ListChannels(ctx)
		if err != nil {
			return nil, err
		}
		for _, ch := range channels {
			addKey(ChannelPrefix + ch.Name + ".json")
		}

		workers := e.concurrency(concurrency)
		if workers > len(keysToCheck) {
			workers = len(keysToCheck)
		}
		jobs := make(chan string, len(keysToCheck))
		for _, k := range keysToCheck {
			jobs <- k
		}
		close(jobs)

		var (
			wg       sync.WaitGroup
			mu       sync.Mutex
			firstErr error
		)
		for i := 0; i < workers; i++ {
			wg.Add(1)
			go func() {
				defer wg.Done()
				for k := range jobs {
					_, found, err := e.R2.Head(ctx, k)
					if err != nil {
						mu.Lock()
						if firstErr == nil {
							firstErr = err
						}
						mu.Unlock()
						return
					}
					if !found {
						mu.Lock()
						report.MissingRemoteKeys = append(report.MissingRemoteKeys, k)
						mu.Unlock()
					}
				}
			}()
		}
		wg.Wait()
		if firstErr != nil {
			return nil, fmt.Errorf("remote verify: %w", firstErr)
		}
		sort.Strings(report.MissingRemoteKeys)
	}

	report.OK = report.SQLiteIntegrityOK && len(report.MissingGraphHashes) == 0 && len(report.MissingRemoteKeys) == 0
	return report, nil
}

type BackupOptions struct {
	OutputPath string
	ToR2       bool
	Force      bool
}

type BackupResult struct {
	LocalPath       string `json:"local_path,omitempty"`
	RemoteKey       string `json:"remote_key,omitempty"`
	RemoteETag      string `json:"remote_etag,omitempty"`
	RawBytes        int64  `json:"raw_bytes"`
	CompressedBytes int64  `json:"compressed_bytes"`
}

// BackupDB creates a consistent SQLite snapshot using `VACUUM INTO`, compresses it
// with zstd, and saves it locally and/or uploads it to `_meta/state.db.zst` on R2
// using ETag optimistic concurrency.
func (e *Engine) BackupDB(ctx context.Context, opts BackupOptions) (*BackupResult, error) {
	if opts.OutputPath == "" && !opts.ToR2 {
		return nil, fmt.Errorf("specify --output <path> and/or --to-r2")
	}

	tmpDir, err := os.MkdirTemp("", "spectre-db-backup-*")
	if err != nil {
		return nil, err
	}
	defer os.RemoveAll(tmpDir)

	snapPath := filepath.Join(tmpDir, "state.db")
	if err := e.DB.BackupToFile(ctx, snapPath); err != nil {
		return nil, fmt.Errorf("snapshot state.db: %w", err)
	}
	rawBytes, err := os.ReadFile(snapPath)
	if err != nil {
		return nil, err
	}

	var compBuf bytes.Buffer
	zw, err := zstd.NewWriter(&compBuf, zstd.WithEncoderLevel(zstd.SpeedDefault))
	if err != nil {
		return nil, err
	}
	if _, err := zw.Write(rawBytes); err != nil {
		_ = zw.Close()
		return nil, err
	}
	if err := zw.Close(); err != nil {
		return nil, err
	}
	compressed := compBuf.Bytes()

	res := &BackupResult{
		RawBytes:        int64(len(rawBytes)),
		CompressedBytes: int64(len(compressed)),
	}

	if opts.OutputPath != "" {
		if err := os.MkdirAll(filepath.Dir(opts.OutputPath), 0o700); err != nil {
			return nil, err
		}
		dataToWrite := rawBytes
		if strings.HasSuffix(opts.OutputPath, ".zst") {
			dataToWrite = compressed
		}
		if err := os.WriteFile(opts.OutputPath, dataToWrite, 0o600); err != nil {
			return nil, fmt.Errorf("write local backup %s: %w", opts.OutputPath, err)
		}
		res.LocalPath = opts.OutputPath
	}

	if opts.ToR2 {
		putOpts := r2.PutOptions{
			ContentType:  "application/zstd",
			CacheControl: "no-store",
		}
		if !opts.Force {
			if existing, found, err := e.R2.Head(ctx, RemoteDBKey); err != nil {
				return nil, fmt.Errorf("check existing remote db backup: %w", err)
			} else if found && existing.ETag != "" {
				putOpts.IfMatch = existing.ETag
			}
		}
		etag, err := e.R2.PutBytes(ctx, RemoteDBKey, compressed, putOpts)
		if err != nil {
			return nil, fmt.Errorf("upload %s to R2: %w", RemoteDBKey, err)
		}
		res.RemoteKey = RemoteDBKey
		res.RemoteETag = etag
	}

	return res, nil
}

type RestoreResult struct {
	DBPath          string `json:"db_path"`
	RemoteKey       string `json:"remote_key"`
	RemoteETag      string `json:"remote_etag"`
	RestoredBytes   int64  `json:"restored_bytes"`
	CompressedBytes int64  `json:"compressed_bytes"`
}

// RestoreDB downloads `_meta/state.db.zst` from R2, validates its SQLite integrity,
// and atomically replaces `dbPath`. Callers should NOT keep `dbPath` open while calling this.
func RestoreDB(ctx context.Context, objectStore r2.ObjectStore, dbPath string, force bool) (*RestoreResult, error) {
	if dbPath == "" || dbPath == ":memory:" {
		return nil, fmt.Errorf("cannot restore into %q", dbPath)
	}
	if !force {
		if st, err := os.Stat(dbPath); err == nil && st.Size() > 0 {
			return nil, fmt.Errorf("%s already exists; pass --force to overwrite it from R2", dbPath)
		}
	}

	unlock, err := AcquireLock(dbPath)
	if err != nil {
		return nil, err
	}
	defer unlock()

	compressed, etag, found, err := objectStore.GetBytes(ctx, RemoteDBKey)
	if err != nil {
		return nil, err
	}
	if !found {
		return nil, fmt.Errorf("remote backup %s not found in R2", RemoteDBKey)
	}

	zr, err := zstd.NewReader(bytes.NewReader(compressed))
	if err != nil {
		return nil, fmt.Errorf("init zstd decoder: %w", err)
	}
	raw, err := io.ReadAll(zr)
	zr.Close()
	if err != nil {
		return nil, fmt.Errorf("decompress remote state.db: %w", err)
	}

	dir := filepath.Dir(dbPath)
	if err := os.MkdirAll(dir, 0o700); err != nil {
		return nil, err
	}
	tmp, err := os.CreateTemp(dir, ".state.db.restore-*")
	if err != nil {
		return nil, err
	}
	tmpPath := tmp.Name()
	cleanupTmp := true
	defer func() {
		if cleanupTmp {
			_ = os.Remove(tmpPath)
			_ = os.Remove(tmpPath + "-wal")
			_ = os.Remove(tmpPath + "-shm")
		}
	}()

	if _, err := tmp.Write(raw); err != nil {
		_ = tmp.Close()
		return nil, err
	}
	if err := tmp.Chmod(0o600); err != nil {
		_ = tmp.Close()
		return nil, err
	}
	if err := tmp.Close(); err != nil {
		return nil, err
	}

	// Verify the restored SQLite file opens cleanly and passes PRAGMA integrity_check.
	checkDB, err := db.Open(tmpPath)
	if err != nil {
		return nil, fmt.Errorf("validate restored sqlite db: %w", err)
	}
	checkErr := checkDB.IntegrityCheck(ctx)
	_ = checkDB.Close()
	_ = os.Remove(tmpPath + "-wal")
	_ = os.Remove(tmpPath + "-shm")
	if checkErr != nil {
		return nil, checkErr
	}

	// Atomically swap into place and remove any stale WAL/SHM sidecars for the previous DB.
	_ = os.Remove(dbPath + "-wal")
	_ = os.Remove(dbPath + "-shm")
	if err := os.Rename(tmpPath, dbPath); err != nil {
		return nil, fmt.Errorf("replace %s: %w", dbPath, err)
	}
	cleanupTmp = false

	return &RestoreResult{
		DBPath:          dbPath,
		RemoteKey:       RemoteDBKey,
		RemoteETag:      etag,
		RestoredBytes:   int64(len(raw)),
		CompressedBytes: int64(len(compressed)),
	}, nil
}

func (e *Engine) resolveTargets(ctx context.Context, storeRoot string, targets []string, noDeps bool, includeBuildDeps bool) (roots []string, runtimePaths []nix.PathInfo, buildPaths []nix.PathInfo, err error) {
	if includeBuildDeps {
		if noDeps {
			return nil, nil, nil, fmt.Errorf("--include-build-deps cannot be combined with --no-deps")
		}
		return e.ResolveBuildClosure(ctx, storeRoot, targets)
	}
	roots, closure, err := e.resolveFiltered(ctx, storeRoot, targets, noDeps)
	return roots, closure, nil, err
}

func combineLayers(runtimePaths, buildPaths []nix.PathInfo) ([]nix.PathInfo, map[string]string) {
	seen := make(map[string]struct{}, len(runtimePaths)+len(buildPaths))
	kindByHash := make(map[string]string, len(runtimePaths)+len(buildPaths))
	out := make([]nix.PathInfo, 0, len(runtimePaths)+len(buildPaths))
	for _, p := range runtimePaths {
		if _, ok := seen[p.StoreHash]; ok {
			continue
		}
		seen[p.StoreHash] = struct{}{}
		kindByHash[p.StoreHash] = db.LayerKindRuntime
		out = append(out, p)
	}
	for _, p := range buildPaths {
		if _, ok := seen[p.StoreHash]; ok {
			continue
		}
		seen[p.StoreHash] = struct{}{}
		kindByHash[p.StoreHash] = db.LayerKindBuild
		out = append(out, p)
	}
	return out, kindByHash
}

func (e *Engine) resolveFiltered(ctx context.Context, storeRoot string, targets []string, noDeps bool) ([]string, []nix.PathInfo, error) {
	roots, closure, err := e.ResolveClosure(ctx, storeRoot, targets)
	if err != nil {
		return nil, nil, err
	}
	if !noDeps {
		return roots, closure, nil
	}
	rootSet := make(map[string]struct{}, len(roots))
	for _, r := range roots {
		rootSet[r] = struct{}{}
	}
	filtered := make([]nix.PathInfo, 0, len(roots))
	for _, info := range closure {
		if _, ok := rootSet[info.StorePath]; ok {
			filtered = append(filtered, info)
		}
	}
	return roots, filtered, nil
}

type upstreamHit struct {
	info nix.PathInfo
	url  string
}

func (e *Engine) checkUpstreamParallel(ctx context.Context, items []nix.PathInfo, includeUpstream bool, workers int) ([]upstreamHit, []nix.PathInfo) {
	if includeUpstream || e.Upstream == nil || len(e.Upstream.Substituters) == 0 || len(items) == 0 {
		return nil, items
	}
	if workers <= 0 {
		workers = 6
	}
	if workers > len(items) {
		workers = len(items)
	}

	jobs := make(chan nix.PathInfo, len(items))
	for _, item := range items {
		jobs <- item
	}
	close(jobs)

	var (
		wg     sync.WaitGroup
		mu     sync.Mutex
		hits   []upstreamHit
		misses []nix.PathInfo
	)
	for i := 0; i < workers; i++ {
		wg.Add(1)
		go func() {
			defer wg.Done()
			for item := range jobs {
				ok, base := e.Upstream.Exists(ctx, item.StoreHash)
				mu.Lock()
				if ok {
					hits = append(hits, upstreamHit{info: item, url: base})
				} else {
					misses = append(misses, item)
				}
				mu.Unlock()
			}
		}()
	}
	wg.Wait()
	return hits, misses
}

func storeLabelWithoutHash(storePath string) string {
	base := nix.StoreBasename(storePath)
	if len(base) > 33 && base[32] == '-' {
		return base[33:]
	}
	return base
}

func extractRefHashes(refs []string) []string {
	out := make([]string, 0, len(refs))
	for _, r := range refs {
		if h, err := nix.ExtractStoreHash(r); err == nil {
			out = append(out, h)
		}
	}
	return out
}
