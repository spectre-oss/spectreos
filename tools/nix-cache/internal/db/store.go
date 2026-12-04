package db

import (
	"context"
	"database/sql"
	_ "embed"
	"fmt"
	"os"
	"path/filepath"
	"strings"
	"time"

	_ "modernc.org/sqlite"
)

//go:embed schema.sql
var schemaSQL string

const (
	OriginUploaded        = "uploaded"
	OriginUpstreamSkipped = "upstream_skipped"

	LayerKindRuntime = "runtime"
	LayerKindBuild   = "build"
)

type Store struct {
	db   *sql.DB
	path string
}

type StorePathRecord struct {
	StoreHash   string
	StorePath   string
	NarHash     string
	NarSize     int64
	FileHash    string
	FileSize    int64
	NarKey      string
	Compression string
	Deriver     string
	Signature   string
	Origin      string
	UpstreamURL string
	UploadedAt  int64
	LastSeenAt  int64
	DeletedAt   *int64
}

type RootRecord struct {
	ID            int64
	App           string
	Version       string
	Arch          string
	RootStoreHash string
	RootStorePath string
	Pinned        bool
	CreatedAt     int64
	RetiredAt     *int64
}

type ChannelRecord struct {
	Name          string
	App           string
	Version       string
	Arch          string
	RootStoreHash string
	RootStorePath string
	UpdatedAt     int64
}

type Stats struct {
	ActiveRoots      int64
	PinnedRoots      int64
	RetiredRoots     int64
	LiveUploaded     int64
	LiveUploadedBytes int64
	DeadUploaded     int64
	DeadUploadedBytes int64
	UpstreamSkipped  int64
	Channels         int64
	LastPushAt       int64
	LastGCAt         int64
}

// Open opens (or creates) the SQLite state database and applies the schema.
func Open(dbPath string) (*Store, error) {
	if dbPath != ":memory:" {
		if err := os.MkdirAll(filepath.Dir(dbPath), 0o700); err != nil {
			return nil, fmt.Errorf("create db directory: %w", err)
		}
	}
	sqlDB, err := sql.Open("sqlite", dbPath)
	if err != nil {
		return nil, fmt.Errorf("open sqlite %s: %w", dbPath, err)
	}
	// Single connection keeps SQLite WAL writes serialized cleanly inside one process.
	sqlDB.SetMaxOpenConns(1)
	if _, err := sqlDB.Exec(schemaSQL); err != nil {
		_ = sqlDB.Close()
		return nil, fmt.Errorf("apply sqlite schema: %w", err)
	}
	return &Store{db: sqlDB, path: dbPath}, nil
}

func (s *Store) Close() error {
	if s == nil || s.db == nil {
		return nil
	}
	return s.db.Close()
}

func (s *Store) Path() string {
	return s.path
}

// GetStorePath returns the active (non-deleted) record for a store hash, or nil if absent/deleted.
func (s *Store) GetStorePath(ctx context.Context, storeHash string) (*StorePathRecord, error) {
	row := s.db.QueryRowContext(ctx, `
		SELECT store_hash, store_path, nar_hash, nar_size, file_hash, file_size,
		       nar_key, compression, deriver, signature, origin, upstream_url,
		       uploaded_at, last_seen_at, deleted_at
		FROM store_paths
		WHERE store_hash = ? AND deleted_at IS NULL
	`, storeHash)
	var r StorePathRecord
	var del sql.NullInt64
	err := row.Scan(
		&r.StoreHash, &r.StorePath, &r.NarHash, &r.NarSize, &r.FileHash, &r.FileSize,
		&r.NarKey, &r.Compression, &r.Deriver, &r.Signature, &r.Origin, &r.UpstreamURL,
		&r.UploadedAt, &r.LastSeenAt, &del,
	)
	if err == sql.ErrNoRows {
		return nil, nil
	}
	if err != nil {
		return nil, err
	}
	if del.Valid {
		v := del.Int64
		r.DeletedAt = &v
	}
	return &r, nil
}

// TouchStorePath updates `last_seen_at` for an already-known store path.
func (s *Store) TouchStorePath(ctx context.Context, storeHash string, now int64) error {
	_, err := s.db.ExecContext(ctx, `
		UPDATE store_paths SET last_seen_at = ? WHERE store_hash = ? AND deleted_at IS NULL
	`, now, storeHash)
	return err
}

