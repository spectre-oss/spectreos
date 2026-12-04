package nix

import (
	"crypto/ed25519"
	"crypto/rand"
	"encoding/base64"
	"fmt"
	"sort"
	"strings"
)

type SigningKey struct {
	Name    string
	Private ed25519.PrivateKey
}

type PublicKey struct {
	Name   string
	Public ed25519.PublicKey
}

type NarInfo struct {
	StorePath   string
	URL         string
	Compression string
	FileHash    string // sha256:<nixbase32>
	FileSize    int64
	NarHash     string // sha256:<nixbase32>
	NarSize     int64
	References  []string // full store paths (e.g. /nix/store/<hash>-<name>)
	Deriver     string   // full store path or empty
	Sig         string
}

// GenerateKeyPair creates a fresh Nix-compatible Ed25519 secret and public keypair.
func GenerateKeyPair(name string) (secretStr string, publicStr string, err error) {
	name = strings.TrimSpace(name)
	if name == "" || strings.Contains(name, ":") {
		return "", "", fmt.Errorf("invalid signing key name %q", name)
	}
	pub, priv, err := ed25519.GenerateKey(rand.Reader)
	if err != nil {
		return "", "", err
	}
	secretStr = fmt.Sprintf("%s:%s", name, base64.StdEncoding.EncodeToString(priv))
	publicStr = fmt.Sprintf("%s:%s", name, base64.StdEncoding.EncodeToString(pub))
	return secretStr, publicStr, nil
}

// ParseSecretKey parses a Nix secret key formatted as `<name>:<base64(64-byte-ed25519-privkey)>`.
func ParseSecretKey(spec string) (*SigningKey, error) {
	name, b64, ok := strings.Cut(strings.TrimSpace(spec), ":")
	if !ok || name == "" || b64 == "" {
		return nil, fmt.Errorf("secret key must have format <name>:<base64>")
	}
	raw, err := base64.StdEncoding.DecodeString(b64)
	if err != nil {
		return nil, fmt.Errorf("decode signing secret key base64: %w", err)
	}
	switch len(raw) {
	case ed25519.PrivateKeySize:
		return &SigningKey{Name: name, Private: ed25519.PrivateKey(raw)}, nil
	case ed25519.SeedSize:
		return &SigningKey{Name: name, Private: ed25519.NewKeyFromSeed(raw)}, nil
	default:
		return nil, fmt.Errorf("unexpected ed25519 private key length %d (expected 64 or 32)", len(raw))
	}
}

// ParsePublicKey parses a Nix public key formatted as `<name>:<base64(32-byte-ed25519-pubkey)>`.
func ParsePublicKey(spec string) (*PublicKey, error) {
	name, b64, ok := strings.Cut(strings.TrimSpace(spec), ":")
	if !ok || name == "" || b64 == "" {
		return nil, fmt.Errorf("public key must have format <name>:<base64>")
	}
	raw, err := base64.StdEncoding.DecodeString(b64)
	if err != nil {
		return nil, fmt.Errorf("decode public key base64: %w", err)
	}
	if len(raw) != ed25519.PublicKeySize {
		return nil, fmt.Errorf("unexpected ed25519 public key length %d (expected 32)", len(raw))
	}
	return &PublicKey{Name: name, Public: ed25519.PublicKey(raw)}, nil
}

// PublicKey returns the derived Nix public key (`<name>:<base64>`).
func (k *SigningKey) PublicKey() PublicKey {
	pub := k.Private.Public().(ed25519.PublicKey)
	return PublicKey{Name: k.Name, Public: pub}
}

func (p PublicKey) String() string {
	return fmt.Sprintf("%s:%s", p.Name, base64.StdEncoding.EncodeToString(p.Public))
}

// Fingerprint produces the exact canonical Nix ValidPathInfo fingerprint:
// `1;<storePath>;<narHash-nixbase32>;<narSize>;<comma-separated-sorted-full-refs>`
func (n NarInfo) Fingerprint() string {
	refs := make([]string, len(n.References))
	copy(refs, n.References)
	sort.Strings(refs)
	return fmt.Sprintf("1;%s;%s;%d;%s", n.StorePath, n.NarHash, n.NarSize, strings.Join(refs, ","))
}

// Sign computes the Nix `Sig:` value (`<keyName>:<base64(ed25519-sig)>`) for a NarInfo.
func (k *SigningKey) Sign(n NarInfo) string {
	sig := ed25519.Sign(k.Private, []byte(n.Fingerprint()))
	return fmt.Sprintf("%s:%s", k.Name, base64.StdEncoding.EncodeToString(sig))
}

// Verify checks a Nix `Sig:` value against a NarInfo and PublicKey.
func (p PublicKey) Verify(n NarInfo, sigSpec string) bool {
	name, b64, ok := strings.Cut(strings.TrimSpace(sigSpec), ":")
	if !ok || name != p.Name {
		return false
	}
	sig, err := base64.StdEncoding.DecodeString(b64)
	if err != nil || len(sig) != ed25519.SignatureSize {
		return false
	}
	return ed25519.Verify(p.Public, []byte(n.Fingerprint()), sig)
}

// Render formats a complete Nix `.narinfo` document.
func (n NarInfo) Render() string {
	var b strings.Builder
	fmt.Fprintf(&b, "StorePath: %s\n", n.StorePath)
	fmt.Fprintf(&b, "URL: %s\n", n.URL)
	fmt.Fprintf(&b, "Compression: %s\n", n.Compression)
	fmt.Fprintf(&b, "FileHash: %s\n", n.FileHash)
	fmt.Fprintf(&b, "FileSize: %d\n", n.FileSize)
	fmt.Fprintf(&b, "NarHash: %s\n", n.NarHash)
	fmt.Fprintf(&b, "NarSize: %d\n", n.NarSize)
	if len(n.References) > 0 {
		basenames := make([]string, len(n.References))
		for i, r := range n.References {
			basenames[i] = StoreBasename(r)
		}
		sort.Strings(basenames)
		fmt.Fprintf(&b, "References: %s\n", strings.Join(basenames, " "))
	}
	if n.Deriver != "" {
		fmt.Fprintf(&b, "Deriver: %s\n", StoreBasename(n.Deriver))
	}
	if n.Sig != "" {
		fmt.Fprintf(&b, "Sig: %s\n", n.Sig)
	}
	return b.String()
}
