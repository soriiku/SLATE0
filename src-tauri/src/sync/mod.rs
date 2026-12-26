pub mod crdt;
pub mod envelope;
pub mod folder_sync;
pub mod gdrive;

use rusqlite::{params, Connection, OptionalExtension};
use serde::Serialize;
use ulid::Ulid;
use crate::error::AppResult;

#[derive(Debug, Clone, Serialize)]
pub struct SyncStatus {
    pub gdrive_connected: bool,
    pub gdrive_client_id: String,
    pub sync_folder_path: String,
    pub last_sync_at: Option<String>,
    pub device_id: String,
    pub last_result: String,
}

pub fn get_sync_state(conn: &Connection, key: &str) -> AppResult<Option<String>> {
    Ok(conn
        .query_row(
            "SELECT value FROM sync_state WHERE key = ?1",
            params![key],
            |r| r.get(0),
        )
        .optional()?)
}

pub fn set_sync_state(conn: &Connection, key: &str, value: &str) -> AppResult<()> {
    conn.execute(
        "INSERT INTO sync_state (key, value) VALUES (?1, ?2)
         ON CONFLICT(key) DO UPDATE SET value = excluded.value",
        params![key, value],
    )?;
    Ok(())
}

pub fn get_or_create_device_id(conn: &Connection) -> AppResult<String> {
    if let Some(id) = get_sync_state(conn, "device_id")? {
        return Ok(id);
    }
    let id = Ulid::new().to_string();
    set_sync_state(conn, "device_id", &id)?;
    Ok(id)
}
