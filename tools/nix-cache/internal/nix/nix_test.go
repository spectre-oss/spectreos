package nix

import (
	"bytes"
	"crypto/sha256"
	"net/http"
	"net/http/httptest"
	"os"
	"os/exec"
	"path/filepath"
	"strings"
	"testing"

	"github.com/klauspost/compress/zstd"
)

func TestNixBase32KnownVector(t *testing.T) {
	// Known Nix SHA-256 nixbase32 vector for empty input `""`:
	// `nix hash file --type sha256 --base32 /dev/null`
	sum := sha256.Sum256(nil)
	got := EncodeNixBase32(sum[:])
	want := "0mdqa9w1p6cmli6976v4wi0sw9r4p5prkj7lzfd1877wk11c9c73"
	if got != want {
		t.Fatalf("EncodeNixBase32(sha256(\"\")) = %q, want %q", got, want)
	}
	decoded, err := DecodeNixBase32(got)
	if err != nil {
		t.Fatalf("DecodeNixBase32 failed: %v", err)
	}
	if !bytes.Equal(decoded, sum[:]) {
		t.Fatalf("roundtrip mismatch: got %x, want %x", decoded, sum[:])
	}

	// Verify SRI -> nixbase32 and hex -> nixbase32 normalization against the same empty SHA-256 vector.
	wantFull := "sha256:" + want
	for _, input := range []string{
		wantFull,
		"sha256-47DEQpj8HBSa+/TImW+5JCeuQeRkm5NMpJWZG3hSuFU=",
		"sha256:e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855",
	} {
		norm, err := NormalizeSHA256ToNixBase32(input)
		if err != nil {
			t.Fatalf("NormalizeSHA256ToNixBase32(%q) error: %v", input, err)
		}
		if norm != wantFull {
			t.Fatalf("NormalizeSHA256ToNixBase32(%q) = %q, want %q", input, norm, wantFull)
		}
	}
}

func TestSignVerifyAndRenderNarInfo(t *testing.T) {
	secStr, pubStr, err := GenerateKeyPair("cache.spectre.foo-1")
	if err != nil {
		t.Fatalf("GenerateKeyPair: %v", err)
	}
	sk, err := ParseSecretKey(secStr)
	if err != nil {
		t.Fatalf("ParseSecretKey: %v", err)
	}
	pk, err := ParsePublicKey(pubStr)
	if err != nil {
		t.Fatalf("ParsePublicKey: %v", err)
	}
	if sk.PublicKey().String() != pubStr {
		t.Fatalf("derived pubkey %q != %q", sk.PublicKey().String(), pubStr)
	}

	info := NarInfo{
		StorePath:   "/nix/store/00000000000000000000000000000000-wisp-0.2.1",
		URL:         "nar/0mdqa9w1p6cmli6976v4wi0sw9r4p5prkj7lzfd1877wk11c9c73.nar.zst",
		Compression: "zstd",
		FileHash:    "sha256:0mdqa9w1p6cmli6976v4wi0sw9r4p5prkj7lzfd1877wk11c9c73",
		FileSize:    1234,
		NarHash:     "sha256:0mdqa9w1p6cmli6976v4wi0sw9r4p5prkj7lzfd1877wk11c9c73",
		NarSize:     4096,
		References: []string{
			"/nix/store/zzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzz-wayland-1.23",
			"/nix/store/aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa-glibc-2.40",
		},
		Deriver: "/nix/store/bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb-wisp-0.2.1.drv",
	}
	// Fingerprint must sort full store paths with commas.
	wantFP := "1;/nix/store/00000000000000000000000000000000-wisp-0.2.1;sha256:0mdqa9w1p6cmli6976v4wi0sw9r4p5prkj7lzfd1877wk11c9c73;4096;/nix/store/aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa-glibc-2.40,/nix/store/zzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzz-wayland-1.23"
	if got := info.Fingerprint(); got != wantFP {
		t.Fatalf("Fingerprint = %q, want %q", got, wantFP)
	}

	info.Sig = sk.Sign(info)
	if !pk.Verify(info, info.Sig) {
		t.Fatalf("signature verification failed for %q", info.Sig)
	}
	tampered := info
	tampered.NarSize++
	if pk.Verify(tampered, info.Sig) {
		t.Fatal("expected verification failure on tampered NarSize")
	}

	rendered := info.Render()
	if !strings.Contains(rendered, "References: aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa-glibc-2.40 zzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzz-wayland-1.23\n") {
		t.Fatalf("References line should use sorted basenames:\n%s", rendered)
	}
	if !strings.Contains(rendered, "Deriver: bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb-wisp-0.2.1.drv\n") {
		t.Fatalf("Deriver line should use basename:\n%s", rendered)
	}
}

