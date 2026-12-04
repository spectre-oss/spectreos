package main

import (
	"context"
	"encoding/json"
	"errors"
	"flag"
	"fmt"
	"io"
	"os"
	"os/signal"
	"path/filepath"
	"strings"
	"syscall"
	"text/tabwriter"
	"time"

	nixcache "github.com/spectre-oss/spectreos/tools/nix-cache"
	"github.com/spectre-oss/spectreos/tools/nix-cache/internal/cache"
	"github.com/spectre-oss/spectreos/tools/nix-cache/internal/config"
	"github.com/spectre-oss/spectreos/tools/nix-cache/internal/db"
	"github.com/spectre-oss/spectreos/tools/nix-cache/internal/nix"
	"github.com/spectre-oss/spectreos/tools/nix-cache/internal/r2"
)

const version = "0.1.0"

// exitError allows commands like `diff --exit-code` to exit with a specific status code cleanly.
type exitError struct {
	code int
	err  error
}

func (e exitError) Error() string {
	if e.err == nil {
		return ""
	}
	return e.err.Error()
}

func main() {
	// Resolve the binary's directory BEFORE calling hardenProcess() because
	// PR_SET_DUMPABLE=0 restricts `/proc/self/exe` reads on Linux.
	defaultDB := resolveDefaultDBPath()
	hardenProcess()

	ctx, cancel := signal.NotifyContext(context.Background(), os.Interrupt, syscall.SIGTERM)
	defer cancel()

	if err := run(ctx, os.Args[1:], defaultDB, os.Stdout, os.Stderr); err != nil {
		var ee exitError
		if errors.As(err, &ee) {
			if ee.err != nil {
				fmt.Fprintf(os.Stderr, "error: %v\n", ee.err)
			}
			os.Exit(ee.code)
		}
		fmt.Fprintf(os.Stderr, "error: %v\n", err)
		os.Exit(1)
	}
}

func resolveDefaultDBPath() string {
	if exe, err := os.Executable(); err == nil && exe != "" {
		if resolved, err := filepath.EvalSymlinks(exe); err == nil && resolved != "" {
			exe = resolved
		}
		return filepath.Join(filepath.Dir(exe), "state.db")
	}
	if len(os.Args) > 0 && os.Args[0] != "" {
		if abs, err := filepath.Abs(os.Args[0]); err == nil {
			return filepath.Join(filepath.Dir(abs), "state.db")
		}
	}
	return "state.db"
}

type globalOpts struct {
	dbPath     string
	configPath string
	asJSON     bool
}

func run(ctx context.Context, args []string, defaultDB string, stdout, stderr io.Writer) error {
	opts := globalOpts{dbPath: defaultDB}

	// Parse leading global flags before the subcommand.
	for len(args) > 0 && strings.HasPrefix(args[0], "-") {
		switch args[0] {
		case "-h", "--help":
			printUsage(stdout, defaultDB)
			return nil
		case "--version":
			fmt.Fprintf(stdout, "spectre-nix-cache %s\n", version)
			return nil
		case "--json":
			opts.asJSON = true
			args = args[1:]
		case "--db":
			if len(args) < 2 {
				return fmt.Errorf("--db requires a file path")
			}
			opts.dbPath = args[1]
			args = args[2:]
		case "--config":
			if len(args) < 2 {
				return fmt.Errorf("--config requires a file path")
			}
			opts.configPath = args[1]
			args = args[2:]
		default:
			if strings.HasPrefix(args[0], "--db=") {
				opts.dbPath = strings.TrimPrefix(args[0], "--db=")
				args = args[1:]
			} else if strings.HasPrefix(args[0], "--config=") {
				opts.configPath = strings.TrimPrefix(args[0], "--config=")
				args = args[1:]
			} else {
				return fmt.Errorf("unknown global flag %q (run `spectre-nix-cache help`)", args[0])
			}
		}
	}

	if len(args) == 0 {
		printUsage(stdout, defaultDB)
		return nil
	}

	cmd := args[0]
	rest := args[1:]

	switch cmd {
	case "help":
		printUsage(stdout, defaultDB)
		return nil
	case "version":
		fmt.Fprintf(stdout, "spectre-nix-cache %s\n", version)
		return nil
	case "keygen":
		return cmdKeygen(rest, stdout)
	case "pubkey":
		return cmdPubkey(opts, stdout)
	case "url":
		return cmdURL(opts, stdout)
	case "init":
		return cmdInit(ctx, opts, stdout)
	case "diff":
		return cmdDiff(ctx, opts, rest, stdout)
	case "push":
		return cmdPush(ctx, opts, rest, stdout)
	case "sign":
		return cmdSign(ctx, opts, rest, stdout)
	case "retire":
		return cmdRetire(ctx, opts, rest, stdout)
	case "pin":
		return cmdPin(ctx, opts, rest, true, stdout)
	case "unpin":
		return cmdPin(ctx, opts, rest, false, stdout)
	case "gc":
		return cmdGC(ctx, opts, rest, stdout)
	case "status":
		return cmdStatus(ctx, opts, rest, stdout)
	case "list":
		return cmdList(ctx, opts, rest, stdout)
	case "verify":
		return cmdVerify(ctx, opts, rest, stdout)
	case "channels":
		return cmdChannels(ctx, opts, rest, stdout)
	case "backup-db":
		return cmdBackupDB(ctx, opts, rest, stdout)
	case "restore-db":
		return cmdRestoreDB(ctx, opts, rest, stdout)
	default:
		return fmt.Errorf("unknown command %q (run `spectre-nix-cache help`)", cmd)
	}
}