// UpsertStorePath inserts or refreshes a store path record (clearing deleted_at on re-upload).
func (s *Store) UpsertStorePath(ctx context.Context, r StorePathRecord) error {
	_, err := s.db.ExecContext(ctx, `
		INSERT INTO store_paths (
			store_hash, store_path, nar_hash, nar_size, file_hash, file_size,
			nar_key, compression, deriver, signature, origin, upstream_url,
			uploaded_at, last_seen_at, deleted_at
		) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, NULL)
		ON CONFLICT(store_hash) DO UPDATE SET
			store_path   = excluded.store_path,
			nar_hash     = excluded.nar_hash,
			nar_size     = excluded.nar_size,
			file_hash    = excluded.file_hash,
			file_size    = excluded.file_size,
			nar_key      = excluded.nar_key,
			compression  = excluded.compression,
			deriver      = excluded.deriver,
			signature    = excluded.signature,
			origin       = excluded.origin,
			upstream_url = excluded.upstream_url,
			uploaded_at  = excluded.uploaded_at,
			last_seen_at = excluded.last_seen_at,
			deleted_at   = NULL
	`, r.StoreHash, r.StorePath, r.NarHash, r.NarSize, r.FileHash, r.FileSize,
		r.NarKey, r.Compression, r.Deriver, r.Signature, r.Origin, r.UpstreamURL,
		r.UploadedAt, r.LastSeenAt)
	return err
}

// ReplaceRefs updates outgoing dependency edges for `fromHash`.
func (s *Store) ReplaceRefs(ctx context.Context, fromHash string, toHashes []string) error {
	tx, err := s.db.BeginTx(ctx, nil)
	if err != nil {
		return err
	}
	defer tx.Rollback()

	if _, err := tx.ExecContext(ctx, `DELETE FROM store_refs WHERE from_hash = ?`, fromHash); err != nil {
		return err
	}
	stmt, err := tx.PrepareContext(ctx, `INSERT OR IGNORE INTO store_refs (from_hash, to_hash) VALUES (?, ?)`)
	if err != nil {
		return err
	}
	defer stmt.Close()
	for _, to := range toHashes {
		if to == "" || to == fromHash {
			continue
		}
		if _, err := stmt.ExecContext(ctx, fromHash, to); err != nil {
			return err
		}
	}
	return tx.Commit()
}

// RegisterRoot inserts or updates a named GC root (unretiring it if re-pushed).
func (s *Store) RegisterRoot(ctx context.Context, r RootRecord) (int64, error) {
	pinned := 0
	if r.Pinned {
		pinned = 1
	}
	_, err := s.db.ExecContext(ctx, `
		INSERT INTO roots (app, version, arch, root_store_hash, root_store_path, pinned, created_at, retired_at)
		VALUES (?, ?, ?, ?, ?, ?, ?, NULL)
		ON CONFLICT(app, version, arch) DO UPDATE SET
			root_store_hash = excluded.root_store_hash,
			root_store_path = excluded.root_store_path,
			pinned          = MAX(roots.pinned, excluded.pinned),
			created_at      = excluded.created_at,
			retired_at      = NULL
	`, r.App, r.Version, r.Arch, r.RootStoreHash, r.RootStorePath, pinned, r.CreatedAt)
	if err != nil {
		return 0, err
	}
	var id int64
	err = s.db.QueryRowContext(ctx, `SELECT id FROM roots WHERE app = ? AND version = ? AND arch = ?`, r.App, r.Version, r.Arch).Scan(&id)
	return id, err
}

