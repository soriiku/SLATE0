use crate::error::{AppError, AppResult};
use crate::security::validation::{
    is_executable_magic, sanitize_filename, validate_attachment_kind, validate_display_mode,
    validate_id, validate_magic_bytes, validate_sha256, MAX_ATTACHMENT_BYTES,
};
use base64::{engine::general_purpose::STANDARD as B64, Engine as _};
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};
use ulid::Ulid;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AttachmentRecord {
    pub id: String,
    pub note_id: String,
    pub note_title: String,
    pub sha256: String,
    pub mime_type: String,
    pub filename: String,
    pub byte_size: i64,
    pub kind: String,
    pub display_mode: String,
    pub ocr_text: String,
    pub transcript_json: String,
    pub annotations_json: String,
    pub is_encrypted: bool,
    pub created_at: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct SaveAttachmentInput {
    pub note_id: String,
    pub filename: String,
    pub kind: String,
    pub data_base64: String,
    pub display_mode: Option<String>,
    pub ocr_text: Option<String>,
    pub transcript_json: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct UpdateAttachmentMetaInput {
    pub id: String,
    pub display_mode: Option<String>,
    pub ocr_text: Option<String>,
    pub transcript_json: Option<String>,
    pub annotations_json: Option<String>,
}

pub fn blobs_dir(app_data_dir: &Path) -> PathBuf {
    app_data_dir.join("blobs")
}

pub fn compute_sha256_hex(bytes: &[u8]) -> String {
    let mut h = Sha256::new();
    h.update(bytes);
    let digest = h.finalize();
    digest.iter().map(|b| format!("{b:02x}")).collect()
}

pub fn write_blob(app_data_dir: &Path, bytes: &[u8]) -> AppResult<String> {
    let sha = compute_sha256_hex(bytes);
    let dir = blobs_dir(app_data_dir);
    std::fs::create_dir_all(&dir)?;
    let path = dir.join(&sha);
    if !path.exists() {
        let tmp = dir.join(format!("{sha}.tmp"));
        std::fs::write(&tmp, bytes)?;
        std::fs::rename(&tmp, &path)?;
    }
    Ok(sha)
}

pub fn read_blob(app_data_dir: &Path, sha256: &str) -> AppResult<Vec<u8>> {
    let clean_sha = validate_sha256(sha256)?;
    let path = blobs_dir(app_data_dir).join(clean_sha);
    if !path.exists() {
        return Err(AppError::NotFound);
    }
    Ok(std::fs::read(path)?)
}

pub fn save_attachment(
    conn: &Connection,
    app_data_dir: &Path,
    input: SaveAttachmentInput,
) -> AppResult<AttachmentRecord> {
    let note_id = validate_id(&input.note_id)?;
    let kind = validate_attachment_kind(&input.kind)?;
    let display_mode = validate_display_mode(input.display_mode.as_deref().unwrap_or("inline"))?;
    let safe_name = sanitize_filename(&input.filename);

    let exists: Option<i64> = conn
        .query_row(
            "SELECT is_locked FROM notes WHERE id = ?1 AND deleted_at IS NULL",
            params![note_id],
            |r| r.get(0),
        )
        .optional()?;
    if exists.is_none() {
        return Err(AppError::NotFound);
    }

    let bytes = B64
        .decode(input.data_base64.as_bytes())
        .map_err(|_| AppError::Validation("Invalid base64 attachment payload.".into()))?;
    if bytes.is_empty() || bytes.len() > MAX_ATTACHMENT_BYTES {
        return Err(AppError::Validation("Attachment must be between 1 byte and 50 MB.".into()));
    }

    // Strict magic-byte file signature validation
    let mime_type = match kind {
        "image" | "pdf" | "audio" => {
            let detected = validate_magic_bytes(&bytes)?;
            let mime = detected.mime_type();
            if kind == "image" && !mime.starts_with("image/") {
                return Err(AppError::Validation("File signature does not match an image.".into()));
            }
            if kind == "pdf" && mime != "application/pdf" {
                return Err(AppError::Validation("File signature does not match a PDF.".into()));
            }
            if kind == "audio" && !mime.starts_with("audio/") {
                return Err(AppError::Validation("File signature does not match audio.".into()));
            }
            mime.to_string()
        }
        "sketch" => {
            let s = std::str::from_utf8(&bytes)
                .map_err(|_| AppError::Validation("Sketch must be valid UTF-8 JSON.".into()))?;
            let parsed: serde_json::Value = serde_json::from_str(s)
                .map_err(|_| AppError::Validation("Sketch must be valid JSON.".into()))?;
            if !parsed.is_object() {
                return Err(AppError::Validation("Invalid sketch document.".into()));
            }
            "application/vnd.slate0.sketch+json".to_string()
        }
        _ => {
            if is_executable_magic(&bytes) {
                return Err(AppError::Validation("Executable files are blocked for security.".into()));
            }
            "application/octet-stream".to_string()
        }
    };

    let sha256 = write_blob(app_data_dir, &bytes)?;
    let id = Ulid::new().to_string();
    let now = chrono::Utc::now().to_rfc3339();
    let ocr = input.ocr_text.unwrap_or_default();
    let transcript = input.transcript_json.unwrap_or_default();

    conn.execute(
        "INSERT INTO attachments (
            id, note_id, sha256, mime_type, filename, byte_size, kind, display_mode,
            ocr_text, transcript_json, annotations_json, is_encrypted, created_at
         ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, '', 0, ?11)",
        params![
            id,
            note_id,
            sha256,
            mime_type,
            safe_name,
            bytes.len() as i64,
            kind,
            display_mode,
            ocr,
            transcript,
            now
        ],
    )?;

    if !ocr.is_empty() || !transcript.is_empty() {
        sync_note_attachment_fts(conn, note_id)?;
    }

    get_attachment(conn, &id)
}

pub fn get_attachment(conn: &Connection, id: &str) -> AppResult<AttachmentRecord> {
    let clean_id = validate_id(id)?;
    let rec = conn
        .query_row(
            "SELECT a.id, a.note_id, COALESCE(n.title, ''), a.sha256, a.mime_type, a.filename,
                    a.byte_size, a.kind, a.display_mode, a.ocr_text, a.transcript_json,
                    a.annotations_json, a.is_encrypted, a.created_at
             FROM attachments a
             JOIN notes n ON n.id = a.note_id
             WHERE a.id = ?1",
            params![clean_id],
            map_attachment,
        )
        .optional()?;
    rec.ok_or(AppError::NotFound)
}

pub fn list_note_attachments(conn: &Connection, note_id: &str) -> AppResult<Vec<AttachmentRecord>> {
    let clean_id = validate_id(note_id)?;
    let mut stmt = conn.prepare(
        "SELECT a.id, a.note_id, COALESCE(n.title, ''), a.sha256, a.mime_type, a.filename,
                a.byte_size, a.kind, a.display_mode, a.ocr_text, a.transcript_json,
                a.annotations_json, a.is_encrypted, a.created_at
         FROM attachments a
         JOIN notes n ON n.id = a.note_id
         WHERE a.note_id = ?1
         ORDER BY a.created_at DESC",
    )?;
    let rows = stmt.query_map(params![clean_id], map_attachment)?;
    Ok(rows.collect::<Result<_, _>>()?)
}

pub fn list_all_attachments(
    conn: &Connection,
    kind: Option<&str>,
) -> AppResult<Vec<AttachmentRecord>> {
    if let Some(k) = kind {
        let clean_k = validate_attachment_kind(k)?;
        let mut stmt = conn.prepare(
            "SELECT a.id, a.note_id, COALESCE(n.title, ''), a.sha256, a.mime_type, a.filename,
                    a.byte_size, a.kind, a.display_mode, a.ocr_text, a.transcript_json,
                    a.annotations_json, a.is_encrypted, a.created_at
             FROM attachments a
             JOIN notes n ON n.id = a.note_id
             WHERE n.deleted_at IS NULL AND n.is_locked = 0 AND a.kind = ?1
             ORDER BY a.created_at DESC
             LIMIT 300",
        )?;
        let rows = stmt.query_map(params![clean_k], map_attachment)?;
        return Ok(rows.collect::<Result<_, _>>()?);
    }

    let mut stmt = conn.prepare(
        "SELECT a.id, a.note_id, COALESCE(n.title, ''), a.sha256, a.mime_type, a.filename,
                a.byte_size, a.kind, a.display_mode, a.ocr_text, a.transcript_json,
                a.annotations_json, a.is_encrypted, a.created_at
         FROM attachments a
         JOIN notes n ON n.id = a.note_id
         WHERE n.deleted_at IS NULL AND n.is_locked = 0
         ORDER BY a.created_at DESC
         LIMIT 300",
    )?;
    let rows = stmt.query_map([], map_attachment)?;
    Ok(rows.collect::<Result<_, _>>()?)
}

pub fn update_attachment_meta(
    conn: &Connection,
    input: UpdateAttachmentMetaInput,
) -> AppResult<AttachmentRecord> {
    let existing = get_attachment(conn, &input.id)?;
    let mode = match input.display_mode {
        Some(ref m) => validate_display_mode(m)?.to_string(),
        None => existing.display_mode.clone(),
    };
    let ocr = input.ocr_text.unwrap_or(existing.ocr_text);
    let transcript = input.transcript_json.unwrap_or(existing.transcript_json);
    let annotations = input.annotations_json.unwrap_or(existing.annotations_json);

    conn.execute(
        "UPDATE attachments
         SET display_mode = ?1, ocr_text = ?2, transcript_json = ?3, annotations_json = ?4
         WHERE id = ?5",
        params![mode, ocr, transcript, annotations, existing.id],
    )?;

    sync_note_attachment_fts(conn, &existing.note_id)?;
    get_attachment(conn, &existing.id)
}

pub fn delete_attachment(
    conn: &Connection,
    app_data_dir: &Path,
    id: &str,
) -> AppResult<()> {
    let existing = get_attachment(conn, id)?;
    conn.execute("DELETE FROM attachments WHERE id = ?1", params![existing.id])?;

    // Garbage-collect blob if no other attachment references its SHA-256
    let refs: i64 = conn.query_row(
        "SELECT COUNT(*) FROM attachments WHERE sha256 = ?1",
        params![existing.sha256],
        |r| r.get(0),
    )?;
    if refs == 0 {
        let blob_path = blobs_dir(app_data_dir).join(&existing.sha256);
        let _ = std::fs::remove_file(blob_path);
    }
    sync_note_attachment_fts(conn, &existing.note_id)?;
    Ok(())
}

/// Re-indexes an unlocked note's FTS entry including any attachment OCR and transcript text.
pub fn sync_note_attachment_fts(conn: &Connection, note_id: &str) -> AppResult<()> {
    let row: Option<(String, String, i64, Option<String>)> = conn
        .query_row(
            "SELECT title, plain_text, is_locked, deleted_at FROM notes WHERE id = ?1",
            params![note_id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
        )
        .optional()?;
    let Some((title, plain_text, is_locked, deleted_at)) = row else {
        return Ok(());
    };
    if is_locked != 0 || deleted_at.is_some() {
        conn.execute("DELETE FROM notes_fts WHERE note_id = ?1", params![note_id])?;
        return Ok(());
    }
    let mut stmt = conn.prepare(
        "SELECT ocr_text, transcript_json FROM attachments WHERE note_id = ?1",
    )?;
    let mut extra = String::new();
    let rows = stmt.query_map(params![note_id], |r| {
        Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))
    })?;
    for r in rows {
        let (ocr, tr) = r?;
        if !ocr.is_empty() {
            extra.push('\n');
            extra.push_str(&ocr);
        }
        if !tr.is_empty() {
            extra.push('\n');
            extra.push_str(&tr);
        }
    }
    let mut tag_stmt = conn.prepare(
        "SELECT t.name FROM tags t JOIN note_tags nt ON nt.tag_id = t.id WHERE nt.note_id = ?1",
    )?;
    let tags: Vec<String> = tag_stmt
        .query_map(params![note_id], |r| r.get(0))?
        .collect::<Result<_, _>>()?;
    let combined = format!("{plain_text}{extra}");
    conn.execute("DELETE FROM notes_fts WHERE note_id = ?1", params![note_id])?;
    conn.execute(
        "INSERT INTO notes_fts (note_id, title, plain_text, tags) VALUES (?1, ?2, ?3, ?4)",
        params![note_id, title, combined, tags.join(" ")],
    )?;
    Ok(())
}

fn map_attachment(r: &rusqlite::Row<'_>) -> rusqlite::Result<AttachmentRecord> {
    Ok(AttachmentRecord {
        id: r.get(0)?,
        note_id: r.get(1)?,
        note_title: r.get(2)?,
        sha256: r.get(3)?,
        mime_type: r.get(4)?,
        filename: r.get(5)?,
        byte_size: r.get(6)?,
        kind: r.get(7)?,
        display_mode: r.get(8)?,
        ocr_text: r.get(9)?,
        transcript_json: r.get(10)?,
        annotations_json: r.get(11)?,
        is_encrypted: r.get::<_, i64>(12)? != 0,
        created_at: r.get(13)?,
    })
}
