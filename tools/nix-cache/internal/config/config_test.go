package config

import (
	"strings"
	"testing"
)

func TestParseValidConfigAndRedactsSecrets(t *testing.T) {
	raw := `
r2:
  account_id: "acct123"
  bucket: "spectreos-nix-cache"
  public_url: "https://cache.spectre.foo/"
  access_key_id: "AKIA_TEST_KEY"
  secret_access_key: "SUPER_SECRET_TOKEN_VALUE"
signing:
  key_name: "cache.spectre.foo-1"
  secret_key: "cache.spectre.foo-1:dGVzdHNlY3JldA=="
cache:
  upstream_substituters:
    - "https://cache.nixos.org"
`
	cfg, err := Parse([]byte(raw))
	if err != nil {
		t.Fatalf("Parse failed: %v", err)
	}
	if cfg.R2.Endpoint != "https://acct123.r2.cloudflarestorage.com" {
		t.Fatalf("unexpected endpoint: %q", cfg.R2.Endpoint)
	}
	if cfg.R2.PublicURL != "https://cache.spectre.foo" {
		t.Fatalf("expected trimmed public_url, got %q", cfg.R2.PublicURL)
	}
	if cfg.Cache.Priority != 30 || cfg.Cache.Concurrency != 6 || cfg.Cache.DefaultKeepReleases != 3 {
		t.Fatalf("defaults not applied: %+v", cfg.Cache)
	}
	str := cfg.String()
	if strings.Contains(str, "SUPER_SECRET_TOKEN_VALUE") || strings.Contains(str, "dGVzdHNlY3JldA") || strings.Contains(str, "AKIA_TEST_KEY") {
		t.Fatalf("String() leaked secret material: %s", str)
	}
}

func TestParseRejectsPlaceholders(t *testing.T) {
	raw := `
r2:
  bucket: "spectreos-nix-cache"
  endpoint: "https://example.r2.cloudflarestorage.com"
  access_key_id: "REPLACE_WITH_R2_ACCESS_KEY_ID"
  secret_access_key: "ok"
signing:
  secret_key: "cache.spectre.foo-1:REPLACE_WITH_BASE64"
`
	if _, err := Parse([]byte(raw)); err == nil {
		t.Fatal("expected error for placeholder values")
	}
}
