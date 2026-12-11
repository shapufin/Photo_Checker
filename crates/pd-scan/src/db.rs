//! SQLite initialization shared by the CLI and scanner.

use anyhow::{bail, Context};
use rusqlite::{Connection, TransactionBehavior};
use std::path::Path;
use std::time::Duration;

const SCHEMA_VERSION: i64 = 1;
const INITIAL_SCHEMA: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../migrations/0001_init.sql"
));

pub struct Db {
    pub connection: Connection,
}

impl Db {
    pub fn open(path: &Path, busy_timeout_ms: u64) -> anyhow::Result<Self> {
        let mut connection = Connection::open(path)
            .with_context(|| format!("opening database {}", path.display()))?;
        connection.busy_timeout(Duration::from_millis(busy_timeout_ms))?;
        let version: i64 = connection.pragma_query_value(None, "user_version", |row| row.get(0))?;
        if version > SCHEMA_VERSION {
            bail!("database schema version {version} is newer than supported {SCHEMA_VERSION}");
        }
        connection.execute_batch(
            "PRAGMA journal_mode = WAL;
             PRAGMA synchronous = NORMAL;
             PRAGMA foreign_keys = ON;
             PRAGMA temp_store = FILE;
             PRAGMA cache_size = -65536;",
        )?;

        if version == 0 {
            // Connection-level pragmas above cannot be changed within a transaction.
            let schema = INITIAL_SCHEMA
                .lines()
                .filter(|line| !line.trim_start().starts_with("PRAGMA "))
                .collect::<Vec<_>>()
                .join("\n");
            let transaction =
                connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
            let current: i64 =
                transaction.pragma_query_value(None, "user_version", |row| row.get(0))?;
            if current > SCHEMA_VERSION {
                bail!("database schema version {current} is newer than supported {SCHEMA_VERSION}");
            }
            if current == 0 {
                transaction.execute_batch(&schema)?;
                transaction.pragma_update(None, "user_version", SCHEMA_VERSION)?;
            }
            transaction.commit()?;
        }
        Ok(Self { connection })
    }
}