// ReplaceRootLayers replaces the explicit store-hash layers (runtime and/or build-time)
// owned by `rootID` so non-runtime build layers (libs, -dev headers, cross-compiled tools,
// Cargo vendor layers) remain live while this root is active or pinned, and become dead
// when the root is retired.
func (s *Store) ReplaceRootLayers(ctx context.Context, rootID int64, runtimeHashes, buildHashes []string) error {
	tx, err := s.db.BeginTx(ctx, nil)
	if err != nil {
		return err
	}
	defer tx.Rollback()

	if _, err := tx.ExecContext(ctx, `DELETE FROM root_layers WHERE root_id = ?`, rootID); err != nil {
		return err
	}
	stmt, err := tx.PrepareContext(ctx, `
		INSERT INTO root_layers (root_id, store_hash, layer_kind)
		VALUES (?, ?, ?)
		ON CONFLICT(root_id, store_hash) DO UPDATE SET
			layer_kind = CASE
				WHEN root_layers.layer_kind = 'runtime' OR excluded.layer_kind = 'runtime' THEN 'runtime'
				ELSE 'build'
			END
	`)
	if err != nil {
		return err
	}
	defer stmt.Close()

	for _, h := range runtimeHashes {
		if h == "" {
			continue
		}
		if _, err := stmt.ExecContext(ctx, rootID, h, LayerKindRuntime); err != nil {
			return err
		}
	}
	for _, h := range buildHashes {
		if h == "" {
			continue
		}
		if _, err := stmt.ExecContext(ctx, rootID, h, LayerKindBuild); err != nil {
			return err
		}
	}
	return tx.Commit()
}

// RetireByVersion marks matching roots retired (skips pinned unless force == true).
func (s *Store) RetireByVersion(ctx context.Context, app, version, arch string, force bool, now int64) (int64, error) {
	q := `UPDATE roots SET retired_at = ? WHERE retired_at IS NULL AND app = ? AND version = ?`
	args := []any{now, app, version}
	if arch != "" {
		q += ` AND arch = ?`
		args = append(args, arch)
	}
	if !force {
		q += ` AND pinned = 0`
	}
	res, err := s.db.ExecContext(ctx, q, args...)
	if err != nil {
		return 0, err
	}
	return res.RowsAffected()
}

// RetireKeepLast keeps the newest `keepLast` unretired roots per (app, arch) and retires older non-pinned roots.
func (s *Store) RetireKeepLast(ctx context.Context, app, arch string, keepLast int, force bool, now int64) (int64, error) {
	if keepLast < 0 {
		keepLast = 0
	}
	query := `SELECT id, arch, pinned FROM roots WHERE retired_at IS NULL AND app = ?`
	args := []any{app}
	if arch != "" {
		query += ` AND arch = ?`
		args = append(args, arch)
	}
	query += ` ORDER BY arch ASC, created_at DESC, id DESC`

	rows, err := s.db.QueryContext(ctx, query, args...)
	if err != nil {
		return 0, err
	}
	defer rows.Close()

	perArchCount := map[string]int{}
	var toRetire []int64
	for rows.Next() {
		var id int64
		var a string
		var pinned int
		if err := rows.Scan(&id, &a, &pinned); err != nil {
			return 0, err
		}
		perArchCount[a]++
		if perArchCount[a] > keepLast && (force || pinned == 0) {
			toRetire = append(toRetire, id)
		}
	}
	if err := rows.Err(); err != nil {
		return 0, err
	}
	if len(toRetire) == 0 {
		return 0, nil
	}

	tx, err := s.db.BeginTx(ctx, nil)
	if err != nil {
		return 0, err
	}
	defer tx.Rollback()
	for _, id := range toRetire {
		if _, err := tx.ExecContext(ctx, `UPDATE roots SET retired_at = ? WHERE id = ?`, now, id); err != nil {
			return 0, err
		}
	}
	if err := tx.Commit(); err != nil {
		return 0, err
	}
	return int64(len(toRetire)), nil
}

// SetRootPinned pins or unpins a root identified by numeric ID or `app@version`.
func (s *Store) SetRootPinned(ctx context.Context, selector string, pinned bool) (int64, error) {
	val := 0
	if pinned {
		val = 1
	}
	if app, ver, ok := strings.Cut(selector, "@"); ok {
		res, err := s.db.ExecContext(ctx, `UPDATE roots SET pinned = ? WHERE app = ? AND version = ?`, val, app, ver)
		if err != nil {
			return 0, err
		}
		return res.RowsAffected()
	}
	res, err := s.db.ExecContext(ctx, `UPDATE roots SET pinned = ? WHERE id = ?`, val, selector)
	if err != nil {
		return 0, err
	}
	return res.RowsAffected()
}

