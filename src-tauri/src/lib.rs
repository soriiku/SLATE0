pub mod commands;
pub mod crypto;
pub mod db;
pub mod error;
pub mod portability;
pub mod security;
pub mod storage;
pub mod sync;

use commands::AppState;
use std::sync::Mutex;
use tauri::Manager;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .setup(|app| {
            let app_dir = app.path().app_data_dir()?;
            let db_path = app_dir.join("slate0.db");
            let conn = db::open_database(&db_path)?;
            let _ = db::repo::purge_expired_trash(&conn);
            db::repo::seed_if_empty(&conn)?;
            app.manage(AppState {
                db: Mutex::new(conn),
                vault_key: Mutex::new(None),
                app_data_dir: app_dir,
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::list_folders,
            commands::create_folder,
            commands::rename_folder,
            commands::move_folder,
            commands::delete_folder,
            commands::search_notes,
            commands::get_note,
            commands::create_note,
            commands::update_note,
            commands::soft_delete_note,
            commands::restore_note,
            commands::delete_note_permanently,
            commands::empty_trash,
            commands::get_or_create_daily_note,
            commands::list_tags,
            commands::list_smart_folders,
            commands::create_smart_folder,
            commands::delete_smart_folder,
            commands::list_templates,
            commands::create_template,
            commands::delete_template,
            commands::get_backlinks,
            commands::get_graph_data,
            commands::get_workspace_counts,
            commands::create_snapshot,
            commands::list_snapshots,
            commands::restore_snapshot,
            commands::get_settings,
            commands::update_setting,
            commands::get_vault_status,
            commands::setup_vault,
            commands::unlock_vault,
            commands::lock_vault,
            commands::lock_note,
            commands::unlock_note_permanently,
            commands::save_attachment,
            commands::list_note_attachments,
            commands::list_all_attachments,
            commands::read_attachment_base64,
            commands::update_attachment_meta,
            commands::delete_attachment,
            commands::get_sync_status,
            commands::sync_folder_now,
            commands::start_gdrive_oauth,
            commands::sync_gdrive_now,
            commands::disconnect_gdrive,
            commands::export_backup,
            commands::import_backup,
        ])
        .run(tauri::generate_context!())
        .expect("error while running SLATE(0)");
}
