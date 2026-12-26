use crate::db::repo;
use crate::error::{AppError, AppResult};
use crate::security::validation::validate_id;
use crate::storage;
use crate::sync::crdt::{apply_local_note_update, merge_remote_delta, MergedNoteFields};
use crate::sync::envelope::{pack_envelope, unpack_envelope};
use crate::sync::{get_or_create_device_id, set_sync_state};
use rusqlite::{params, Connection, OptionalExtension};
use serde::Serialize;
use std::path::{Path, PathBuf};
use ulid::Ulid;

#[derive(Debug, Clone, Serialize)]
pub struct SyncRunReport {
    pub pushed_deltas: i64,
    pub pulled_deltas: i64,
    pub pushed_blobs: i64,
    pub pulled_blobs: i64,
    pub synced_at: String,
}

fn validate_sync_dir(raw: &str) -> AppResult<PathBuf> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(AppError::Validation("Sync folder path is empty.".into()));
    }
    let path = PathBuf::from(trimmed);
    if !path.is_absolute() {
        return Err(AppError::Validation("Sync folder must be an absolute path.".into()));
    }
    std::fs::create_dir_all(&path)?;
    let canon = std::fs::canonicalize(&path)?;
    Ok(canon)
}

pub fn run_folder_sync(
    conn: &Connection,
    app_data_dir: &Path,
    sync_dir_raw: &str,
    sync_passphrase: Option<&str>,
) -> AppResult<SyncRunReport> {
    let root = validate_sync_dir(sync_dir_raw)?;
    let deltas_dir = root.join("deltas");
    let blobs_dir = root.join("blobs");
    std::fs::create_dir_all(&deltas_dir)?;
    std::fs::create_dir_all(&blobs_dir)?;

    let device_id = get_or_create_device_id(conn)?;
    let mut pushed_deltas = 0i64;
    let mut pulled_deltas = 0i64;
    let mut pushed_blobs = 0i64;
    let mut pulled_blobs = 0i64;

    // 1. Pull unseen remote deltas first and merge via yrs CRDT
    let seen_key = "folder_seen_deltas";
    let mut seen: std::collections::HashSet<String> = super::get_sync_state(conn, seen_key)?
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default();

    for entry in std::fs::read_dir(&deltas_dir)? {
        let entry = entry?;
        let fname = entry.file_name().to_string_lossy().to_string();
        if !fname.ends_with(".s0d") || fname.starts_with(&format!("{device_id}_")) || seen.contains(&fname) {
            continue;
        }
        // Refuse symlinks pointing outside sync folder
        let meta = std::fs::symlink_metadata(entry.path())?;
        if meta.file_type().is_symlink() {
            continue;
        }
        let bytes = std::fs::read(entry.path())?;
        let (env, delta) = unpack_envelope(&bytes, sync_passphrase)?;
        let note_id = validate_id(&env.note_id)?.to_string();
        apply_merged_note(conn, &note_id, &delta)?;
        seen.insert(fname);
        pulled_deltas += 1;
    }

    // 2. Push local unlocked notes as immutable CRDT delta files
    let mut stmt = conn.prepare(
        "SELECT id, title, doc_type, content, paper_style, is_pinned, updated_at, deleted_at
         FROM notes WHERE is_locked = 0",
    )?;
    let local_notes: Vec<MergedNoteFields> = stmt
        .query_map([], |r| {
            Ok(MergedNoteFields {
                note_id: r.get(0)?,
                title: r.get(1)?,
                doc_type: r.get(2)?,
                content: r.get(3)?,
                paper_style: r.get(4)?,
                is_pinned: r.get::<_, i64>(5)? != 0,
                updated_at: r.get(6)?,
                deleted_at: r.get(7)?,
            })
        })?
        .collect::<Result<_, _>>()?;

    for note in local_notes {
        let existing_crdt: Option<Vec<u8>> = conn
            .query_row(
                "SELECT state_blob FROM note_crdt WHERE note_id = ?1",
                params![note.note_id],
                |r| r.get(0),
            )
            .optional()?;
        let res = apply_local_note_update(existing_crdt.as_deref(), &note)?;
        if res.delta_update.len() > 2 {
            let env_bytes = pack_envelope(&device_id, &note.note_id, &res.delta_update, sync_passphrase)?;
            let fname = format!("{device_id}_{}.s0d", Ulid::new());
            let target = deltas_dir.join(&fname);
            let tmp = deltas_dir.join(format!("{fname}.tmp"));
            std::fs::write(&tmp, env_bytes)?;
            std::fs::rename(&tmp, &target)?;
            seen.insert(fname);
            pushed_deltas += 1;
        }
        let now = chrono::Utc::now().to_rfc3339();
        conn.execute(
            "INSERT INTO note_crdt (note_id, state_blob, state_vector, updated_at)
             VALUES (?1, ?2, ?3, ?4)
             ON CONFLICT(note_id) DO UPDATE SET state_blob = excluded.state_blob,
                state_vector = excluded.state_vector, updated_at = excluded.updated_at",
            params![note.note_id, res.full_state, res.state_vector, now],
        )?;
    }

    // 3. Mirror CAS attachment blobs (content-addressed, immutable)
    let local_blobs = storage::blobs_dir(app_data_dir);
    if local_blobs.exists() {
        for entry in std::fs::read_dir(&local_blobs)? {
            let entry = entry?;
            let sha = entry.file_name().to_string_lossy().to_string();
            if sha.len() != 64 || !sha.chars().all(|c| c.is_ascii_hexdigit()) {
                continue;
            }
            let dest = blobs_dir.join(format!("{sha}.s0b"));
            if !dest.exists() {
                std::fs::copy(entry.path(), dest)?;
                pushed_blobs += 1;
            }
        }
    }
    for entry in std::fs::read_dir(&blobs_dir)? {
        let entry = entry?;
        let fname = entry.file_name().to_string_lossy().to_string();
        if let Some(sha) = fname.strip_suffix(".s0b") {
            if sha.len() == 64 && sha.chars().all(|c| c.is_ascii_hexdigit()) {
                let dest = storage::blobs_dir(app_data_dir).join(sha);
                if !dest.exists() {
                    let bytes = std::fs::read(entry.path())?;
                    storage::write_blob(app_data_dir, &bytes)?;
                    pulled_blobs += 1;
                }
            }
        }
    }

    let now = chrono::Utc::now().to_rfc3339();
    set_sync_state(conn, seen_key, &serde_json::to_string(&seen).unwrap_or_else(|_| "[]".into()))?;
    set_sync_state(conn, "last_sync_at", &now)?;
    set_sync_state(
        conn,
        "last_result",
        &format!("FOLDER SYNCED (+{pushed_deltas}/-{pulled_deltas})"),
    )?;

    Ok(SyncRunReport {
        pushed_deltas,
        pulled_deltas,
        pushed_blobs,
        pulled_blobs,
        synced_at: now,
    })
}