// LiveHashes returns the full set of store hashes reachable from all active or pinned roots
// (including their tracked runtime/build layers and active channels) via recursive traversal of `store_refs`.
func (s *Store) LiveHashes(ctx context.Context) (map[string]struct{}, error) {
	rows, err := s.db.QueryContext(ctx, `
		WITH RECURSIVE live(hash) AS (
			SELECT root_store_hash FROM roots WHERE retired_at IS NULL OR pinned = 1
			UNION
			SELECT rl.store_hash
			FROM root_layers rl
			JOIN roots rt ON rt.id = rl.root_id
			WHERE rt.retired_at IS NULL OR rt.pinned = 1
			UNION
			SELECT root_store_hash FROM channels
			UNION
			SELECT r.to_hash
			FROM store_refs r
			JOIN live l ON r.from_hash = l.hash
		)
		SELECT hash FROM live
	`)
	if err != nil {
		return nil, err
	}
	defer rows.Close()

	out := map[string]struct{}{}
	for rows.Next() {
		var h string
		if err := rows.Scan(&h); err != nil {
			return nil, err
		}
		out[h] = struct{}{}
	}
	return out, rows.Err()
}

// FindDeadUploaded returns uploaded, non-deleted store paths that are unreachable from any
// active/pinned root, root layer, or channel and whose `last_seen_at <= cutoffUnix`.
func (s *Store) FindDeadUploaded(ctx context.Context, cutoffUnix int64) ([]StorePathRecord, error) {
	rows, err := s.db.QueryContext(ctx, `
		WITH RECURSIVE live(hash) AS (
			SELECT root_store_hash FROM roots WHERE retired_at IS NULL OR pinned = 1
			UNION
			SELECT rl.store_hash
			FROM root_layers rl
			JOIN roots rt ON rt.id = rl.root_id
			WHERE rt.retired_at IS NULL OR rt.pinned = 1
			UNION
			SELECT root_store_hash FROM channels
			UNION
			SELECT r.to_hash
			FROM store_refs r
			JOIN live l ON r.from_hash = l.hash
		)
		SELECT sp.store_hash, sp.store_path, sp.nar_hash, sp.nar_size, sp.file_hash, sp.file_size,
		       sp.nar_key, sp.compression, sp.deriver, sp.signature, sp.origin, sp.upstream_url,
		       sp.uploaded_at, sp.last_seen_at
		FROM store_paths sp
		WHERE sp.origin = 'uploaded'
		  AND sp.deleted_at IS NULL
		  AND sp.last_seen_at <= ?
		  AND sp.store_hash NOT IN (SELECT hash FROM live)
		ORDER BY sp.last_seen_at ASC
	`, cutoffUnix)
	if err != nil {
		return nil, err
	}
	defer rows.Close()

	var out []StorePathRecord
	for rows.Next() {
		var r StorePathRecord
		if err := rows.Scan(
			&r.StoreHash, &r.StorePath, &r.NarHash, &r.NarSize, &r.FileHash, &r.FileSize,
			&r.NarKey, &r.Compression, &r.Deriver, &r.Signature, &r.Origin, &r.UpstreamURL,
			&r.UploadedAt, &r.LastSeenAt,
		); err != nil {
			return nil, err
		}
		out = append(out, r)
	}
	return out, rows.Err()
}

// LiveNarKeyRefCount counts how many non-deleted uploaded store paths still reference `narKey`
// excluding `excludeStoreHash`.
func (s *Store) LiveNarKeyRefCount(ctx context.Context, narKey string, excludeStoreHash string) (int64, error) {
	if narKey == "" {
		return 0, nil
	}
	var count int64
	err := s.db.QueryRowContext(ctx, `
		SELECT COUNT(*) FROM store_paths
		WHERE nar_key = ? AND deleted_at IS NULL AND origin = 'uploaded' AND store_hash != ?
	`, narKey, excludeStoreHash).Scan(&count)
	return count, err
}

// MarkDeleted marks a store path deleted in SQLite.
func (s *Store) MarkDeleted(ctx context.Context, storeHash string, now int64) error {
	_, err := s.db.ExecContext(ctx, `UPDATE store_paths SET deleted_at = ? WHERE store_hash = ?`, now, storeHash)
	return err
}

// RecordGCRun persists a GC audit entry.
func (s *Store) RecordGCRun(ctx context.Context, now int64, deletedPaths, deletedNars, reclaimedBytes, orphans int64) error {
	_, err := s.db.ExecContext(ctx, `
		INSERT INTO gc_runs (ran_at, deleted_paths, deleted_nars, reclaimed_bytes, orphans_deleted)
		VALUES (?, ?, ?, ?, ?)
	`, now, deletedPaths, deletedNars, reclaimedBytes, orphans)
	return err
}

