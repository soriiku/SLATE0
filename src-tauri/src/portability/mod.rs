use crate::crypto::{decrypt_bytes, derive_key, encrypt_bytes, random_salt};
use crate::db::repo;
use crate::error::{AppError, AppResult};
use crate::sync::crdt::MergedNoteFields;
use base64::{engine::general_purpose::STANDARD as B64, Engine as _};
use rusqlite::Connection;
use serde::{Deserialize, Serialize};

const BACKUP_FORMAT: &str = "SLATE0_BACKUP_V1";

#[derive(Debug, Clone, Serialize, Deserialize)]
struct BackupEnvelope {
    format: String,
    exported_at: String,
    encrypted: bool,
    salt_b64: Option<String>,
    nonce_b64: Option<String>,
    payload_b64: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct BackupPayload {
    folders: Vec<BackupFolder>,
    notes: Vec<BackupNote>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct BackupFolder {
    id: String,
    parent_id: Option<String>,
    name: String,
    icon: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct BackupNote {
    id: String,
    folder_id: Option<String>,
    title: String,
    doc_type: String,
    content: String,
    paper_style: String,
    is_pinned: bool,
    updated_at: String,
    deleted_at: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ImportReport {
    pub folders_imported: i64,
    pub notes_imported: i64,
}

pub fn export_backup(conn: &Connection, passphrase: Option<&str>) -> AppResult<String> {
    let mut f_stmt = conn.prepare(
        "SELECT id, parent_id, name, icon FROM folders WHERE deleted_at IS NULL ORDER BY sort_order ASC",
    )?;
    let folders = f_stmt
        .query_map([], |r| {
            Ok(BackupFolder {
                id: r.get(0)?,
                parent_id: r.get(1)?,
                name: r.get(2)?,
                icon: r.get(3)?,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;

    let mut n_stmt = conn.prepare(
        "SELECT id, folder_id, title, doc_type, content, paper_style, is_pinned, updated_at, deleted_at
         FROM notes WHERE is_locked = 0 ORDER BY updated_at DESC",
    )?;
    let notes = n_stmt
        .query_map([], |r| {
            Ok(BackupNote {
                id: r.get(0)?,
                folder_id: r.get(1)?,
                title: r.get(2)?,
                doc_type: r.get(3)?,
                content: r.get(4)?,
                paper_style: r.get(5)?,
                is_pinned: r.get::<_, i64>(6)? != 0,
                updated_at: r.get(7)?,
                deleted_at: r.get(8)?,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;

    let payload_bytes = serde_json::to_vec(&BackupPayload { folders, notes })
        .map_err(|_| AppError::Internal)?;

    let (encrypted, salt_b64, nonce_b64, payload_b64) = match passphrase.filter(|p| !p.is_empty()) {
        Some(pass) => {
            let salt = random_salt();
            let key = derive_key(pass, &salt)?;
            let (ct, nonce) = encrypt_bytes(&key, &payload_bytes)?;
            (true, Some(B64.encode(salt)), Some(B64.encode(nonce)), B64.encode(ct))
        }
        None => (false, None, None, B64.encode(payload_bytes)),
    };

    serde_json::to_string_pretty(&BackupEnvelope {
        format: BACKUP_FORMAT.to_string(),
        exported_at: chrono::Utc::now().to_rfc3339(),
        encrypted,
        salt_b64,
        nonce_b64,
        payload_b64,
    })
    .map_err(|_| AppError::Internal)
}

pub fn import_backup(
    conn: &Connection,
    raw_json: &str,
    passphrase: Option<&str>,
) -> AppResult<ImportReport> {
    let env: BackupEnvelope = serde_json::from_str(raw_json)
        .map_err(|_| AppError::Validation("Invalid SLATE(0) backup file.".into()))?;
    if env.format != BACKUP_FORMAT {
        return Err(AppError::Validation("Unsupported backup format version.".into()));
    }
    let raw_bytes = B64
        .decode(env.payload_b64.as_bytes())
        .map_err(|_| AppError::Validation("Corrupted backup payload.".into()))?;

    let payload_bytes = if env.encrypted {
        let pass = passphrase
            .filter(|p| !p.is_empty())
            .ok_or_else(|| AppError::Validation("Passphrase required for encrypted backup.".into()))?;
        let salt = B64
            .decode(env.salt_b64.as_deref().unwrap_or("").as_bytes())
            .map_err(|_| AppError::Validation("Missing backup salt.".into()))?;
        let nonce = B64
            .decode(env.nonce_b64.as_deref().unwrap_or("").as_bytes())
            .map_err(|_| AppError::Validation("Missing backup nonce.".into()))?;
        let key = derive_key(pass, &salt)?;
        decrypt_bytes(&key, &raw_bytes, &nonce)?
    } else {
        raw_bytes
    };

    let payload: BackupPayload = serde_json::from_slice(&payload_bytes)
        .map_err(|_| AppError::Validation("Invalid backup contents.".into()))?;

    let mut folders_imported = 0i64;
    for f in payload.folders {
        let exists: i64 = conn.query_row(
            "SELECT COUNT(*) FROM folders WHERE id = ?1",
            rusqlite::params![f.id],
            |r| r.get(0),
        )?;
        if exists == 0 {
            let now = chrono::Utc::now().to_rfc3339();
            conn.execute(
                "INSERT INTO folders (id, parent_id, name, icon, sort_order, created_at, updated_at)
                 VALUES (?1, NULL, ?2, ?3, 0, ?4, ?4)",
                rusqlite::params![f.id, f.name, f.icon, now],
            )?;
            folders_imported += 1;
        }
    }

    let mut notes_imported = 0i64;
    for n in payload.notes {
        let fields = MergedNoteFields {
            note_id: n.id.clone(),
            title: n.title,
            doc_type: n.doc_type,
            content: n.content,
            paper_style: n.paper_style,
            is_pinned: n.is_pinned,
            updated_at: n.updated_at,
            deleted_at: n.deleted_at,
        };
        repo::upsert_synced_note(conn, &n.id, &fields)?;
        notes_imported += 1;
    }

    Ok(ImportReport {
        folders_imported,
        notes_imported,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::configure_and_migrate;

    #[test]
    fn encrypted_backup_export_and_import_roundtrip() {
        let c1 = Connection::open_in_memory().unwrap();
        let c2 = Connection::open_in_memory().unwrap();
        configure_and_migrate(&c1).unwrap();
        configure_and_migrate(&c2).unwrap();

        let _ = repo::create_note(&c1, None, Some("Backup Test"), Some("markdown"), Some("Secret data"), None).unwrap();
        let archive = export_backup(&c1, Some("backup-pass-123")).unwrap();
        assert!(!archive.contains("Secret data"));

        assert!(import_backup(&c2, &archive, Some("wrong-pass")).is_err());
        let rep = import_backup(&c2, &archive, Some("backup-pass-123")).unwrap();
        assert_eq!(rep.notes_imported, 1);
    }
}
