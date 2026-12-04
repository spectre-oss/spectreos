package nix

import (
	"bytes"
	"context"
	"crypto/sha256"
	"fmt"
	"io"
	"os"
	"os/exec"

	"github.com/klauspost/compress/zstd"
)

type CompressedNAR struct {
	TempFile string
	NarHash  string // sha256:<nixbase32>
	NarSize  int64
	FileHash string // sha256:<nixbase32>
	FileSize int64
	NarKey   string // nar/<file_hash_nixbase32>.nar.zst
}

func (c *CompressedNAR) Cleanup() {
	if c != nil && c.TempFile != "" {
		_ = os.Remove(c.TempFile)
	}
}

type countingWriter struct {
	w io.Writer
	n int64
}

func (c *countingWriter) Write(p []byte) (int, error) {
	n, err := c.w.Write(p)
	c.n += int64(n)
	return n, err
}

// DumpAndCompressNAR streams a store path through zstd
// into a temporary file while computing both uncompressed NarHash/NarSize and
// compressed FileHash/FileSize in a single pass.
func DumpAndCompressNAR(ctx context.Context, storeRoot string, storePath string) (*CompressedNAR, error) {
	command := "nix-store"
	args := []string{"--dump", storePath}
	if storeRoot != "" {
		// Legacy --dump always reads a filesystem path. The modern command
		// resolves the logical path through the explicitly selected store.
		command = "nix"
		args = []string{"--extra-experimental-features", "nix-command", "store", "dump-path", "--store", storeRoot, storePath}
	}
	cmd := exec.CommandContext(ctx, command, args...)
	stdout, err := cmd.StdoutPipe()
	if err != nil {
		return nil, fmt.Errorf("NAR dump stdout pipe: %w", err)
	}
	var stderr bytes.Buffer
	cmd.Stderr = &stderr
	if err := cmd.Start(); err != nil {
		return nil, fmt.Errorf("start NAR dump for %s: %w", storePath, err)
	}

	res, compErr := CompressNARReader(stdout)
	waitErr := cmd.Wait()
	if compErr != nil {
		res.Cleanup()
		return nil, fmt.Errorf("compress NAR for %s: %w (stderr: %s)", storePath, compErr, stderr.String())
	}
	if waitErr != nil {
		res.Cleanup()
		return nil, fmt.Errorf("NAR dump for %s failed: %w (stderr: %s)", storePath, waitErr, stderr.String())
	}
	return res, nil
}

// CompressNARReader reads an uncompressed NAR stream, compresses it with zstd to a temp file,
// and computes exact Nix SHA-256 nixbase32 hashes for both uncompressed and compressed data.
func CompressNARReader(r io.Reader) (*CompressedNAR, error) {
	tmp, err := os.CreateTemp("", "spectre-nar-*.nar.zst")
	if err != nil {
		return nil, fmt.Errorf("create temp nar file: %w", err)
	}
	tmpPath := tmp.Name()
	cleanup := func() {
		_ = tmp.Close()
		_ = os.Remove(tmpPath)
	}

	fileHasher := sha256.New()
	fileCount := &countingWriter{w: io.MultiWriter(tmp, fileHasher)}
	zw, err := zstd.NewWriter(fileCount, zstd.WithEncoderLevel(zstd.SpeedDefault))
	if err != nil {
		cleanup()
		return nil, fmt.Errorf("init zstd encoder: %w", err)
	}

	narHasher := sha256.New()
	narCount := &countingWriter{w: io.MultiWriter(zw, narHasher)}

	if _, err := io.Copy(narCount, r); err != nil {
		_ = zw.Close()
		cleanup()
		return nil, fmt.Errorf("stream nar: %w", err)
	}
	if err := zw.Close(); err != nil {
		cleanup()
		return nil, fmt.Errorf("finish zstd stream: %w", err)
	}
	if err := tmp.Close(); err != nil {
		_ = os.Remove(tmpPath)
		return nil, fmt.Errorf("close temp nar: %w", err)
	}

	var narSum, fileSum [32]byte
	copy(narSum[:], narHasher.Sum(nil))
	copy(fileSum[:], fileHasher.Sum(nil))

	fileB32 := EncodeNixBase32(fileSum[:])
	return &CompressedNAR{
		TempFile: tmpPath,
		NarHash:  FormatSHA256NixBase32(narSum),
		NarSize:  narCount.n,
		FileHash: "sha256:" + fileB32,
		FileSize: fileCount.n,
		NarKey:   fmt.Sprintf("nar/%s.nar.zst", fileB32),
	}, nil
}