// UpsertChannel records a published OTA channel pointer.
func (s *Store) UpsertChannel(ctx context.Context, ch ChannelRecord) error {
	_, err := s.db.ExecContext(ctx, `
		INSERT INTO channels (name, app, version, arch, root_store_hash, root_store_path, updated_at)
		VALUES (?, ?, ?, ?, ?, ?, ?)
		ON CONFLICT(name) DO UPDATE SET
			app             = excluded.app,
			version         = excluded.version,
			arch            = excluded.arch,
			root_store_hash = excluded.root_store_hash,
			root_store_path = excluded.root_store_path,
			updated_at      = excluded.updated_at
	`, ch.Name, ch.App, ch.Version, ch.Arch, ch.RootStoreHash, ch.RootStorePath, ch.UpdatedAt)
	return err
}

func (s *Store) ListChannels(ctx context.Context) ([]ChannelRecord, error) {
	rows, err := s.db.QueryContext(ctx, `
		SELECT name, app, version, arch, root_store_hash, root_store_path, updated_at
		FROM channels ORDER BY name ASC
	`)
	if err != nil {
		return nil, err
	}
	defer rows.Close()
	var out []ChannelRecord
	for rows.Next() {
		var c ChannelRecord
		if err := rows.Scan(&c.Name, &c.App, &c.Version, &c.Arch, &c.RootStoreHash, &c.RootStorePath, &c.UpdatedAt); err != nil {
			return nil, err
		}
		out = append(out, c)
	}
	return out, rows.Err()
}

func (s *Store) DeleteChannel(ctx context.Context, name string) (int64, error) {
	res, err := s.db.ExecContext(ctx, `DELETE FROM channels WHERE name = ?`, name)
	if err != nil {
		return 0, err
	}
	return res.RowsAffected()
}

// CheckGraphIntegrity returns store hashes that are reachable from active/pinned roots,
// root layers, or channels but missing (or marked deleted) in `store_paths`.
// Synthetic `.drv` roots (from partial/WIP build-layer pushes) are excluded from the seed check
// because `.drv` files are never uploaded to binary caches; their realized `root_layers` are checked.
func (s *Store) CheckGraphIntegrity(ctx context.Context) ([]string, error) {
	rows, err := s.db.QueryContext(ctx, `
		WITH RECURSIVE live(hash) AS (
			SELECT root_store_hash FROM roots WHERE (retired_at IS NULL OR pinned = 1) AND root_store_path NOT LIKE '%.drv'
			UNION
			SELECT rl.store_hash
			FROM root_layers rl
			JOIN roots rt ON rt.id = rl.root_id
			WHERE rt.retired_at IS NULL OR rt.pinned = 1
			UNION
			SELECT root_store_hash FROM channels
			UNION
			SELECT r.to_hash
			FROM store_refs r
			JOIN live l ON r.from_hash = l.hash
		)
		SELECT l.hash
		FROM live l
		LEFT JOIN store_paths sp ON sp.store_hash = l.hash AND sp.deleted_at IS NULL
		WHERE sp.store_hash IS NULL
		ORDER BY l.hash ASC
	`)
	if err != nil {
		return nil, err
	}
	defer rows.Close()
	var missing []string
	for rows.Next() {
		var h string
		if err := rows.Scan(&h); err != nil {
			return nil, err
		}
		missing = append(missing, h)
	}
	return missing, rows.Err()
}

// IntegrityCheck runs SQLite's built-in `PRAGMA integrity_check`.
func (s *Store) IntegrityCheck(ctx context.Context) error {
	var res string
	if err := s.db.QueryRowContext(ctx, `PRAGMA integrity_check`).Scan(&res); err != nil {
		return err
	}
	if res != "ok" {
		return fmt.Errorf("sqlite integrity_check failed: %s", res)
	}
	return nil
}

