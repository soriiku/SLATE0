use crate::crypto::{self, VaultKey, VaultStatus};
use crate::db::repo::{
    self, BacklinksResult, Folder, GraphData, NoteDetail, NoteSnapshot, NoteSummary,
    SearchFilter, SmartFolder, TagCount, TemplateItem, UpdateNoteInput, WorkspaceCounts,
};
use crate::error::{AppError, AppResult};
use crate::portability::{self, ImportReport};
use crate::storage::{self, AttachmentRecord, SaveAttachmentInput, UpdateAttachmentMetaInput};
use crate::sync::{self, folder_sync::{self, SyncRunReport}, gdrive, SyncStatus};
use base64::{engine::general_purpose::STANDARD as B64, Engine as _};
use rusqlite::Connection;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Mutex;
use tauri::State;

pub struct AppState {
    pub db: Mutex<Connection>,
    pub vault_key: Mutex<Option<VaultKey>>,
    pub app_data_dir: PathBuf,
}

fn lock_db<'a>(state: &'a State<'_, AppState>) -> AppResult<std::sync::MutexGuard<'a, Connection>> {
    state.db.lock().map_err(|_| AppError::LockPoisoned)
}

fn lock_key<'a>(
    state: &'a State<'_, AppState>,
) -> AppResult<std::sync::MutexGuard<'a, Option<VaultKey>>> {
    state.vault_key.lock().map_err(|_| AppError::LockPoisoned)
}

// ============================================================================
// Folders
// ============================================================================
#[tauri::command]
pub fn list_folders(state: State<'_, AppState>) -> AppResult<Vec<Folder>> {
    let conn = lock_db(&state)?;
    repo::list_folders(&conn)
}

#[tauri::command]
pub fn create_folder(
    state: State<'_, AppState>,
    name: String,
    parent_id: Option<String>,
    icon: Option<String>,
) -> AppResult<Folder> {
    let conn = lock_db(&state)?;
    repo::create_folder(&conn, &name, parent_id.as_deref(), icon.as_deref())
}

#[tauri::command]
pub fn rename_folder(state: State<'_, AppState>, id: String, name: String) -> AppResult<Folder> {
    let conn = lock_db(&state)?;
    repo::rename_folder(&conn, &id, &name)
}

#[tauri::command]
pub fn move_folder(
    state: State<'_, AppState>,
    id: String,
    new_parent_id: Option<String>,
) -> AppResult<()> {
    let conn = lock_db(&state)?;
    repo::move_folder(&conn, &id, new_parent_id.as_deref())
}

#[tauri::command]
pub fn delete_folder(state: State<'_, AppState>, id: String) -> AppResult<()> {
    let conn = lock_db(&state)?;
    repo::delete_folder(&conn, &id)
}

// ============================================================================
// Notes & Search
// ============================================================================
#[tauri::command]
pub fn search_notes(state: State<'_, AppState>, filter: SearchFilter) -> AppResult<Vec<NoteSummary>> {
    let conn = lock_db(&state)?;
    repo::search_notes(&conn, &filter)
}

#[tauri::command]
pub fn get_note(state: State<'_, AppState>, id: String) -> AppResult<NoteDetail> {
    let conn = lock_db(&state)?;
    let key_guard = lock_key(&state)?;
    repo::get_note_with_key(&conn, &id, key_guard.as_ref())
}

#[tauri::command]
pub fn create_note(
    state: State<'_, AppState>,
    folder_id: Option<String>,
    title: Option<String>,
    doc_type: Option<String>,
    content: Option<String>,
    paper_style: Option<String>,
) -> AppResult<NoteDetail> {
    let conn = lock_db(&state)?;
    repo::create_note(
        &conn,
        folder_id.as_deref(),
        title.as_deref(),
        doc_type.as_deref(),
        content.as_deref(),
        paper_style.as_deref(),
    )
}

#[tauri::command]
pub fn update_note(state: State<'_, AppState>, input: UpdateNoteInput) -> AppResult<NoteDetail> {
    let conn = lock_db(&state)?;
    let key_guard = lock_key(&state)?;
    repo::update_note_with_key(&conn, input, key_guard.as_ref())
}

