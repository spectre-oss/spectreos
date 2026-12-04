package nix

import (
	"bytes"
	"context"
	"encoding/json"
	"fmt"
	"os/exec"
	"sort"
	"strings"
)

// PathInfo represents one Nix store path returned by `nix path-info --json --recursive`.
type PathInfo struct {
	StorePath  string
	StoreHash  string
	Deriver    string
	NarHash    string
	NarSize    int64
	References []string
}

type rawPathInfo struct {
	Path       string   `json:"path"`
	Deriver    string   `json:"deriver"`
	NarHash    string   `json:"narHash"`
	NarSize    int64    `json:"narSize"`
	References []string `json:"references"`
}

// ResolveClosure queries Nix for the full recursive closure of one or more targets
// (store paths, result symlinks, or flake references) and returns the root paths plus
// the deduplicated closure.
func ResolveClosure(ctx context.Context, storeRoot string, targets []string) (roots []string, closure []PathInfo, err error) {
	if len(targets) == 0 {
		return nil, nil, fmt.Errorf("no targets provided")
	}

	// First resolve the exact root store paths (non-recursive) so we know which hash is the GC root.
	rootInfos, err := runPathInfo(ctx, storeRoot, false, targets)
	if err != nil {
		return nil, nil, err
	}
	for _, info := range rootInfos {
		roots = append(roots, info.StorePath)
	}

	// Then resolve the full recursive closure.
	closure, err = runPathInfo(ctx, storeRoot, true, targets)
	if err != nil {
		return nil, nil, err
	}
	return roots, closure, nil
}

// ResolveBuildClosure resolves BOTH the runtime closure of `targets` AND every realized
// build-time dependency layer in their derivation graph (custom libs, `-dev` headers,
// cross-compilers, Cargo vendor layers, intermediate outputs like `webkitgtk`, `qt5`, `mesa`,
// and inner packages packed inside ext4 `rootfs.img` / `system.img`).
//
// Targets may be realized store paths, result symlinks, or `.drv` paths (for caching
// completed layers from an in-progress or partially failed build). `.drv` files themselves
// are excluded from the returned runtime/build output lists.
func ResolveBuildClosure(ctx context.Context, storeRoot string, targets []string) (roots []string, runtimePaths []PathInfo, buildPaths []PathInfo, err error) {
	if len(targets) == 0 {
		return nil, nil, nil, fmt.Errorf("no targets provided")
	}

	rootInfos, err := runPathInfo(ctx, storeRoot, false, targets)
	if err != nil {
		return nil, nil, nil, err
	}

	var nonDrvTargets []string
	drvSet := map[string]struct{}{}
	for _, info := range rootInfos {
		roots = append(roots, info.StorePath)
		if strings.HasSuffix(info.StorePath, ".drv") {
			drvSet[info.StorePath] = struct{}{}
		} else {
			nonDrvTargets = append(nonDrvTargets, info.StorePath)
			if info.Deriver != "" && strings.HasSuffix(info.Deriver, ".drv") {
				drvSet[info.Deriver] = struct{}{}
			}
		}
	}

	runtimeSet := map[string]struct{}{}
	if len(nonDrvTargets) > 0 {
		runtimePaths, err = runPathInfo(ctx, storeRoot, true, nonDrvTargets)
		if err != nil {
			return nil, nil, nil, err
		}
		for _, p := range runtimePaths {
			runtimeSet[p.StorePath] = struct{}{}
			if p.Deriver != "" && strings.HasSuffix(p.Deriver, ".drv") {
				drvSet[p.Deriver] = struct{}{}
			}
		}
	}

	if len(drvSet) == 0 {
		return roots, runtimePaths, nil, nil
	}

	drvs := make([]string, 0, len(drvSet))
	for d := range drvSet {
		drvs = append(drvs, d)
	}
	sort.Strings(drvs)

	// Query the full build DAG (`nix-store --query --requisites --include-outputs`) for all derivers.
	reqPaths, err := queryRequisitesIncludeOutputs(ctx, storeRoot, drvs)
	if err != nil {
		return nil, nil, nil, err
	}

	buildCandidates := map[string]struct{}{}
	for _, p := range reqPaths {
		if p == "" || strings.HasSuffix(p, ".drv") {
			continue
		}
		if _, isRuntime := runtimeSet[p]; isRuntime {
			continue
		}
		buildCandidates[p] = struct{}{}
	}
	if len(buildCandidates) == 0 {
		return roots, runtimePaths, nil, nil
	}

	// Query valid store paths once (`nix path-info --json --all`) to intersect with realized build outputs.
	allValid, err := runPathInfoAll(ctx, storeRoot)
	if err != nil {
		return nil, nil, nil, err
	}
	for _, info := range allValid {
		if _, ok := buildCandidates[info.StorePath]; ok {
			buildPaths = append(buildPaths, info)
		}
	}
	sort.Slice(buildPaths, func(i, j int) bool { return buildPaths[i].StorePath < buildPaths[j].StorePath })
	return roots, runtimePaths, buildPaths, nil
}