func loadConfig(opts globalOpts) (*config.Config, *nix.SigningKey, error) {
	var (
		cfg *config.Config
		err error
	)
	if len(nixcache.EmbeddedEnvironment) > 0 {
		if opts.configPath != "" {
			return nil, nil, fmt.Errorf("this binary embeds environment.yml; external --config is disabled")
		}
		cfg, err = config.Parse(nixcache.EmbeddedEnvironment)
	} else if opts.configPath != "" {
		cfg, err = config.LoadFile(opts.configPath)
	} else {
		return nil, nil, fmt.Errorf("no embedded environment.yml found (build with `make build`, or pass `--config <file>` in dev builds)")
	}
	if err != nil {
		return nil, nil, err
	}
	key, err := nix.ParseSecretKey(cfg.Signing.SecretKey)
	if err != nil {
		return nil, nil, fmt.Errorf("parse signing key: %w", err)
	}
	return cfg, key, nil
}

func openEngine(opts globalOpts) (*cache.Engine, func(), error) {
	cfg, key, err := loadConfig(opts)
	if err != nil {
		return nil, nil, err
	}
	store, err := db.Open(opts.dbPath)
	if err != nil {
		return nil, nil, err
	}
	r2Client := r2.NewS3Client(cfg.R2)
	eng := cache.NewEngine(cfg, store, r2Client, key)
	return eng, func() { _ = store.Close() }, nil
}

func writeJSON(w io.Writer, v any) error {
	enc := json.NewEncoder(w)
	enc.SetIndent("", "  ")
	return enc.Encode(v)
}

func cmdKeygen(args []string, stdout io.Writer) error {
	fs := flag.NewFlagSet("keygen", flag.ContinueOnError)
	fs.SetOutput(io.Discard)
	name := fs.String("name", "cache.spectre.foo-1", "Nix signing key name")
	if err := fs.Parse(args); err != nil {
		return err
	}
	sec, pub, err := nix.GenerateKeyPair(*name)
	if err != nil {
		return err
	}
	fmt.Fprintln(stdout, "# Put `secret_key` into untracked tools/nix-cache/environment.yml:")
	fmt.Fprintf(stdout, "secret_key: %q\n\n", sec)
	fmt.Fprintln(stdout, "# Put this PUBLIC key into SpectreOS / NixOS extra-trusted-public-keys:")
	fmt.Fprintf(stdout, "%s\n", pub)
	return nil
}

func cmdPubkey(opts globalOpts, stdout io.Writer) error {
	_, key, err := loadConfig(opts)
	if err != nil {
		return err
	}
	fmt.Fprintln(stdout, key.PublicKey().String())
	return nil
}

func cmdURL(opts globalOpts, stdout io.Writer) error {
	cfg, _, err := loadConfig(opts)
	if err != nil {
		return err
	}
	fmt.Fprintln(stdout, cfg.R2.PublicURL)
	return nil
}

func cmdInit(ctx context.Context, opts globalOpts, stdout io.Writer) error {
	eng, closeFn, err := openEngine(opts)
	if err != nil {
		return err
	}
	defer closeFn()
	if err := eng.Init(ctx); err != nil {
		return err
	}
	fmt.Fprintf(stdout, "Initialized %s/nix-cache-info (StoreDir=%s Priority=%d)\n",
		eng.Cfg.R2.PublicURL, eng.Cfg.Cache.StoreDir, eng.Cfg.Cache.Priority)
	return nil
}