func (s *Store) ListRoots(ctx context.Context, appFilter string) ([]RootRecord, error) {
	q := `SELECT id, app, version, arch, root_store_hash, root_store_path, pinned, created_at, retired_at FROM roots`
	var args []any
	if appFilter != "" {
		q += ` WHERE app = ?`
		args = append(args, appFilter)
	}
	q += ` ORDER BY app ASC, created_at DESC, id DESC`
	rows, err := s.db.QueryContext(ctx, q, args...)
	if err != nil {
		return nil, err
	}
	defer rows.Close()
	var out []RootRecord
	for rows.Next() {
		var r RootRecord
		var pinned int
		var retired sql.NullInt64
		if err := rows.Scan(&r.ID, &r.App, &r.Version, &r.Arch, &r.RootStoreHash, &r.RootStorePath, &pinned, &r.CreatedAt, &retired); err != nil {
			return nil, err
		}
		r.Pinned = pinned != 0
		if retired.Valid {
			v := retired.Int64
			r.RetiredAt = &v
		}
		out = append(out, r)
	}
	return out, rows.Err()
}

func (s *Store) ListUploadedPaths(ctx context.Context, onlyLive bool, onlyDead bool) ([]StorePathRecord, error) {
	liveSet, err := s.LiveHashes(ctx)
	if err != nil {
		return nil, err
	}
	rows, err := s.db.QueryContext(ctx, `
		SELECT store_hash, store_path, nar_hash, nar_size, file_hash, file_size,
		       nar_key, compression, deriver, signature, origin, upstream_url,
		       uploaded_at, last_seen_at
		FROM store_paths
		WHERE origin = 'uploaded' AND deleted_at IS NULL
		ORDER BY last_seen_at DESC
	`)
	if err != nil {
		return nil, err
	}
	defer rows.Close()

	var out []StorePathRecord
	for rows.Next() {
		var r StorePathRecord
		if err := rows.Scan(
			&r.StoreHash, &r.StorePath, &r.NarHash, &r.NarSize, &r.FileHash, &r.FileSize,
			&r.NarKey, &r.Compression, &r.Deriver, &r.Signature, &r.Origin, &r.UpstreamURL,
			&r.UploadedAt, &r.LastSeenAt,
		); err != nil {
			return nil, err
		}
		_, isLive := liveSet[r.StoreHash]
		if onlyLive && !isLive {
			continue
		}
		if onlyDead && isLive {
			continue
		}
		out = append(out, r)
	}
	return out, rows.Err()
}

func (s *Store) Stats(ctx context.Context) (*Stats, error) {
	var st Stats
	_ = s.db.QueryRowContext(ctx, `SELECT COUNT(*) FROM roots WHERE retired_at IS NULL`).Scan(&st.ActiveRoots)
	_ = s.db.QueryRowContext(ctx, `SELECT COUNT(*) FROM roots WHERE pinned = 1`).Scan(&st.PinnedRoots)
	_ = s.db.QueryRowContext(ctx, `SELECT COUNT(*) FROM roots WHERE retired_at IS NOT NULL`).Scan(&st.RetiredRoots)
	_ = s.db.QueryRowContext(ctx, `SELECT COUNT(*) FROM store_paths WHERE origin = 'upstream_skipped' AND deleted_at IS NULL`).Scan(&st.UpstreamSkipped)
	_ = s.db.QueryRowContext(ctx, `SELECT COUNT(*) FROM channels`).Scan(&st.Channels)
	_ = s.db.QueryRowContext(ctx, `SELECT COALESCE(MAX(uploaded_at), 0) FROM store_paths WHERE origin = 'uploaded'`).Scan(&st.LastPushAt)
	_ = s.db.QueryRowContext(ctx, `SELECT COALESCE(MAX(ran_at), 0) FROM gc_runs`).Scan(&st.LastGCAt)

	live, err := s.ListUploadedPaths(ctx, true, false)
	if err != nil {
		return nil, err
	}
	for _, r := range live {
		st.LiveUploaded++
		st.LiveUploadedBytes += r.FileSize
	}
	dead, err := s.ListUploadedPaths(ctx, false, true)
	if err != nil {
		return nil, err
	}
	for _, r := range dead {
		st.DeadUploaded++
		st.DeadUploadedBytes += r.FileSize
	}
	return &st, nil
}

// BackupToFile writes a consistent point-in-time SQLite snapshot using `VACUUM INTO`.
func (s *Store) BackupToFile(ctx context.Context, destPath string) error {
	_ = os.Remove(destPath)
	escaped := strings.ReplaceAll(destPath, "'", "''")
	_, err := s.db.ExecContext(ctx, fmt.Sprintf("VACUUM INTO '%s'", escaped))
	return err
}

func NowUnix() int64 {
	return time.Now().UTC().Unix()
}