#[tauri::command]
pub fn soft_delete_note(state: State<'_, AppState>, id: String) -> AppResult<()> {
    let conn = lock_db(&state)?;
    repo::soft_delete_note(&conn, &id)
}

#[tauri::command]
pub fn restore_note(state: State<'_, AppState>, id: String) -> AppResult<NoteDetail> {
    let conn = lock_db(&state)?;
    repo::restore_note(&conn, &id)
}

#[tauri::command]
pub fn delete_note_permanently(state: State<'_, AppState>, id: String) -> AppResult<()> {
    let conn = lock_db(&state)?;
    repo::delete_note_permanently(&conn, &id)
}

#[tauri::command]
pub fn empty_trash(state: State<'_, AppState>) -> AppResult<i64> {
    let conn = lock_db(&state)?;
    repo::empty_trash(&conn)
}

#[tauri::command]
pub fn get_or_create_daily_note(state: State<'_, AppState>, date_iso: String) -> AppResult<NoteDetail> {
    let conn = lock_db(&state)?;
    repo::get_or_create_daily_note(&conn, &date_iso)
}

// ============================================================================
// Tags, Smart Folders, Templates, Links, Graph, Snapshots
// ============================================================================
#[tauri::command]
pub fn list_tags(state: State<'_, AppState>) -> AppResult<Vec<TagCount>> {
    let conn = lock_db(&state)?;
    repo::list_tags(&conn)
}

#[tauri::command]
pub fn list_smart_folders(state: State<'_, AppState>) -> AppResult<Vec<SmartFolder>> {
    let conn = lock_db(&state)?;
    repo::list_smart_folders(&conn)
}

#[tauri::command]
pub fn create_smart_folder(
    state: State<'_, AppState>,
    name: String,
    icon: Option<String>,
    rules_json: String,
) -> AppResult<SmartFolder> {
    let conn = lock_db(&state)?;
    repo::create_smart_folder(&conn, &name, icon.as_deref(), &rules_json)
}

#[tauri::command]
pub fn delete_smart_folder(state: State<'_, AppState>, id: String) -> AppResult<()> {
    let conn = lock_db(&state)?;
    repo::delete_smart_folder(&conn, &id)
}

#[tauri::command]
pub fn list_templates(state: State<'_, AppState>) -> AppResult<Vec<TemplateItem>> {
    let conn = lock_db(&state)?;
    repo::list_templates(&conn)
}

#[tauri::command]
pub fn create_template(
    state: State<'_, AppState>,
    name: String,
    doc_type: String,
    paper_style: String,
    content: String,
) -> AppResult<TemplateItem> {
    let conn = lock_db(&state)?;
    repo::create_template(&conn, &name, &doc_type, &paper_style, &content)
}

#[tauri::command]
pub fn delete_template(state: State<'_, AppState>, id: String) -> AppResult<()> {
    let conn = lock_db(&state)?;
    repo::delete_template(&conn, &id)
}

#[tauri::command]
pub fn get_backlinks(state: State<'_, AppState>, note_id: String) -> AppResult<BacklinksResult> {
    let conn = lock_db(&state)?;
    repo::get_backlinks(&conn, &note_id)
}

#[tauri::command]
pub fn get_graph_data(state: State<'_, AppState>) -> AppResult<GraphData> {
    let conn = lock_db(&state)?;
    repo::get_graph_data(&conn)
}

#[tauri::command]
pub fn get_workspace_counts(state: State<'_, AppState>) -> AppResult<WorkspaceCounts> {
    let conn = lock_db(&state)?;
    repo::get_workspace_counts(&conn)
}

#[tauri::command]
pub fn create_snapshot(
    state: State<'_, AppState>,
    note_id: String,
    reason: Option<String>,
) -> AppResult<NoteSnapshot> {
    let conn = lock_db(&state)?;
    repo::create_snapshot(&conn, &note_id, reason.as_deref())
}

#[tauri::command]
pub fn list_snapshots(state: State<'_, AppState>, note_id: String) -> AppResult<Vec<NoteSnapshot>> {
    let conn = lock_db(&state)?;
    repo::list_snapshots(&conn, &note_id)
}