func cmdDiff(ctx context.Context, opts globalOpts, args []string, stdout io.Writer) error {
	fs := flag.NewFlagSet("diff", flag.ContinueOnError)
	fs.SetOutput(io.Discard)
	storeRoot := fs.String("store", "", "Optional Nix store root (e.g. artifacts/nix-store)")
	noDeps := fs.Bool("no-deps", false, "Inspect direct targets only (skip closure dependencies)")
	includeBuildDeps := fs.Bool("include-build-deps", false, "Also include all realized build-time layers (libs, -dev headers, cross-compiled deps, vendor layers)")
	includeUpstream := fs.Bool("include-upstream", false, "Include paths available on upstream substituters")
	concurrency := fs.Int("concurrency", 0, "Parallel upstream check workers")
	exitCode := fs.Bool("exit-code", false, "Exit with code 2 if new delta store paths need uploading")
	asJSON := fs.Bool("json", opts.asJSON, "Output JSON")
	if err := fs.Parse(args); err != nil {
		return err
	}
	targets := fs.Args()
	if len(targets) == 0 {
		return fmt.Errorf("usage: spectre-nix-cache diff [--store <dir>] [--include-build-deps] [--no-deps] [--exit-code] <target...>")
	}

	eng, closeFn, err := openEngine(opts)
	if err != nil {
		return err
	}
	defer closeFn()

	report, err := eng.Diff(ctx, cache.DiffOptions{
		Targets:          targets,
		StoreRoot:        *storeRoot,
		NoDeps:           *noDeps,
		IncludeBuildDeps: *includeBuildDeps,
		IncludeUpstream:  *includeUpstream,
		Concurrency:      *concurrency,
	})
	if err != nil {
		return err
	}

	if *asJSON {
		if err := writeJSON(stdout, report); err != nil {
			return err
		}
	} else {
		fmt.Fprintf(stdout, "Closure total:     %d paths (%d runtime, %d build layers; %s uncompressed)\n",
			report.TotalClosurePaths, report.RuntimeClosurePaths, report.BuildLayerPaths, humanBytes(report.TotalClosureNarBytes))
		fmt.Fprintf(stdout, "Already in R2:     %d paths\n", len(report.AlreadyCached))
		fmt.Fprintf(stdout, "Upstream nixpkgs:  %d paths\n", len(report.UpstreamCached))
		fmt.Fprintf(stdout, "New delta layers:  %d paths (%s uncompressed)\n", len(report.NeedsUpload), humanBytes(report.NewNarBytes))
		if len(report.NeedsUpload) > 0 {
			fmt.Fprintln(stdout, "\nPaths to upload:")
			for _, e := range report.NeedsUpload {
				kind := ""
				if e.LayerKind != "" {
					kind = "[" + e.LayerKind + "] "
				}
				fmt.Fprintf(stdout, "  + %s%s (%s)\n", kind, e.StorePath, humanBytes(e.NarSize))
			}
		}
	}
	if *exitCode && len(report.NeedsUpload) > 0 {
		return exitError{code: 2}
	}
	return nil
}

