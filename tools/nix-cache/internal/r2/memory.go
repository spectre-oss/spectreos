package r2

import (
	"context"
	"crypto/sha256"
	"encoding/hex"
	"fmt"
	"os"
	"sort"
	"strings"
	"sync"
)

type memObject struct {
	data         []byte
	etag         string
	contentType  string
	cacheControl string
}

// MemoryStore is an in-memory, goroutine-safe ObjectStore used for unit and integration tests.
type MemoryStore struct {
	mu      sync.Mutex
	objects map[string]memObject
	Puts    []string
	Deletes []string
}

func NewMemoryStore() *MemoryStore {
	return &MemoryStore{
		objects: map[string]memObject{},
	}
}

func computeETag(data []byte) string {
	sum := sha256.Sum256(data)
	return `"` + hex.EncodeToString(sum[:16]) + `"`
}

func (m *MemoryStore) Head(_ context.Context, key string) (*ObjectInfo, bool, error) {
	m.mu.Lock()
	defer m.mu.Unlock()
	obj, ok := m.objects[key]
	if !ok {
		return nil, false, nil
	}
	return &ObjectInfo{
		Key:         key,
		Size:        int64(len(obj.data)),
		ETag:        obj.etag,
		ContentType: obj.contentType,
	}, true, nil
}

func (m *MemoryStore) PutBytes(_ context.Context, key string, data []byte, opts PutOptions) (string, error) {
	m.mu.Lock()
	defer m.mu.Unlock()
	if opts.IfMatch != "" {
		existing, ok := m.objects[key]
		if !ok || existing.etag != opts.IfMatch {
			return "", fmt.Errorf("precondition failed for %s: expected etag %s", key, opts.IfMatch)
		}
	}
	cp := make([]byte, len(data))
	copy(cp, data)
	etag := computeETag(cp)
	m.objects[key] = memObject{
		data:         cp,
		etag:         etag,
		contentType:  opts.ContentType,
		cacheControl: opts.CacheControl,
	}
	m.Puts = append(m.Puts, key)
	return etag, nil
}

func (m *MemoryStore) PutFile(ctx context.Context, key string, filePath string, _ int64, opts PutOptions) (string, error) {
	data, err := os.ReadFile(filePath)
	if err != nil {
		return "", err
	}
	return m.PutBytes(ctx, key, data, opts)
}

func (m *MemoryStore) GetBytes(_ context.Context, key string) ([]byte, string, bool, error) {
	m.mu.Lock()
	defer m.mu.Unlock()
	obj, ok := m.objects[key]
	if !ok {
		return nil, "", false, nil
	}
	cp := make([]byte, len(obj.data))
	copy(cp, obj.data)
	return cp, obj.etag, true, nil
}

func (m *MemoryStore) Delete(_ context.Context, key string) error {
	m.mu.Lock()
	defer m.mu.Unlock()
	delete(m.objects, key)
	m.Deletes = append(m.Deletes, key)
	return nil
}

func (m *MemoryStore) ListKeys(_ context.Context, prefix string) ([]ObjectInfo, error) {
	m.mu.Lock()
	defer m.mu.Unlock()
	keys := make([]string, 0, len(m.objects))
	for k := range m.objects {
		if prefix == "" || strings.HasPrefix(k, prefix) {
			keys = append(keys, k)
		}
	}
	sort.Strings(keys)
	out := make([]ObjectInfo, 0, len(keys))
	for _, k := range keys {
		obj := m.objects[k]
		out = append(out, ObjectInfo{
			Key:         k,
			Size:        int64(len(obj.data)),
			ETag:        obj.etag,
			ContentType: obj.contentType,
		})
	}
	return out, nil
}
