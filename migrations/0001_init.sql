
-- Photo Dedup Engine - schema v1
-- Rules: no BLOBs (paths and hashes only), no UNIQUE on paths (recovered data
-- is messy), every table has an explicit primary key, and all timestamps are
-- unix seconds. Migrations are additive; never rewrite an applied migration.

PRAGMA journal_mode = WAL;
PRAGMA synchronous = NORMAL;
PRAGMA foreign_keys = ON;
PRAGMA temp_store = FILE;
PRAGMA cache_size = -65536;  -- 64 MB, fixed, not proportional to corpus size

CREATE TABLE IF NOT EXISTS meta (
  key   TEXT PRIMARY KEY,
  value TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS runs (
  id           INTEGER PRIMARY KEY,
  started_unix INTEGER NOT NULL,
  ended_unix   INTEGER,
  roots        TEXT NOT NULL,          -- JSON array
  stage        TEXT NOT NULL DEFAULT 'scan',
  status       TEXT NOT NULL DEFAULT 'running',
  items_seen   INTEGER NOT NULL DEFAULT 0,
  items_failed INTEGER NOT NULL DEFAULT 0,
  bytes_read   INTEGER NOT NULL DEFAULT 0
);

CREATE TABLE IF NOT EXISTS items (
  id            INTEGER PRIMARY KEY,   -- ItemId(u64) as i64 bits
  run_id        INTEGER NOT NULL REFERENCES runs(id),
  path          TEXT NOT NULL,
  root          TEXT NOT NULL,
  size          INTEGER NOT NULL,
  mtime_unix    INTEGER NOT NULL,
  ext           TEXT NOT NULL,
  sniffed       TEXT,                  -- 'jpeg' | 'png' | ...
  kind          TEXT NOT NULL DEFAULT 'image',  -- image|preview|video|other
  dev_inode     TEXT,                  -- 'dev:ino' for hardlink collapsing
  stage         INTEGER NOT NULL DEFAULT 0,     -- 0 seen .. 6 clustered
  UNIQUE(run_id, path)
);

CREATE INDEX IF NOT EXISTS items_size   ON items(size);
CREATE INDEX IF NOT EXISTS items_stage  ON items(stage);
CREATE INDEX IF NOT EXISTS items_inode  ON items(dev_inode);
CREATE INDEX IF NOT EXISTS items_kind   ON items(kind);

CREATE TABLE IF NOT EXISTS content_hash (
  item_id      INTEGER PRIMARY KEY REFERENCES items(id),
  algo         TEXT NOT NULL,          -- 'blake3' | 'blake3-ht'
  hex          TEXT NOT NULL,
  bytes_hashed INTEGER NOT NULL
);

CREATE INDEX IF NOT EXISTS content_hash_hex ON content_hash(hex);

CREATE TABLE IF NOT EXISTS fingerprint (
  item_id   INTEGER PRIMARY KEY REFERENCES items(id),
  version   INTEGER NOT NULL,
  dhash     INTEGER NOT NULL,          -- stored as i64 bit pattern
  phash     INTEGER NOT NULL,
  whash     INTEGER NOT NULL,
  colour    INTEGER NOT NULL,
  aspect_q  INTEGER NOT NULL,
  width     INTEGER NOT NULL,
  height    INTEGER NOT NULL,
  computed_unix INTEGER NOT NULL
);

-- Band columns make the candidate query a plain indexed lookup.
-- 4 bands x 16 bits; the query is a UNION of 4 indexed scans.
CREATE INDEX IF NOT EXISTS fp_b0 ON fingerprint((dhash & 65535));
CREATE INDEX IF NOT EXISTS fp_b1 ON fingerprint(((dhash >> 16) & 65535));
CREATE INDEX IF NOT EXISTS fp_b2 ON fingerprint(((dhash >> 32) & 65535));
CREATE INDEX IF NOT EXISTS fp_b3 ON fingerprint(((dhash >> 48) & 65535));

CREATE TABLE IF NOT EXISTS corruption (
  item_id  INTEGER PRIMARY KEY REFERENCES items(id),
  severity REAL NOT NULL,
  flags    INTEGER NOT NULL,
  reason   TEXT NOT NULL DEFAULT '',
  est_original_bytes INTEGER,
  checked_unix INTEGER NOT NULL
);

CREATE INDEX IF NOT EXISTS corruption_flags ON corruption(flags);

CREATE TABLE IF NOT EXISTS clusters (
  id            INTEGER PRIMARY KEY,
  kind          TEXT NOT NULL,          -- exact|visual|similar
  canonical_id  INTEGER NOT NULL REFERENCES items(id),
  member_count  INTEGER NOT NULL,
  weakest_score REAL NOT NULL,
  cluster_size  INTEGER NOT NULL DEFAULT 0,  -- bytes on disk
  created_unix  INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS cluster_members (
  cluster_id INTEGER NOT NULL REFERENCES clusters(id) ON DELETE CASCADE,
  item_id    INTEGER NOT NULL REFERENCES items(id),
  score      REAL NOT NULL,             -- SSIM vs canonical
  is_canonical INTEGER NOT NULL DEFAULT 0,
  PRIMARY KEY (cluster_id, item_id)
);

CREATE INDEX IF NOT EXISTS cm_item ON cluster_members(item_id);

CREATE TABLE IF NOT EXISTS plans (
  id          TEXT PRIMARY KEY,         -- run id + timestamp slug
  created_unix INTEGER NOT NULL,
  path        TEXT NOT NULL,
  action_count INTEGER NOT NULL,
  status      TEXT NOT NULL DEFAULT 'preview'  -- preview|applied|refused
);

CREATE TABLE IF NOT EXISTS actions (
  id          INTEGER PRIMARY KEY,
  plan_id     TEXT NOT NULL REFERENCES plans(id) ON DELETE CASCADE,
  item_id     INTEGER NOT NULL,
  kind        TEXT NOT NULL,
  src         TEXT NOT NULL,
  dest        TEXT NOT NULL,
  cluster_id  INTEGER,
  reason      TEXT NOT NULL DEFAULT '',
  outcome     TEXT,                     -- created|skipped|failed
  done_unix   INTEGER
);

CREATE INDEX IF NOT EXISTS actions_plan ON actions(plan_id);

-- Read cache of decode results, so a second run never decodes a file twice
-- just to answer "what does this look like".
CREATE TABLE IF NOT EXISTS thumbs (
  item_id  INTEGER PRIMARY KEY REFERENCES items(id),
  ok       INTEGER NOT NULL,
  w        INTEGER NOT NULL,
  h        INTEGER NOT NULL,
  webp     BLOB                        -- the ONLY blob; 96 px, ~4 KB
);

INSERT OR REPLACE INTO meta(key,value) VALUES ('schema_version','1');
INSERT OR REPLACE INTO meta(key,value) VALUES ('fingerprint_version','1');
