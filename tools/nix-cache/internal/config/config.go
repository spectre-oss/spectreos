package config

import (
	"errors"
	"fmt"
	"os"
	"strings"

	"gopkg.in/yaml.v3"
)

type R2Config struct {
	AccountID       string `yaml:"account_id"`
	Bucket          string `yaml:"bucket"`
	Endpoint        string `yaml:"endpoint"`
	PublicURL       string `yaml:"public_url"`
	AccessKeyID     string `yaml:"access_key_id"`
	SecretAccessKey string `yaml:"secret_access_key"`
}

type SigningConfig struct {
	KeyName   string `yaml:"key_name"`
	SecretKey string `yaml:"secret_key"`
}

type CacheConfig struct {
	StoreDir             string   `yaml:"store_dir"`
	Priority             int      `yaml:"priority"`
	Compression          string   `yaml:"compression"`
	UpstreamSubstituters []string `yaml:"upstream_substituters"`
	GCGraceDays          int      `yaml:"gc_grace_days"`
	DefaultKeepReleases  int      `yaml:"default_keep_releases"`
	Concurrency          int      `yaml:"concurrency"`
	MaxStorageGB         float64  `yaml:"max_storage_gb"`
}

type Config struct {
	R2      R2Config      `yaml:"r2"`
	Signing SigningConfig `yaml:"signing"`
	Cache   CacheConfig   `yaml:"cache"`
}

// String redacts all secret credentials so configs can never leak into logs or errors.
func (c Config) String() string {
	return fmt.Sprintf(
		"Config{bucket=%q public_url=%q key_name=%q store_dir=%q priority=%d compression=%q grace_days=%d}",
		c.R2.Bucket, c.R2.PublicURL, c.Signing.KeyName,
		c.Cache.StoreDir, c.Cache.Priority, c.Cache.Compression, c.Cache.GCGraceDays,
	)
}

func Parse(data []byte) (*Config, error) {
	if len(strings.TrimSpace(string(data))) == 0 {
		return nil, errors.New("empty embedded environment.yml; build with `make build` after populating environment.yml")
	}
	var cfg Config
	if err := yaml.Unmarshal(data, &cfg); err != nil {
		return nil, fmt.Errorf("parse environment.yml: %w", err)
	}
	cfg.applyDefaults()
	if err := cfg.Validate(); err != nil {
		return nil, err
	}
	return &cfg, nil
}

func LoadFile(path string) (*Config, error) {
	data, err := os.ReadFile(path)
	if err != nil {
		return nil, fmt.Errorf("read config %s: %w", path, err)
	}
	return Parse(data)
}

func (c *Config) applyDefaults() {
	if c.Cache.StoreDir == "" {
		c.Cache.StoreDir = "/nix/store"
	}
	if c.Cache.Priority <= 0 {
		c.Cache.Priority = 30
	}
	if c.Cache.Compression == "" {
		c.Cache.Compression = "zstd"
	}
	if c.Cache.GCGraceDays < 0 {
		c.Cache.GCGraceDays = 0
	}
	if c.Cache.DefaultKeepReleases <= 0 {
		c.Cache.DefaultKeepReleases = 3
	}
	if c.Cache.Concurrency <= 0 {
		c.Cache.Concurrency = 6
	}
	if c.Cache.MaxStorageGB == 0 {
		// Default strict cap: 1100 GB -> (1100 - 10) * $0.015 = $16.35/mo, strictly under €20/mo.
		c.Cache.MaxStorageGB = 1100
	}
	if c.R2.Endpoint == "" && c.R2.AccountID != "" {
		c.R2.Endpoint = fmt.Sprintf("https://%s.r2.cloudflarestorage.com", c.R2.AccountID)
	}
	c.R2.PublicURL = strings.TrimRight(c.R2.PublicURL, "/")
	c.R2.Endpoint = strings.TrimRight(c.R2.Endpoint, "/")
	c.Cache.StoreDir = strings.TrimRight(c.Cache.StoreDir, "/")
}

func isPlaceholder(v string) bool {
	return v == "" || strings.Contains(v, "REPLACE_WITH_") || strings.Contains(v, "REPLACE_ME")
}

func (c *Config) Validate() error {
	var missing []string
	if isPlaceholder(c.R2.Bucket) {
		missing = append(missing, "r2.bucket")
	}
	if isPlaceholder(c.R2.Endpoint) {
		missing = append(missing, "r2.endpoint (or r2.account_id)")
	}
	if isPlaceholder(c.R2.AccessKeyID) {
		missing = append(missing, "r2.access_key_id")
	}
	if isPlaceholder(c.R2.SecretAccessKey) {
		missing = append(missing, "r2.secret_access_key")
	}
	if isPlaceholder(c.Signing.SecretKey) {
		missing = append(missing, "signing.secret_key")
	}
	if len(missing) > 0 {
		return fmt.Errorf("environment.yml missing or placeholder values: %s", strings.Join(missing, ", "))
	}
	if c.Cache.Compression != "zstd" {
		return fmt.Errorf("unsupported cache.compression %q (expected \"zstd\")", c.Cache.Compression)
	}
	return nil
}
