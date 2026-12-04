//go:build embed_env

package nixcache

import _ "embed"

// EmbeddedEnvironment holds the build-time embedded environment.yml bytes.
// Built strictly via `make build` (`-tags embed_env`).
//
//go:embed environment.yml
var EmbeddedEnvironment []byte