#[tauri::command]
pub fn restore_snapshot(state: State<'_, AppState>, snapshot_id: String) -> AppResult<NoteDetail> {
    let conn = lock_db(&state)?;
    repo::restore_snapshot(&conn, &snapshot_id)
}

// ============================================================================
// Settings
// ============================================================================
#[tauri::command]
pub fn get_settings(state: State<'_, AppState>) -> AppResult<HashMap<String, String>> {
    let conn = lock_db(&state)?;
    repo::get_settings(&conn)
}

#[tauri::command]
pub fn update_setting(
    state: State<'_, AppState>,
    key: String,
    value: String,
) -> AppResult<HashMap<String, String>> {
    let conn = lock_db(&state)?;
    repo::update_setting(&conn, &key, &value)
}

// ============================================================================
// Encrypted Vault (Argon2id + XChaCha20-Poly1305 + Rate Limiting)
// ============================================================================
#[tauri::command]
pub fn get_vault_status(state: State<'_, AppState>) -> AppResult<VaultStatus> {
    let conn = lock_db(&state)?;
    let key_guard = lock_key(&state)?;
    crypto::get_vault_status(&conn, key_guard.is_some())
}

#[tauri::command]
pub fn setup_vault(state: State<'_, AppState>, passphrase: String) -> AppResult<VaultStatus> {
    let conn = lock_db(&state)?;
    let key = crypto::setup_vault(&conn, &passphrase)?;
    let mut key_guard = lock_key(&state)?;
    *key_guard = Some(key);
    crypto::get_vault_status(&conn, true)
}

#[tauri::command]
pub fn unlock_vault(state: State<'_, AppState>, passphrase: String) -> AppResult<VaultStatus> {
    let conn = lock_db(&state)?;
    let key = crypto::unlock_vault(&conn, &passphrase)?;
    let mut key_guard = lock_key(&state)?;
    *key_guard = Some(key);
    crypto::get_vault_status(&conn, true)
}

#[tauri::command]
pub fn lock_vault(state: State<'_, AppState>) -> AppResult<VaultStatus> {
    let conn = lock_db(&state)?;
    let mut key_guard = lock_key(&state)?;
    *key_guard = None; // Zeroizes key in memory via ZeroizeOnDrop
    crypto::get_vault_status(&conn, false)
}

#[tauri::command]
pub fn lock_note(state: State<'_, AppState>, id: String) -> AppResult<NoteDetail> {
    let conn = lock_db(&state)?;
    let key_guard = lock_key(&state)?;
    let key = key_guard.as_ref().ok_or(AppError::VaultLocked)?;
    repo::lock_note(&conn, &id, key)
}

#[tauri::command]
pub fn unlock_note_permanently(state: State<'_, AppState>, id: String) -> AppResult<NoteDetail> {
    let conn = lock_db(&state)?;
    let key_guard = lock_key(&state)?;
    let key = key_guard.as_ref().ok_or(AppError::VaultLocked)?;
    repo::unlock_note_permanently(&conn, &id, key)
}

// ============================================================================
// Content-Addressed Attachments (Magic-Byte Validated)
// ============================================================================
#[tauri::command]
pub fn save_attachment(
    state: State<'_, AppState>,
    input: SaveAttachmentInput,
) -> AppResult<AttachmentRecord> {
    let conn = lock_db(&state)?;
    storage::save_attachment(&conn, &state.app_data_dir, input)
}

#[tauri::command]
pub fn list_note_attachments(
    state: State<'_, AppState>,
    note_id: String,
) -> AppResult<Vec<AttachmentRecord>> {
    let conn = lock_db(&state)?;
    storage::list_note_attachments(&conn, &note_id)
}

#[tauri::command]
pub fn list_all_attachments(
    state: State<'_, AppState>,
    kind: Option<String>,
) -> AppResult<Vec<AttachmentRecord>> {
    let conn = lock_db(&state)?;
    storage::list_all_attachments(&conn, kind.as_deref())
}

