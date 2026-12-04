//go:build !embed_env

package nixcache

// EmbeddedEnvironment is empty when compiled without `-tags embed_env` (e.g. `go test ./...`).
var EmbeddedEnvironment []byte
