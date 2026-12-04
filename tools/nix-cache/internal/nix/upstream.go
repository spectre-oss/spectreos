package nix

import (
	"context"
	"fmt"
	"net/http"
	"strings"
	"time"
)

// UpstreamChecker checks whether a Nix store hash is already served by an upstream
// substituter (such as https://cache.nixos.org) so we don't waste R2 storage duplicating nixpkgs.
type UpstreamChecker struct {
	Substituters []string
	Client       *http.Client
}

func NewUpstreamChecker(substituters []string) *UpstreamChecker {
	clean := make([]string, 0, len(substituters))
	for _, s := range substituters {
		s = strings.TrimRight(strings.TrimSpace(s), "/")
		if s != "" {
			clean = append(clean, s)
		}
	}
	return &UpstreamChecker{
		Substituters: clean,
		Client: &http.Client{
			Timeout: 10 * time.Second,
		},
	}
}

// Exists returns (true, substituterURL) if any configured upstream substituter returns HTTP 200
// for `<substituter>/<storeHash>.narinfo`. Network errors conservatively return false so
// uploads proceed rather than failing silently.
func (u *UpstreamChecker) Exists(ctx context.Context, storeHash string) (bool, string) {
	if u == nil || len(u.Substituters) == 0 {
		return false, ""
	}
	client := u.Client
	if client == nil {
		client = http.DefaultClient
	}
	for _, base := range u.Substituters {
		req, err := http.NewRequestWithContext(ctx, http.MethodHead, fmt.Sprintf("%s/%s.narinfo", base, storeHash), nil)
		if err != nil {
			continue
		}
		resp, err := client.Do(req)
		if err != nil {
			continue
		}
		_ = resp.Body.Close()
		if resp.StatusCode == http.StatusOK {
			return true, base
		}
	}
	return false, ""
}