#[tauri::command]
pub fn read_attachment_base64(state: State<'_, AppState>, id: String) -> AppResult<String> {
    let conn = lock_db(&state)?;
    let rec = storage::get_attachment(&conn, &id)?;
    let bytes = storage::read_blob(&state.app_data_dir, &rec.sha256)?;
    Ok(B64.encode(bytes))
}

#[tauri::command]
pub fn update_attachment_meta(
    state: State<'_, AppState>,
    input: UpdateAttachmentMetaInput,
) -> AppResult<AttachmentRecord> {
    let conn = lock_db(&state)?;
    storage::update_attachment_meta(&conn, input)
}

#[tauri::command]
pub fn delete_attachment(state: State<'_, AppState>, id: String) -> AppResult<()> {
    let conn = lock_db(&state)?;
    storage::delete_attachment(&conn, &state.app_data_dir, &id)
}

// ============================================================================
// Sync (CRDT Folder Sync + Google Drive appDataFolder OAuth PKCE)
// ============================================================================
#[tauri::command]
pub fn get_sync_status(state: State<'_, AppState>) -> AppResult<SyncStatus> {
    let conn = lock_db(&state)?;
    let settings = repo::get_settings(&conn)?;
    let device_id = sync::get_or_create_device_id(&conn)?;
    Ok(SyncStatus {
        gdrive_connected: gdrive::is_gdrive_connected(&state.app_data_dir),
        gdrive_client_id: settings.get("gdrive_client_id").cloned().unwrap_or_default(),
        sync_folder_path: settings.get("sync_folder_path").cloned().unwrap_or_default(),
        last_sync_at: sync::get_sync_state(&conn, "last_sync_at")?,
        device_id,
        last_result: sync::get_sync_state(&conn, "last_result")?.unwrap_or_else(|| "LOCAL ONLY".into()),
    })
}

#[tauri::command]
pub fn sync_folder_now(
    state: State<'_, AppState>,
    sync_passphrase: Option<String>,
) -> AppResult<SyncRunReport> {
    let conn = lock_db(&state)?;
    let settings = repo::get_settings(&conn)?;
    let path = settings.get("sync_folder_path").cloned().unwrap_or_default();
    folder_sync::run_folder_sync(&conn, &state.app_data_dir, &path, sync_passphrase.as_deref())
}

#[tauri::command]
pub async fn start_gdrive_oauth(state: State<'_, AppState>, client_id: String) -> AppResult<String> {
    let app_dir = state.app_data_dir.clone();
    {
        let conn = lock_db(&state)?;
        let _ = repo::update_setting(&conn, "gdrive_client_id", &client_id)?;
    }
    gdrive::start_gdrive_oauth(app_dir, client_id).await
}

#[tauri::command]
pub async fn sync_gdrive_now(
    state: State<'_, AppState>,
    sync_passphrase: Option<String>,
) -> AppResult<SyncRunReport> {
    let (notes, crdts, device_id, page_token) = {
        let conn = lock_db(&state)?;
        gdrive::prepare_gdrive_snapshot(&conn)?
    };
    let (report, pulled, updated_crdts, new_token) = gdrive::run_gdrive_sync(
        notes,
        crdts,
        device_id,
        page_token,
        &state.app_data_dir,
        sync_passphrase,
    )
    .await?;
    {
        let conn = lock_db(&state)?;
        gdrive::finalize_gdrive_sync(&conn, &pulled, &updated_crdts, &new_token, &report)?;
    }
    Ok(report)
}

#[tauri::command]
pub fn disconnect_gdrive(state: State<'_, AppState>) -> AppResult<()> {
    let conn = lock_db(&state)?;
    gdrive::disconnect_gdrive(&conn, &state.app_data_dir)
}

// ============================================================================
// Backup / Portability
// ============================================================================
#[tauri::command]
pub fn export_backup(state: State<'_, AppState>, passphrase: Option<String>) -> AppResult<String> {
    let conn = lock_db(&state)?;
    portability::export_backup(&conn, passphrase.as_deref())
}

#[tauri::command]
pub fn import_backup(
    state: State<'_, AppState>,
    raw_json: String,
    passphrase: Option<String>,
) -> AppResult<ImportReport> {
    let conn = lock_db(&state)?;
    portability::import_backup(&conn, &raw_json, passphrase.as_deref())
}