func cmdPush(ctx context.Context, opts globalOpts, args []string, stdout io.Writer) error {
	fs := flag.NewFlagSet("push", flag.ContinueOnError)
	fs.SetOutput(io.Discard)
	app := fs.String("app", "", "Logical app/image name for GC root tracking (e.g. wisp, spectre-p4a)")
	ver := fs.String("version", "", "Release version or git/date tag (e.g. 0.2.1, 2026-11-25)")
	arch := fs.String("arch", "", "Target Nix architecture (default: host arch)")
	storeRoot := fs.String("store", "", "Optional Nix store root (e.g. artifacts/nix-store or ../nix-store)")
	pin := fs.Bool("pin", false, "Pin this root so retire/gc cannot remove its closure")
	noDeps := fs.Bool("no-deps", false, "Upload direct target(s) only without recursive closure")
	includeBuildDeps := fs.Bool("include-build-deps", false, "Also upload and track all realized build-time layers (libs, -dev headers, cross-compiled deps, vendor layers)")
	includeUpstream := fs.Bool("include-upstream", false, "Also upload store paths already on cache.nixos.org")
	autoRetire := fs.Bool("auto-retire", false, "Retire older non-pinned roots for this (app, arch)")
	keepLast := fs.Int("keep-last", 0, "Keep newest N releases when auto-retiring (implies --auto-retire)")
	publishChannel := fs.String("publish-channel", "", "Publish OTA channel manifest channels/<name>.json on R2")
	dryRun := fs.Bool("dry-run", false, "Preview delta uploads without writing to R2 or state.db")
	concurrency := fs.Int("concurrency", 0, "Parallel upload/check workers")
	asJSON := fs.Bool("json", opts.asJSON, "Output JSON")
	if err := fs.Parse(args); err != nil {
		return err
	}
	targets := fs.Args()
	if len(targets) == 0 {
		return fmt.Errorf("usage: spectre-nix-cache push --app <name> --version <ver> [flags] <target...>")
	}

	eng, closeFn, err := openEngine(opts)
	if err != nil {
		return err
	}
	defer closeFn()

	report, err := eng.Push(ctx, cache.PushOptions{
		Targets:          targets,
		StoreRoot:        *storeRoot,
		App:              *app,
		Version:          *ver,
		Arch:             *arch,
		Pin:              *pin,
		NoDeps:           *noDeps,
		IncludeBuildDeps: *includeBuildDeps,
		IncludeUpstream:  *includeUpstream,
		AutoRetire:       *autoRetire || *keepLast > 0,
		KeepLast:         *keepLast,
		PublishChannel:   *publishChannel,
		DryRun:           *dryRun,
		Concurrency:      *concurrency,
	})
	if err != nil {
		return err
	}

	if *asJSON {
		return writeJSON(stdout, report)
	}
	prefix := "Pushed"
	if report.DryRun {
		prefix = "[dry-run] Would push"
	}
	fmt.Fprintf(stdout, "%s %s@%s (%s):\n", prefix, report.App, report.Version, report.Arch)
	fmt.Fprintf(stdout, "  Closure total:     %d paths (%d runtime, %d build layers)\n",
		report.TotalClosure, report.RuntimeClosure, report.BuildLayers)
	fmt.Fprintf(stdout, "  Uploaded:          %d paths (%s, %d deduplicated NARs)\n",
		report.UploadedCount, humanBytes(report.UploadedBytes), report.DeduplicatedNARs)
	fmt.Fprintf(stdout, "  Skipped (in R2):   %d paths\n", report.SkippedCached)
	fmt.Fprintf(stdout, "  Skipped (upstream):%d paths\n", report.SkippedUpstream)
	if report.RetiredRoots > 0 {
		fmt.Fprintf(stdout, "  Auto-retired:      %d older root(s)\n", report.RetiredRoots)
	}
	if report.PublishedChannel != "" {
		fmt.Fprintf(stdout, "  Channel published: %s/channels/%s.json\n", eng.Cfg.R2.PublicURL, report.PublishedChannel)
	}
	return nil
}

func cmdSign(ctx context.Context, opts globalOpts, args []string, stdout io.Writer) error {
	fs := flag.NewFlagSet("sign", flag.ContinueOnError)
	fs.SetOutput(io.Discard)
	storeRoot := fs.String("store", "", "Optional Nix store root")
	recursive := fs.Bool("recursive", false, "Sign full recursive closure")
	asJSON := fs.Bool("json", opts.asJSON, "Output JSON")
	if err := fs.Parse(args); err != nil {
		return err
	}
	targets := fs.Args()
	if len(targets) == 0 {
		return fmt.Errorf("usage: spectre-nix-cache sign [--store <dir>] [--recursive] <target...>")
	}

	eng, closeFn, err := openEngine(opts)
	if err != nil {
		return err
	}
	defer closeFn()

	results, err := eng.Sign(ctx, *storeRoot, targets, *recursive)
	if err != nil {
		return err
	}
	if *asJSON {
		return writeJSON(stdout, results)
	}
	for _, r := range results {
		fmt.Fprintf(stdout, "%s\t%s\n", r.StorePath, r.Signature)
	}
	return nil
}

func cmdRetire(ctx context.Context, opts globalOpts, args []string, stdout io.Writer) error {
	fs := flag.NewFlagSet("retire", flag.ContinueOnError)
	fs.SetOutput(io.Discard)
	app := fs.String("app", "", "App/image name")
	ver := fs.String("version", "", "Specific version to retire")
	keepLast := fs.Int("keep-last", -1, "Keep newest N releases per arch and retire older ones")
	arch := fs.String("arch", "", "Optional architecture filter")
	force := fs.Bool("force", false, "Also retire pinned roots")
	if err := fs.Parse(args); err != nil {
		return err
	}
	if strings.TrimSpace(*app) == "" {
		return fmt.Errorf("--app is required")
	}
	if *ver == "" && *keepLast < 0 {
		return fmt.Errorf("specify either --version <ver> or --keep-last <N>")
	}

	eng, closeFn, err := openEngine(opts)
	if err != nil {
		return err
	}
	defer closeFn()

	unlock, err := cache.AcquireLock(eng.DB.Path())
	if err != nil {
		return err
	}
	defer unlock()

	var retired int64
	if *ver != "" {
		retired, err = eng.DB.RetireByVersion(ctx, *app, *ver, *arch, *force, db.NowUnix())
	} else {
		retired, err = eng.DB.RetireKeepLast(ctx, *app, *arch, *keepLast, *force, db.NowUnix())
	}
	if err != nil {
		return err
	}
	fmt.Fprintf(stdout, "Retired %d root(s) for %s. Run `spectre-nix-cache gc --dry-run` to preview reclaimable objects.\n", retired, *app)
	return nil
}