pub fn apply_merged_note(conn: &Connection, note_id: &str, remote_delta: &[u8]) -> AppResult<()> {
    let existing_crdt: Option<Vec<u8>> = conn
        .query_row(
            "SELECT state_blob FROM note_crdt WHERE note_id = ?1",
            params![note_id],
            |r| r.get(0),
        )
        .optional()?;
    let (full_state, state_vector, merged) = merge_remote_delta(existing_crdt.as_deref(), remote_delta)?;

    let exists: Option<i64> = conn
        .query_row("SELECT is_locked FROM notes WHERE id = ?1", params![note_id], |r| r.get(0))
        .optional()?;

    match exists {
        Some(1) => return Ok(()), // Never overwrite encrypted locked note with remote plaintext
        Some(0) => {
            repo::upsert_synced_note(conn, note_id, &merged)?;
        }
        _ => {
            repo::upsert_synced_note(conn, note_id, &merged)?;
        }
    }

    let now = chrono::Utc::now().to_rfc3339();
    conn.execute(
        "INSERT INTO note_crdt (note_id, state_blob, state_vector, updated_at)
         VALUES (?1, ?2, ?3, ?4)
         ON CONFLICT(note_id) DO UPDATE SET state_blob = excluded.state_blob,
            state_vector = excluded.state_vector, updated_at = excluded.updated_at",
        params![note_id, full_state, state_vector, now],
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::configure_and_migrate;

    #[test]
    fn syncs_two_independent_databases_with_e2ee() {
        let tmp = std::env::temp_dir().join(format!("slate0_sync_test_{}", Ulid::new()));
        let app_a = tmp.join("app_a");
        let app_b = tmp.join("app_b");
        let shared = tmp.join("shared");
        std::fs::create_dir_all(&app_a).unwrap();
        std::fs::create_dir_all(&app_b).unwrap();

        let conn_a = Connection::open_in_memory().unwrap();
        let conn_b = Connection::open_in_memory().unwrap();
        configure_and_migrate(&conn_a).unwrap();
        configure_and_migrate(&conn_b).unwrap();

        let created = repo::create_note(&conn_a, None, Some("Synced Note"), Some("markdown"), Some("Hello from A"), None).unwrap();

        let rep_a = run_folder_sync(&conn_a, &app_a, shared.to_str().unwrap(), Some("e2ee-pass-1")).unwrap();
        assert_eq!(rep_a.pushed_deltas, 1);

        let rep_b = run_folder_sync(&conn_b, &app_b, shared.to_str().unwrap(), Some("e2ee-pass-1")).unwrap();
        assert_eq!(rep_b.pulled_deltas, 1);

        let fetched = repo::get_note(&conn_b, &created.id).unwrap();
        assert_eq!(fetched.title, "Synced Note");
        assert_eq!(fetched.content, "Hello from A");

        let _ = std::fs::remove_dir_all(&tmp);
    }
}
