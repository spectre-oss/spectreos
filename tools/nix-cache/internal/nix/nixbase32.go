package nix

import (
	"encoding/base64"
	"encoding/hex"
	"fmt"
	"path"
	"strings"
)

// Exact Nix base32 alphabet (omits e, o, t, u).
const nixBase32Alphabet = "0123456789abcdfghijklmnpqrsvwxyz"

var nixBase32Rev [256]int8

func init() {
	for i := range nixBase32Rev {
		nixBase32Rev[i] = -1
	}
	for i := 0; i < len(nixBase32Alphabet); i++ {
		nixBase32Rev[nixBase32Alphabet[i]] = int8(i)
	}
}

// EncodeNixBase32 encodes raw hash bytes using Nix's reversed-order base32 encoding
// (matching Nix's `Hash::to_string(Base32)` in libutil/hash.cc).
func EncodeNixBase32(src []byte) string {
	if len(src) == 0 {
		return ""
	}
	outLen := (len(src)*8 - 1)/5 + 1
	out := make([]byte, outLen)
	for n := outLen - 1; n >= 0; n-- {
		b := n * 5
		i := b / 8
		j := b % 8
		c := src[i] >> j
		if i+1 < len(src) {
			c |= src[i+1] << (8 - j)
		}
		out[outLen-1-n] = nixBase32Alphabet[c&0x1f]
	}
	return string(out)
}

// DecodeNixBase32 decodes a Nix base32 string back into raw hash bytes.
func DecodeNixBase32(s string) ([]byte, error) {
	if s == "" {
		return nil, nil
	}
	outLen := len(s) * 5 / 8
	out := make([]byte, outLen)
	for n := 0; n < len(s); n++ {
		ch := s[len(s)-1-n]
		digit := nixBase32Rev[ch]
		if digit < 0 {
			return nil, fmt.Errorf("invalid nixbase32 character %q", ch)
		}
		b := n * 5
		i := b / 8
		j := b % 8
		if i < outLen {
			out[i] |= byte(digit) << j
		}
		if i+1 < outLen {
			out[i+1] |= byte(digit) >> (8 - j)
		} else if j > 0 && (byte(digit)>>(8-j)) != 0 {
			return nil, fmt.Errorf("non-zero trailing bits in nixbase32")
		}
	}
	return out, nil
}

// FormatSHA256NixBase32 formats a 32-byte SHA-256 digest as `sha256:<52-char-nixbase32>`.
func FormatSHA256NixBase32(sum [32]byte) string {
	return "sha256:" + EncodeNixBase32(sum[:])
}

// NormalizeSHA256ToNixBase32 converts a Nix SHA-256 hash in SRI (`sha256-<base64>`),
// hex (`sha256:<64-hex>`), or nixbase32 (`sha256:<52-nixbase32>`) form into canonical
// `sha256:<52-char-nixbase32>` format required by `.narinfo` and Ed25519 fingerprints.
func NormalizeSHA256ToNixBase32(h string) (string, error) {
	h = strings.TrimSpace(h)
	if h == "" {
		return "", fmt.Errorf("empty sha256 hash")
	}
	if strings.HasPrefix(h, "sha256-") {
		raw, err := base64.StdEncoding.DecodeString(strings.TrimPrefix(h, "sha256-"))
		if err != nil {
			return "", fmt.Errorf("decode SRI sha256 %q: %w", h, err)
		}
		if len(raw) != 32 {
			return "", fmt.Errorf("unexpected SRI sha256 length %d", len(raw))
		}
		var sum [32]byte
		copy(sum[:], raw)
		return FormatSHA256NixBase32(sum), nil
	}
	if strings.HasPrefix(h, "sha256:") {
		rest := strings.TrimPrefix(h, "sha256:")
		switch len(rest) {
		case 52:
			raw, err := DecodeNixBase32(rest)
			if err != nil || len(raw) != 32 {
				return "", fmt.Errorf("invalid nixbase32 sha256 %q", h)
			}
			return h, nil
		case 64:
			raw, err := hex.DecodeString(rest)
			if err != nil || len(raw) != 32 {
				return "", fmt.Errorf("invalid hex sha256 %q", h)
			}
			var sum [32]byte
			copy(sum[:], raw)
			return FormatSHA256NixBase32(sum), nil
		default:
			return "", fmt.Errorf("unsupported sha256 hash length %d in %q", len(rest), h)
		}
	}
	return "", fmt.Errorf("unsupported hash format %q (expected sha256:... or sha256-...)", h)
}

// ExtractStoreHash extracts the 32-character Nix store hash from `/nix/store/<hash>-<name>`.
func ExtractStoreHash(storePath string) (string, error) {
	base := path.Base(strings.TrimRight(storePath, "/"))
	if len(base) < 34 || base[32] != '-' {
		return "", fmt.Errorf("invalid nix store path %q", storePath)
	}
	hashPart := base[:32]
	for i := 0; i < len(hashPart); i++ {
		if nixBase32Rev[hashPart[i]] < 0 {
			return "", fmt.Errorf("invalid nix store hash in %q", storePath)
		}
	}
	return hashPart, nil
}

// StoreBasename returns `<hash>-<name>` for a full store path.
func StoreBasename(storePath string) string {
	return path.Base(strings.TrimRight(storePath, "/"))
}
