//go:build !unix

package cache

// AcquireLock is a no-op fallback on non-Unix platforms.
func AcquireLock(_ string) (func(), error) {
	return func() {}, nil
}