func cmdPin(ctx context.Context, opts globalOpts, args []string, pin bool, stdout io.Writer) error {
	if len(args) != 1 {
		verb := "pin"
		if !pin {
			verb = "unpin"
		}
		return fmt.Errorf("usage: spectre-nix-cache %s <root-id | app@version>", verb)
	}
	eng, closeFn, err := openEngine(opts)
	if err != nil {
		return err
	}
	defer closeFn()

	n, err := eng.DB.SetRootPinned(ctx, args[0], pin)
	if err != nil {
		return err
	}
	if n == 0 {
		return fmt.Errorf("no root matched %q", args[0])
	}
	if pin {
		fmt.Fprintf(stdout, "Pinned %d root(s) matching %q.\n", n, args[0])
	} else {
		fmt.Fprintf(stdout, "Unpinned %d root(s) matching %q.\n", n, args[0])
	}
	return nil
}

func cmdGC(ctx context.Context, opts globalOpts, args []string, stdout io.Writer) error {
	fs := flag.NewFlagSet("gc", flag.ContinueOnError)
	fs.SetOutput(io.Discard)
	dryRun := fs.Bool("dry-run", false, "Preview dead store paths without deleting from R2 or state.db")
	graceDays := fs.Int("grace-days", -1, "Grace window in days before deleting dead paths (default: from environment.yml)")
	reconcileR2 := fs.Bool("reconcile-r2", false, "Also scan R2 and delete untracked orphan objects")
	asJSON := fs.Bool("json", opts.asJSON, "Output JSON")
	if err := fs.Parse(args); err != nil {
		return err
	}

	eng, closeFn, err := openEngine(opts)
	if err != nil {
		return err
	}
	defer closeFn()

	report, err := eng.GC(ctx, cache.GCOptions{
		DryRun:      *dryRun,
		GraceDays:   *graceDays,
		ReconcileR2: *reconcileR2,
	})
	if err != nil {
		return err
	}

	if *asJSON {
		return writeJSON(stdout, report)
	}
	mode := "GC complete"
	if report.DryRun {
		mode = "[dry-run] GC preview"
	}
	fmt.Fprintf(stdout, "%s (grace=%dd):\n", mode, report.GraceDays)
	fmt.Fprintf(stdout, "  Dead store paths:   %d\n", report.DeadPaths)
	fmt.Fprintf(stdout, "  Deleted .narinfo:   %d\n", report.DeletedNarInfos)
	fmt.Fprintf(stdout, "  Deleted .nar.zst:   %d (%d shared NARs kept)\n", report.DeletedNars, report.SharedNarsKept)
	if *reconcileR2 {
		fmt.Fprintf(stdout, "  R2 orphans deleted: %d\n", report.OrphansDeleted)
	}
	fmt.Fprintf(stdout, "  Reclaimed space:    %s\n", humanBytes(report.ReclaimedBytes))
	return nil
}

