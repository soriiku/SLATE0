pub mod migrations;
pub mod parser;
pub mod repo;

use crate::error::AppResult;
use rusqlite::Connection;
use std::path::Path;

pub fn open_database(path: &Path) -> AppResult<Connection> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let conn = Connection::open(path)?;
    configure_and_migrate(&conn)?;
    Ok(conn)
}

pub fn configure_and_migrate(conn: &Connection) -> AppResult<()> {
    conn.execute_batch(
        "PRAGMA journal_mode = WAL;
         PRAGMA foreign_keys = ON;
         PRAGMA busy_timeout = 5000;",
    )?;
    migrations::run_migrations(conn)?;
    Ok(())
}