func queryRequisitesIncludeOutputs(ctx context.Context, storeRoot string, drvs []string) ([]string, error) {
	args := []string{}
	if storeRoot != "" {
		args = append(args, "--store", storeRoot)
	}
	args = append(args, "--query", "--requisites", "--include-outputs")
	args = append(args, drvs...)

	cmd := exec.CommandContext(ctx, "nix-store", args...)
	var stdout, stderr bytes.Buffer
	cmd.Stdout = &stdout
	cmd.Stderr = &stderr
	if err := cmd.Run(); err != nil {
		return nil, fmt.Errorf("nix-store --query --requisites --include-outputs failed: %w (%s)", err, strings.TrimSpace(stderr.String()))
	}
	lines := strings.Split(strings.TrimSpace(stdout.String()), "\n")
	out := make([]string, 0, len(lines))
	for _, line := range lines {
		line = strings.TrimSpace(line)
		if line != "" {
			out = append(out, line)
		}
	}
	return out, nil
}

func runPathInfoAll(ctx context.Context, storeRoot string) ([]PathInfo, error) {
	args := []string{"--extra-experimental-features", "nix-command flakes", "path-info", "--json", "--all"}
	if storeRoot != "" {
		args = append(args, "--store", storeRoot)
	}
	cmd := exec.CommandContext(ctx, "nix", args...)
	var stdout, stderr bytes.Buffer
	cmd.Stdout = &stdout
	cmd.Stderr = &stderr
	if err := cmd.Run(); err != nil {
		return nil, fmt.Errorf("nix path-info --all failed: %w (%s)", err, strings.TrimSpace(stderr.String()))
	}
	return ParsePathInfoJSON(stdout.Bytes())
}

func runPathInfo(ctx context.Context, storeRoot string, recursive bool, targets []string) ([]PathInfo, error) {
	args := []string{"--extra-experimental-features", "nix-command flakes", "path-info", "--json"}
	if storeRoot != "" {
		args = append(args, "--store", storeRoot)
	}
	if recursive {
		args = append(args, "--recursive")
	}
	args = append(args, targets...)

	cmd := exec.CommandContext(ctx, "nix", args...)
	var stdout, stderr bytes.Buffer
	cmd.Stdout = &stdout
	cmd.Stderr = &stderr
	if err := cmd.Run(); err != nil {
		return nil, fmt.Errorf("nix path-info failed: %w (%s)", err, strings.TrimSpace(stderr.String()))
	}
	return ParsePathInfoJSON(stdout.Bytes())
}

// ParsePathInfoJSON handles both Nix 2.19+ object-map JSON (`{"/nix/store/...": {...}}`)
// and legacy array JSON (`[{"path": "/nix/store/...", ...}]`).
func ParsePathInfoJSON(data []byte) ([]PathInfo, error) {
	trimmed := bytes.TrimSpace(data)
	if len(trimmed) == 0 {
		return nil, fmt.Errorf("empty nix path-info output")
	}

	var rawItems []rawPathInfo
	if trimmed[0] == '[' {
		if err := json.Unmarshal(trimmed, &rawItems); err != nil {
			return nil, fmt.Errorf("parse path-info JSON array: %w", err)
		}
	} else {
		var byPath map[string]*rawPathInfo
		if err := json.Unmarshal(trimmed, &byPath); err != nil {
			return nil, fmt.Errorf("parse path-info JSON object: %w", err)
		}
		for p, item := range byPath {
			if item == nil {
				continue
			}
			cp := *item
			if cp.Path == "" {
				cp.Path = p
			}
			rawItems = append(rawItems, cp)
		}
	}

	out := make([]PathInfo, 0, len(rawItems))
	for _, r := range rawItems {
		if r.Path == "" {
			continue
		}
		h, err := ExtractStoreHash(r.Path)
		if err != nil {
			return nil, err
		}
		narHash := r.NarHash
		if narHash != "" {
			if norm, err := NormalizeSHA256ToNixBase32(narHash); err == nil {
				narHash = norm
			}
		}
		refs := make([]string, len(r.References))
		copy(refs, r.References)
		sort.Strings(refs)
		out = append(out, PathInfo{
			StorePath:  r.Path,
			StoreHash:  h,
			Deriver:    r.Deriver,
			NarHash:    narHash,
			NarSize:    r.NarSize,
			References: refs,
		})
	}
	sort.Slice(out, func(i, j int) bool { return out[i].StorePath < out[j].StorePath })
	return out, nil
}