func cmdStatus(ctx context.Context, opts globalOpts, args []string, stdout io.Writer) error {
	fs := flag.NewFlagSet("status", flag.ContinueOnError)
	fs.SetOutput(io.Discard)
	asJSON := fs.Bool("json", opts.asJSON, "Output JSON")
	if err := fs.Parse(args); err != nil {
		return err
	}

	eng, closeFn, err := openEngine(opts)
	if err != nil {
		return err
	}
	defer closeFn()

	st, err := eng.DB.Stats(ctx)
	if err != nil {
		return err
	}

	out := struct {
		Bucket    string    `json:"bucket"`
		PublicURL string    `json:"public_url"`
		KeyName   string    `json:"key_name"`
		PublicKey string    `json:"public_key"`
		DBPath    string    `json:"db_path"`
		Stats     *db.Stats `json:"stats"`
	}{
		Bucket:    eng.Cfg.R2.Bucket,
		PublicURL: eng.Cfg.R2.PublicURL,
		KeyName:   eng.Key.Name,
		PublicKey: eng.Key.PublicKey().String(),
		DBPath:    eng.DB.Path(),
		Stats:     st,
	}
	if *asJSON {
		return writeJSON(stdout, out)
	}

	fmt.Fprintf(stdout, "Bucket:           %s (%s)\n", out.Bucket, out.PublicURL)
	fmt.Fprintf(stdout, "Signing pubkey:   %s\n", out.PublicKey)
	fmt.Fprintf(stdout, "State SQLite DB:  %s\n", out.DBPath)
	fmt.Fprintf(stdout, "Roots:            %d active (%d pinned), %d retired\n", st.ActiveRoots, st.PinnedRoots, st.RetiredRoots)
	fmt.Fprintf(stdout, "Channels:         %d\n", st.Channels)
	fmt.Fprintf(stdout, "Live R2 paths:    %d (%s compressed)\n", st.LiveUploaded, humanBytes(st.LiveUploadedBytes))
	fmt.Fprintf(stdout, "Dead R2 paths:    %d (%s reclaimable)\n", st.DeadUploaded, humanBytes(st.DeadUploadedBytes))
	fmt.Fprintf(stdout, "Upstream skipped: %d paths\n", st.UpstreamSkipped)
	fmt.Fprintf(stdout, "Last push:        %s\n", formatUnix(st.LastPushAt))
	fmt.Fprintf(stdout, "Last GC:          %s\n", formatUnix(st.LastGCAt))
	return nil
}

func cmdList(ctx context.Context, opts globalOpts, args []string, stdout io.Writer) error {
	fs := flag.NewFlagSet("list", flag.ContinueOnError)
	fs.SetOutput(io.Discard)
	showRoots := fs.Bool("roots", false, "List tracked roots")
	showLive := fs.Bool("live", false, "List live uploaded store paths")
	showDead := fs.Bool("dead", false, "List dead uploaded store paths")
	showChannels := fs.Bool("channels", false, "List published OTA channels")
	app := fs.String("app", "", "Filter roots by app name")
	asJSON := fs.Bool("json", opts.asJSON, "Output JSON")
	if err := fs.Parse(args); err != nil {
		return err
	}
	if !*showRoots && !*showLive && !*showDead && !*showChannels {
		*showRoots = true
	}

	eng, closeFn, err := openEngine(opts)
	if err != nil {
		return err
	}
	defer closeFn()

	tw := tabwriter.NewWriter(stdout, 0, 2, 2, ' ', 0)
	defer tw.Flush()

	switch {
	case *showChannels:
		channels, err := eng.DB.ListChannels(ctx)
		if err != nil {
			return err
		}
		if *asJSON {
			return writeJSON(stdout, channels)
		}
		fmt.Fprintln(tw, "CHANNEL\tAPP\tVERSION\tARCH\tUPDATED\tTOPLEVEL")
		for _, c := range channels {
			fmt.Fprintf(tw, "%s\t%s\t%s\t%s\t%s\t%s\n", c.Name, c.App, c.Version, c.Arch, formatUnix(c.UpdatedAt), c.RootStorePath)
		}
	case *showLive || *showDead:
		paths, err := eng.DB.ListUploadedPaths(ctx, *showLive && !*showDead, *showDead && !*showLive)
		if err != nil {
			return err
		}
		if *asJSON {
			return writeJSON(stdout, paths)
		}
		fmt.Fprintln(tw, "HASH\tSIZE\tLAST_SEEN\tSTORE_PATH")
		for _, p := range paths {
			fmt.Fprintf(tw, "%s\t%s\t%s\t%s\n", p.StoreHash, humanBytes(p.FileSize), formatUnix(p.LastSeenAt), p.StorePath)
		}
	default:
		roots, err := eng.DB.ListRoots(ctx, *app)
		if err != nil {
			return err
		}
		if *asJSON {
			return writeJSON(stdout, roots)
		}
		fmt.Fprintln(tw, "ID\tAPP\tVERSION\tARCH\tSTATE\tCREATED\tROOT_PATH")
		for _, r := range roots {
			state := "active"
			if r.RetiredAt != nil {
				state = "retired"
			}
			if r.Pinned {
				state += ",pinned"
			}
			fmt.Fprintf(tw, "%d\t%s\t%s\t%s\t%s\t%s\t%s\n", r.ID, r.App, r.Version, r.Arch, state, formatUnix(r.CreatedAt), r.RootStorePath)
		}
	}
	return nil
}