func TestCompressNARReader(t *testing.T) {
	payload := bytes.Repeat([]byte("spectreos-nar-payload-"), 1024)
	res, err := CompressNARReader(bytes.NewReader(payload))
	if err != nil {
		t.Fatalf("CompressNARReader: %v", err)
	}
	defer res.Cleanup()

	if res.NarSize != int64(len(payload)) {
		t.Fatalf("NarSize = %d, want %d", res.NarSize, len(payload))
	}
	wantSum := sha256.Sum256(payload)
	if res.NarHash != FormatSHA256NixBase32(wantSum) {
		t.Fatalf("NarHash = %q, want %q", res.NarHash, FormatSHA256NixBase32(wantSum))
	}
	compressed, err := os.ReadFile(res.TempFile)
	if err != nil {
		t.Fatalf("read temp file: %v", err)
	}
	if int64(len(compressed)) != res.FileSize {
		t.Fatalf("FileSize = %d, file bytes = %d", res.FileSize, len(compressed))
	}
	zr, err := zstd.NewReader(bytes.NewReader(compressed))
	if err != nil {
		t.Fatalf("zstd reader: %v", err)
	}
	defer zr.Close()
	var decompressed bytes.Buffer
	if _, err := decompressed.ReadFrom(zr); err != nil {
		t.Fatalf("decompress: %v", err)
	}
	if !bytes.Equal(decompressed.Bytes(), payload) {
		t.Fatal("decompressed payload mismatch")
	}
}

func TestParsePathInfoJSONBothFormats(t *testing.T) {
	objJSON := `{
		"/nix/store/00000000000000000000000000000000-wisp-0.2.1": {
			"narHash": "sha256-abc",
			"narSize": 512,
			"references": ["/nix/store/aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa-glibc-2.40"]
		}
	}`
	infos, err := ParsePathInfoJSON([]byte(objJSON))
	if err != nil || len(infos) != 1 || infos[0].StoreHash != "00000000000000000000000000000000" {
		t.Fatalf("object parse failed: infos=%+v err=%v", infos, err)
	}

	arrJSON := `[{
		"path": "/nix/store/00000000000000000000000000000000-wisp-0.2.1",
		"narHash": "sha256-abc",
		"narSize": 512,
		"references": []
	}]`
	infos2, err := ParsePathInfoJSON([]byte(arrJSON))
	if err != nil || len(infos2) != 1 || infos2[0].StoreHash != "00000000000000000000000000000000" {
		t.Fatalf("array parse failed: infos=%+v err=%v", infos2, err)
	}
}

func TestUpstreamChecker(t *testing.T) {
	srv := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		if r.Method == http.MethodHead && r.URL.Path == "/aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa.narinfo" {
			w.WriteHeader(http.StatusOK)
			return
		}
		w.WriteHeader(http.StatusNotFound)
	}))
	defer srv.Close()

	chk := NewUpstreamChecker([]string{srv.URL})
	if ok, src := chk.Exists(t.Context(), "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"); !ok || src != srv.URL {
		t.Fatalf("expected hit from %s, got ok=%v src=%q", srv.URL, ok, src)
	}
	if ok, _ := chk.Exists(t.Context(), "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb"); ok {
		t.Fatal("expected miss for unknown store hash")
	}
}

func TestResolveBuildClosureRealNix(t *testing.T) {
	if _, err := exec.LookPath("nix-build"); err != nil {
		t.Skip("nix-build not available")
	}
	if _, err := exec.LookPath("nix"); err != nil {
		t.Skip("nix not available")
	}

	tmpDir := t.TempDir()
	storeDir := filepath.Join(tmpDir, "store")
	outLink := filepath.Join(tmpDir, "result")

	expr := `
let
  lib = derivation {
    name = "custom-build-lib";
    system = builtins.currentSystem;
    builder = "/bin/sh";
    args = ["-c" "echo libdata > $out"];
  };
in derivation {
  name = "final-image";
  system = builtins.currentSystem;
  builder = "/bin/sh";
  args = ["-c" "read x < ${lib}; echo \"img:$x\" > $out"];
}
`
	cmd := exec.CommandContext(t.Context(), "nix-build",
		"--store", storeDir,
		"--option", "build-users-group", "",
		"--option", "sandbox", "false",
		"-o", outLink,
		"--expr", expr,
	)
	if out, err := cmd.CombinedOutput(); err != nil {
		t.Fatalf("nix-build fixture failed: %v\n%s", err, string(out))
	}

	roots, runtimePaths, buildPaths, err := ResolveBuildClosure(t.Context(), storeDir, []string{outLink})
	if err != nil {
		t.Fatalf("ResolveBuildClosure: %v", err)
	}
	if len(roots) != 1 || !strings.HasSuffix(roots[0], "-final-image") {
		t.Fatalf("unexpected roots: %v", roots)
	}
	if len(runtimePaths) != 1 || !strings.HasSuffix(runtimePaths[0].StorePath, "-final-image") {
		t.Fatalf("unexpected runtimePaths: %+v", runtimePaths)
	}
	if len(buildPaths) != 1 || !strings.HasSuffix(buildPaths[0].StorePath, "-custom-build-lib") {
		t.Fatalf("expected custom-build-lib in buildPaths, got: %+v", buildPaths)
	}
	if !strings.HasPrefix(buildPaths[0].NarHash, "sha256:") || len(buildPaths[0].NarHash) != 7+52 {
		t.Fatalf("expected canonical sha256:<52-char-nixbase32> NarHash, got %q", buildPaths[0].NarHash)
	}
}
