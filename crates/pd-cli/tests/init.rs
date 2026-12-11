use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

#[test]
fn init_creates_and_reopens_a_versioned_database() -> Result<(), Box<dyn std::error::Error>> {
    let unique = SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos();
    let directory = std::env::temp_dir().join(format!("pd-init-{}-{unique}", std::process::id()));
    let executable = env!("CARGO_BIN_EXE_pd");

    for _ in 0..2 {
        let status = Command::new(executable)
            .arg("init")
            .arg(&directory)
            .status()?;
        assert!(status.success(), "initialization failed with {status}");
    }

    let connection = rusqlite::Connection::open(directory.join("index.sqlite"))?;
    let version: i64 = connection.query_row("PRAGMA user_version", [], |row| row.get(0))?;
    assert_eq!(version, 1);
    let table_count: i64 = connection.query_row(
        "SELECT COUNT(*) FROM sqlite_master WHERE type = 'table' AND name = 'items'",
        [],
        |row| row.get(0),
    )?;
    assert_eq!(table_count, 1);
    Ok(())
}

#[test]
fn init_refuses_newer_schema() -> Result<(), Box<dyn std::error::Error>> {
    let unique = SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos();
    let directory = std::env::temp_dir().join(format!("pd-newer-{}-{unique}", std::process::id()));
    std::fs::create_dir_all(&directory)?;
    let connection = rusqlite::Connection::open(directory.join("index.sqlite"))?;
    connection.pragma_update(None, "user_version", 2)?;
    drop(connection);

    let status = Command::new(env!("CARGO_BIN_EXE_pd"))
        .arg("init")
        .arg(&directory)
        .status()?;
    assert!(!status.success());
    let connection = rusqlite::Connection::open(directory.join("index.sqlite"))?;
    let version: i64 = connection.query_row("PRAGMA user_version", [], |row| row.get(0))?;
    assert_eq!(version, 2);
    Ok(())
}

#[test]
fn failed_migration_rolls_back_schema_version_and_tables() -> Result<(), Box<dyn std::error::Error>>
{
    let unique = SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos();
    let directory =
        std::env::temp_dir().join(format!("pd-rollback-{}-{unique}", std::process::id()));
    std::fs::create_dir_all(&directory)?;
    let connection = rusqlite::Connection::open(directory.join("index.sqlite"))?;
    connection.execute_batch("CREATE TABLE items(id INTEGER PRIMARY KEY);")?;
    drop(connection);

    let status = Command::new(env!("CARGO_BIN_EXE_pd"))
        .arg("init")
        .arg(&directory)
        .status()?;
    assert!(!status.success());
    let connection = rusqlite::Connection::open(directory.join("index.sqlite"))?;
    let version: i64 = connection.query_row("PRAGMA user_version", [], |row| row.get(0))?;
    assert_eq!(version, 0);
    let count: i64 = connection.query_row(
        "SELECT COUNT(*) FROM sqlite_master WHERE type = 'table' AND name = 'runs'",
        [],
        |row| row.get(0),
    )?;
    assert_eq!(count, 0);
    Ok(())
}