func cmdVerify(ctx context.Context, opts globalOpts, args []string, stdout io.Writer) error {
	fs := flag.NewFlagSet("verify", flag.ContinueOnError)
	fs.SetOutput(io.Discard)
	remote := fs.Bool("remote", false, "Also verify every live .narinfo, .nar.zst, and channel exists on R2")
	concurrency := fs.Int("concurrency", 0, "Parallel R2 HEAD workers")
	asJSON := fs.Bool("json", opts.asJSON, "Output JSON")
	if err := fs.Parse(args); err != nil {
		return err
	}

	eng, closeFn, err := openEngine(opts)
	if err != nil {
		return err
	}
	defer closeFn()

	report, err := eng.Verify(ctx, *remote, *concurrency)
	if err != nil {
		return err
	}
	if *asJSON {
		if err := writeJSON(stdout, report); err != nil {
			return err
		}
	} else {
		fmt.Fprintf(stdout, "SQLite integrity:  %v\n", report.SQLiteIntegrityOK)
		fmt.Fprintf(stdout, "Missing graph refs:%d\n", len(report.MissingGraphHashes))
		if report.RemoteChecked {
			fmt.Fprintf(stdout, "Remote live paths: %d checked, %d missing keys\n", report.CheckedLivePaths, len(report.MissingRemoteKeys))
		}
		for _, h := range report.MissingGraphHashes {
			fmt.Fprintf(stdout, "  missing in state.db: %s\n", h)
		}
		for _, k := range report.MissingRemoteKeys {
			fmt.Fprintf(stdout, "  missing in R2:       %s\n", k)
		}
	}
	if !report.OK {
		return exitError{code: 1, err: fmt.Errorf("cache verification failed")}
	}
	return nil
}

func cmdChannels(ctx context.Context, opts globalOpts, args []string, stdout io.Writer) error {
	sub := "list"
	var rest []string
	if len(args) > 0 && !strings.HasPrefix(args[0], "-") {
		sub = args[0]
		rest = args[1:]
	} else {
		rest = args
	}

	switch sub {
	case "list":
		return cmdList(ctx, opts, append([]string{"--channels"}, rest...), stdout)
	case "publish":
		fs := flag.NewFlagSet("channels publish", flag.ContinueOnError)
		fs.SetOutput(io.Discard)
		name := fs.String("name", "", "Channel name (e.g. p4a-stable, f1-nightly)")
		app := fs.String("app", "", "App/image name")
		ver := fs.String("version", "", "Release version")
		arch := fs.String("arch", cache.DefaultNixArch(), "Target architecture")
		if err := fs.Parse(rest); err != nil {
			return err
		}
		if *name == "" || *app == "" || *ver == "" || fs.NArg() != 1 {
			return fmt.Errorf("usage: spectre-nix-cache channels publish --name <ch> --app <app> --version <ver> [--arch <arch>] <store-path>")
		}
		storePath := fs.Arg(0)
		storeHash, err := nix.ExtractStoreHash(storePath)
		if err != nil {
			return err
		}
		eng, closeFn, err := openEngine(opts)
		if err != nil {
			return err
		}
		defer closeFn()
		if err := eng.PublishChannel(ctx, db.ChannelRecord{
			Name:          *name,
			App:           *app,
			Version:       *ver,
			Arch:          *arch,
			RootStoreHash: storeHash,
			RootStorePath: storePath,
			UpdatedAt:     db.NowUnix(),
		}); err != nil {
			return err
		}
		fmt.Fprintf(stdout, "Published %s/channels/%s.json -> %s\n", eng.Cfg.R2.PublicURL, *name, storePath)
		return nil
	case "delete":
		fs := flag.NewFlagSet("channels delete", flag.ContinueOnError)
		fs.SetOutput(io.Discard)
		name := fs.String("name", "", "Channel name to delete")
		if err := fs.Parse(rest); err != nil {
			return err
		}
		if strings.TrimSpace(*name) == "" {
			return fmt.Errorf("usage: spectre-nix-cache channels delete --name <ch>")
		}
		eng, closeFn, err := openEngine(opts)
		if err != nil {
			return err
		}
		defer closeFn()
		if err := eng.R2.Delete(ctx, cache.ChannelPrefix+*name+".json"); err != nil {
			return err
		}
		_, err = eng.DB.DeleteChannel(ctx, *name)
		if err != nil {
			return err
		}
		fmt.Fprintf(stdout, "Deleted channel %q from R2 and state.db.\n", *name)
		return nil
	default:
		return fmt.Errorf("unknown channels subcommand %q (expected list, publish, or delete)", sub)
	}
}

func cmdBackupDB(ctx context.Context, opts globalOpts, args []string, stdout io.Writer) error {
	fs := flag.NewFlagSet("backup-db", flag.ContinueOnError)
	fs.SetOutput(io.Discard)
	output := fs.String("output", "", "Local output file path (.db or .db.zst)")
	toR2 := fs.Bool("to-r2", false, "Upload compressed snapshot to _meta/state.db.zst in R2")
	force := fs.Bool("force", false, "Skip ETag If-Match check when overwriting remote backup")
	asJSON := fs.Bool("json", opts.asJSON, "Output JSON")
	if err := fs.Parse(args); err != nil {
		return err
	}
	if *output == "" && !*toR2 {
		*toR2 = true
	}

	eng, closeFn, err := openEngine(opts)
	if err != nil {
		return err
	}
	defer closeFn()

	res, err := eng.BackupDB(ctx, cache.BackupOptions{
		OutputPath: *output,
		ToR2:       *toR2,
		Force:      *force,
	})
	if err != nil {
		return err
	}
	if *asJSON {
		return writeJSON(stdout, res)
	}
	fmt.Fprintf(stdout, "Backed up state.db (%s raw -> %s zstd)\n", humanBytes(res.RawBytes), humanBytes(res.CompressedBytes))
	if res.LocalPath != "" {
		fmt.Fprintf(stdout, "  Local:  %s\n", res.LocalPath)
	}
	if res.RemoteKey != "" {
		fmt.Fprintf(stdout, "  Remote: %s (ETag %s)\n", res.RemoteKey, res.RemoteETag)
	}
	return nil
}

func cmdRestoreDB(ctx context.Context, opts globalOpts, args []string, stdout io.Writer) error {
	fs := flag.NewFlagSet("restore-db", flag.ContinueOnError)
	fs.SetOutput(io.Discard)
	force := fs.Bool("force", false, "Overwrite existing local state.db")
	asJSON := fs.Bool("json", opts.asJSON, "Output JSON")
	if err := fs.Parse(args); err != nil {
		return err
	}

	cfg, _, err := loadConfig(opts)
	if err != nil {
		return err
	}
	r2Client := r2.NewS3Client(cfg.R2)
	res, err := cache.RestoreDB(ctx, r2Client, opts.dbPath, *force)
	if err != nil {
		return err
	}
	if *asJSON {
		return writeJSON(stdout, res)
	}
	fmt.Fprintf(stdout, "Restored %s from R2 %s (%s)\n", res.DBPath, res.RemoteKey, humanBytes(res.RestoredBytes))
	return nil
}

func humanBytes(n int64) string {
	const unit = 1024
	if n < unit {
		return fmt.Sprintf("%d B", n)
	}
	div, exp := int64(unit), 0
	for v := n / unit; v >= unit; v /= unit {
		div *= unit
		exp++
	}
	return fmt.Sprintf("%.1f %ciB", float64(n)/float64(div), "KMGTPE"[exp])
}

func formatUnix(ts int64) string {
	if ts <= 0 {
		return "never"
	}
	return time.Unix(ts, 0).UTC().Format(time.RFC3339)
}

func printUsage(w io.Writer, defaultDB string) {
	fmt.Fprintf(w, `spectre-nix-cache %s — SpectreOS Cloudflare R2 Nix Binary Cache Manager

Usage:
  spectre-nix-cache [--db <path>] [--json] <command> [flags] [args...]

Default SQLite state DB (next to binary):
  %s

Commands:
  init          Upload nix-cache-info to R2
  diff          Show which closure layers are cached, upstream, or new deltas
  push          Compress, sign, upload delta layers to R2, register root & channel
  sign          Compute Nix Ed25519 signature(s) offline with embedded key
  retire        Mark old release root(s) retired (--version or --keep-last)
  pin           Pin a root (<id> or <app@version>) against retire/gc
  unpin         Unpin a root
  gc            Delete dead store paths from R2 (--dry-run, --grace-days, --reconcile-r2)
  status        Show cache health, live vs. dead storage, roots, and timestamps
  list          List tracked --roots, --live, --dead, or --channels
  verify        Verify SQLite graph integrity (and R2 objects with --remote)
  channels      List, publish, or delete OTA channel pointers (channels/<name>.json)
  pubkey        Print derived Nix public key for extra-trusted-public-keys
  url           Print public cache HTTPS URL for extra-substituters
  keygen        Generate a fresh Nix Ed25519 keypair (no environment.yml needed)
  backup-db     Snapshot state.db locally and/or to R2 (_meta/state.db.zst)
  restore-db    Restore state.db from R2 (_meta/state.db.zst)
  help          Show this help
`, version, defaultDB)
}
