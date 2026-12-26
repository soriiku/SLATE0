use crate::error::{AppError, AppResult};
use crate::security::url_guard::validate_google_api_url;
use crate::sync::crdt::{apply_local_note_update, MergedNoteFields};
use crate::sync::envelope::{pack_envelope, unpack_envelope};
use crate::sync::folder_sync::{apply_merged_note, SyncRunReport};
use crate::sync::{get_or_create_device_id, get_sync_state, set_sync_state};
use argon2::password_hash::rand_core::{OsRng, RngCore};
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine as _};
use reqwest::Client;
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use ulid::Ulid;

const GOOGLE_AUTH_URL: &str = "https://accounts.google.com/o/oauth2/v2/auth";
const GOOGLE_TOKEN_URL: &str = "https://oauth2.googleapis.com/token";
const GOOGLE_DRIVE_API: &str = "https://www.googleapis.com/drive/v3";
const GOOGLE_DRIVE_UPLOAD: &str = "https://www.googleapis.com/upload/drive/v3/files";
const DRIVE_SCOPE: &str = "https://www.googleapis.com/auth/drive.appdata";

#[derive(Debug, Clone, Serialize, Deserialize)]
struct StoredToken {
    client_id: String,
    refresh_token: String,
    access_token: String,
    expires_at_epoch: i64,
}

#[derive(Debug, Serialize)]
pub struct PkceChallenge {
    pub verifier: String,
    pub challenge: String,
    pub state: String,
}

#[derive(Debug, Deserialize)]
struct TokenResponse {
    access_token: String,
    refresh_token: Option<String>,
    expires_in: i64,
}

#[derive(Debug, Deserialize)]
struct DriveChangeList {
    #[serde(rename = "nextPageToken")]
    next_page_token: Option<String>,
    #[serde(rename = "newStartPageToken")]
    new_start_page_token: Option<String>,
    #[serde(default)]
    changes: Vec<DriveChange>,
}

#[derive(Debug, Deserialize)]
struct DriveChange {
    #[serde(default)]
    removed: bool,
    file: Option<DriveFileMeta>,
}

#[derive(Debug, Deserialize)]
struct DriveFileMeta {
    id: String,
    name: String,
}

#[derive(Debug, Deserialize)]
struct StartPageTokenResp {
    #[serde(rename = "startPageToken")]
    start_page_token: String,
}

fn token_path(app_data_dir: &Path) -> PathBuf {
    app_data_dir.join("gdrive_token.json")
}

pub fn is_gdrive_connected(app_data_dir: &Path) -> bool {
    token_path(app_data_dir).exists()
}

pub fn disconnect_gdrive(conn: &Connection, app_data_dir: &Path) -> AppResult<()> {
    let p = token_path(app_data_dir);
    if p.exists() {
        let _ = std::fs::remove_file(p);
    }
    let _ = set_sync_state(conn, "gdrive_page_token", "");
    let _ = set_sync_state(conn, "last_result", "G-DRIVE DISCONNECTED");
    Ok(())
}

/// Generates an RFC 7636 PKCE S256 verifier, challenge, and CSRF state using OS CSPRNG.
pub fn generate_pkce_challenge() -> PkceChallenge {
    let mut verifier_bytes = [0u8; 32];
    let mut state_bytes = [0u8; 16];
    OsRng.fill_bytes(&mut verifier_bytes);
    OsRng.fill_bytes(&mut state_bytes);
    let verifier = URL_SAFE_NO_PAD.encode(verifier_bytes);
    let digest = Sha256::digest(verifier.as_bytes());
    let challenge = URL_SAFE_NO_PAD.encode(digest);
    let state = URL_SAFE_NO_PAD.encode(state_bytes);
    PkceChallenge {
        verifier,
        challenge,
        state,
    }
}

pub fn build_auth_url(client_id: &str, redirect_uri: &str, pkce: &PkceChallenge) -> AppResult<String> {
    let trimmed = client_id.trim();
    if trimmed.is_empty() || !trimmed.ends_with(".apps.googleusercontent.com") {
        return Err(AppError::Validation(
            "Enter a valid Google OAuth Desktop Client ID (*.apps.googleusercontent.com).".into(),
        ));
    }
    validate_google_api_url(GOOGLE_AUTH_URL)?;
    let mut url = reqwest::Url::parse(GOOGLE_AUTH_URL).map_err(|_| AppError::Internal)?;
    url.query_pairs_mut()
        .append_pair("client_id", trimmed)
        .append_pair("redirect_uri", redirect_uri)
        .append_pair("response_type", "code")
        .append_pair("scope", DRIVE_SCOPE)
        .append_pair("access_type", "offline")
        .append_pair("prompt", "consent")
        .append_pair("code_challenge", &pkce.challenge)
        .append_pair("code_challenge_method", "S256")
        .append_pair("state", &pkce.state);
    Ok(url.to_string())
}

fn save_token(app_data_dir: &Path, tok: &StoredToken) -> AppResult<()> {
    std::fs::create_dir_all(app_data_dir)?;
    let p = token_path(app_data_dir);
    let json = serde_json::to_vec(tok).map_err(|_| AppError::Internal)?;
    std::fs::write(&p, json)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o600));
    }
    Ok(())
}

fn load_token(app_data_dir: &Path) -> AppResult<StoredToken> {
    let p = token_path(app_data_dir);
    if !p.exists() {
        return Err(AppError::Sync("Google Drive is not connected.".into()));
    }
    let bytes = std::fs::read(p)?;
    serde_json::from_slice(&bytes).map_err(|_| AppError::Sync("Invalid stored Google token.".into()))
}

/// Starts a loopback OAuth 2.0 + PKCE authorization flow targeting `drive.appdata`.
/// Returns the Google consent URL after binding `127.0.0.1:0` and spawns a listener
/// that exchanges the authorization code and writes the refresh token with `0o600` permissions.
pub async fn start_gdrive_oauth(app_data_dir: PathBuf, client_id: String) -> AppResult<String> {
    let pkce = generate_pkce_challenge();
    let listener = TcpListener::bind("127.0.0.1:0")
        .await
        .map_err(|_| AppError::Sync("Could not bind loopback OAuth listener.".into()))?;
    let port = listener
        .local_addr()
        .map_err(|_| AppError::Internal)?
        .port();
    let redirect_uri = format!("http://127.0.0.1:{port}/callback");
    let auth_url = build_auth_url(&client_id, &redirect_uri, &pkce)?;
    let clean_client = client_id.trim().to_string();

    tokio::spawn(async move {
        let accept = tokio::time::timeout(std::time::Duration::from_secs(180), listener.accept()).await;
        let Ok(Ok((mut socket, _))) = accept else {
            return;
        };
        let mut buf = vec![0u8; 4096];
        let Ok(n) = socket.read(&mut buf).await else {
            return;
        };
        let req_line = String::from_utf8_lossy(&buf[..n]);
        let first_line = req_line.lines().next().unwrap_or("");
        let path_part = first_line.split_whitespace().nth(1).unwrap_or("");
        let fake_url = format!("http://127.0.0.1:{port}{path_part}");
        let Ok(parsed) = reqwest::Url::parse(&fake_url) else {
            return;
        };
        let mut code: Option<String> = None;
        let mut got_state: Option<String> = None;
        for (k, v) in parsed.query_pairs() {
            if k == "code" {
                code = Some(v.into_owned());
            } else if k == "state" {
                got_state = Some(v.into_owned());
            }
        }
        let ok = if got_state.as_deref() == Some(&pkce.state) {
            if let Some(auth_code) = code {
                exchange_auth_code(&app_data_dir, &clean_client, &auth_code, &redirect_uri, &pkce.verifier)
                    .await
                    .is_ok()
            } else {
                false
            }
        } else {
            false
        };
        let body = if ok {
            "<html><body style='background:#000;color:#fff;font-family:monospace;padding:48px'>SLATE(0) // GOOGLE DRIVE CONNECTED. You may close this tab.</body></html>"
        } else {
            "<html><body style='background:#000;color:#d71921;font-family:monospace;padding:48px'>SLATE(0) // OAUTH FAILED OR STATE MISMATCH.</body></html>"
        };
        let resp = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
            body.len(),
            body
        );
        let _ = socket.write_all(resp.as_bytes()).await;
    });

    Ok(auth_url)
}

async fn exchange_auth_code(
    app_data_dir: &Path,
    client_id: &str,
    code: &str,
    redirect_uri: &str,
    verifier: &str,
) -> AppResult<()> {
    validate_google_api_url(GOOGLE_TOKEN_URL)?;
    let client = Client::new();
    let resp = client
        .post(GOOGLE_TOKEN_URL)
        .form(&[
            ("client_id", client_id),
            ("code", code),
            ("code_verifier", verifier),
            ("redirect_uri", redirect_uri),
            ("grant_type", "authorization_code"),
        ])
        .send()
        .await
        .map_err(|_| AppError::Sync("Token exchange network error.".into()))?;
    if !resp.status().is_success() {
        return Err(AppError::Sync("Google rejected authorization code.".into()));
    }
    let tr: TokenResponse = resp.json().await.map_err(|_| AppError::Sync("Invalid token response.".into()))?;
    let refresh = tr
        .refresh_token
        .ok_or_else(|| AppError::Sync("Google did not return a refresh token.".into()))?;
    let now = chrono::Utc::now().timestamp();
    save_token(
        app_data_dir,
        &StoredToken {
            client_id: client_id.to_string(),
            refresh_token: refresh,
            access_token: tr.access_token,
            expires_at_epoch: now + tr.expires_in.saturating_sub(60),
        },
    )
}

async fn get_valid_access_token(app_data_dir: &Path) -> AppResult<String> {
    let mut tok = load_token(app_data_dir)?;
    let now = chrono::Utc::now().timestamp();
    if now < tok.expires_at_epoch {
        return Ok(tok.access_token);
    }
    validate_google_api_url(GOOGLE_TOKEN_URL)?;
    let client = Client::new();
    let resp = client
        .post(GOOGLE_TOKEN_URL)
        .form(&[
            ("client_id", tok.client_id.as_str()),
            ("refresh_token", tok.refresh_token.as_str()),
            ("grant_type", "refresh_token"),
        ])
        .send()
        .await
        .map_err(|_| AppError::Sync("Token refresh failed.".into()))?;
    if !resp.status().is_success() {
        return Err(AppError::Sync("Google Drive authorization expired; reconnect.".into()));
    }
    let tr: TokenResponse = resp.json().await.map_err(|_| AppError::Sync("Invalid refresh response.".into()))?;
    tok.access_token = tr.access_token.clone();
    tok.expires_at_epoch = now + tr.expires_in.saturating_sub(60);
    if let Some(rf) = tr.refresh_token {
        tok.refresh_token = rf;
    }
    save_token(app_data_dir, &tok)?;
    Ok(tr.access_token)
}

/// Executes an incremental Google Drive `appDataFolder` CRDT sync using `changes.list` + `pageToken`.
pub async fn run_gdrive_sync(
    conn_bytes_notes: Vec<MergedNoteFields>,
    existing_crdts: std::collections::HashMap<String, Vec<u8>>,
    device_id: String,
    start_page_token: Option<String>,
    app_data_dir: &Path,
    sync_passphrase: Option<String>,
) -> AppResult<(SyncRunReport, Vec<(String, Vec<u8>)>, Vec<(String, Vec<u8>, Vec<u8>)>, String)> {
    let access_token = get_valid_access_token(app_data_dir).await?;
    let client = Client::new();

    let mut page_token = match start_page_token {
        Some(t) if !t.is_empty() => t,
        _ => {
            let url = format!("{GOOGLE_DRIVE_API}/changes/startPageToken?spaces=appDataFolder");
            validate_google_api_url(&url)?;
            let resp = client
                .get(&url)
                .bearer_auth(&access_token)
                .send()
                .await
                .map_err(|_| AppError::Sync("Drive startPageToken request failed.".into()))?;
            if !resp.status().is_success() {
                return Err(AppError::Sync("Unable to initialize Drive sync cursor.".into()));
            }
            resp.json::<StartPageTokenResp>()
                .await
                .map_err(|_| AppError::Sync("Invalid Drive cursor response.".into()))?
                .start_page_token
        }
    };

    let mut pulled_entries: Vec<(String, Vec<u8>)> = Vec::new();
    let mut new_start = page_token.clone();
    loop {
        let url = format!(
            "{GOOGLE_DRIVE_API}/changes?spaces=appDataFolder&pageToken={}&fields=nextPageToken,newStartPageToken,changes(removed,file(id,name))",
            urlencoding(&page_token)
        );
        validate_google_api_url(&url)?;
        let resp = client
            .get(&url)
            .bearer_auth(&access_token)
            .send()
            .await
            .map_err(|_| AppError::Sync("Drive changes request failed.".into()))?;
        if !resp.status().is_success() {
            return Err(AppError::Sync("Drive changes query failed.".into()));
        }
        let list: DriveChangeList = resp.json().await.map_err(|_| AppError::Sync("Invalid Drive change payload.".into()))?;
        for ch in list.changes {
            if ch.removed {
                continue;
            }
            if let Some(file) = ch.file {
                if file.name.ends_with(".s0d") && !file.name.starts_with(&format!("{device_id}_")) {
                    let dl_url = format!("{GOOGLE_DRIVE_API}/files/{}?alt=media", urlencoding(&file.id));
                    validate_google_api_url(&dl_url)?;
                    let bytes = client
                        .get(&dl_url)
                        .bearer_auth(&access_token)
                        .send()
                        .await
                        .map_err(|_| AppError::Sync("Drive delta download failed.".into()))?
                        .bytes()
                        .await
                        .map_err(|_| AppError::Sync("Failed reading Drive delta.".into()))?;
                    let (env, delta) = unpack_envelope(&bytes, sync_passphrase.as_deref())?;
                    pulled_entries.push((env.note_id, delta));
                }
            }
        }
        if let Some(next) = list.next_page_token {
            page_token = next;
        } else {
            if let Some(s) = list.new_start_page_token {
                new_start = s;
            }
            break;
        }
    }

    // Push local deltas
    let mut pushed_deltas = 0i64;
    let mut updated_crdts: Vec<(String, Vec<u8>, Vec<u8>)> = Vec::new();
    for note in conn_bytes_notes {
        let prev = existing_crdts.get(&note.note_id).map(|v| v.as_slice());
        let res = apply_local_note_update(prev, &note)?;
        if res.delta_update.len() > 2 {
            let env_bytes = pack_envelope(&device_id, &note.note_id, &res.delta_update, sync_passphrase.as_deref())?;
            let fname = format!("{device_id}_{}.s0d", Ulid::new());
            upload_appdata_file(&client, &access_token, &fname, &env_bytes).await?;
            pushed_deltas += 1;
        }
        updated_crdts.push((note.note_id, res.full_state, res.state_vector));
    }

    let report = SyncRunReport {
        pushed_deltas,
        pulled_deltas: pulled_entries.len() as i64,
        pushed_blobs: 0,
        pulled_blobs: 0,
        synced_at: chrono::Utc::now().to_rfc3339(),
    };
    Ok((report, pulled_entries, updated_crdts, new_start))
}

async fn upload_appdata_file(
    client: &Client,
    access_token: &str,
    filename: &str,
    content: &[u8],
) -> AppResult<()> {
    let url = format!("{GOOGLE_DRIVE_UPLOAD}?uploadType=multipart");
    validate_google_api_url(&url)?;
    let boundary = format!("slate0_{}", Ulid::new());
    let meta = serde_json::json!({
        "name": filename,
        "parents": ["appDataFolder"]
    });
    let mut body = Vec::new();
    body.extend_from_slice(
        format!(
            "--{boundary}\r\nContent-Type: application/json; charset=UTF-8\r\n\r\n{}\r\n--{boundary}\r\nContent-Type: application/octet-stream\r\n\r\n",
            meta
        )
        .as_bytes(),
    );
    body.extend_from_slice(content);
    body.extend_from_slice(format!("\r\n--{boundary}--\r\n").as_bytes());

    let resp = client
        .post(&url)
        .bearer_auth(access_token)
        .header(
            "Content-Type",
            format!("multipart/related; boundary={boundary}"),
        )
        .body(body)
        .send()
        .await
        .map_err(|_| AppError::Sync("Drive upload failed.".into()))?;
    if !resp.status().is_success() {
        return Err(AppError::Sync("Google Drive rejected uploaded delta.".into()));
    }
    Ok(())
}

fn urlencoding(s: &str) -> String {
    reqwest::Url::parse("https://www.googleapis.com")
        .ok()
        .map(|mut u| {
            u.query_pairs_mut().append_pair("q", s);
            u.query().unwrap_or("").strip_prefix("q=").unwrap_or("").to_string()
        })
        .unwrap_or_default()
}

pub fn prepare_gdrive_snapshot(
    conn: &Connection,
) -> AppResult<(Vec<MergedNoteFields>, std::collections::HashMap<String, Vec<u8>>, String, Option<String>)> {
    let device_id = get_or_create_device_id(conn)?;
    let page_token = get_sync_state(conn, "gdrive_page_token")?;
    let mut stmt = conn.prepare(
        "SELECT id, title, doc_type, content, paper_style, is_pinned, updated_at, deleted_at
         FROM notes WHERE is_locked = 0",
    )?;
    let notes = stmt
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
    let mut crdts = std::collections::HashMap::new();
    let mut c_stmt = conn.prepare("SELECT note_id, state_blob FROM note_crdt")?;
    for row in c_stmt.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, Vec<u8>>(1)?)))? {
        let (nid, blob) = row?;
        crdts.insert(nid, blob);
    }
    Ok((notes, crdts, device_id, page_token))
}

pub fn finalize_gdrive_sync(
    conn: &Connection,
    pulled: &[(String, Vec<u8>)],
    updated_crdts: &[(String, Vec<u8>, Vec<u8>)],
    new_page_token: &str,
    report: &SyncRunReport,
) -> AppResult<()> {
    for (nid, delta) in pulled {
        apply_merged_note(conn, nid, delta)?;
    }
    let now = chrono::Utc::now().to_rfc3339();
    for (nid, full_state, sv) in updated_crdts {
        conn.execute(
            "INSERT INTO note_crdt (note_id, state_blob, state_vector, updated_at)
             VALUES (?1, ?2, ?3, ?4)
             ON CONFLICT(note_id) DO UPDATE SET state_blob = excluded.state_blob,
                state_vector = excluded.state_vector, updated_at = excluded.updated_at",
            params![nid, full_state, sv, now],
        )?;
    }
    set_sync_state(conn, "gdrive_page_token", new_page_token)?;
    set_sync_state(conn, "last_sync_at", &report.synced_at)?;
    set_sync_state(
        conn,
        "last_result",
        &format!("G-DRIVE SYNCED (+{}/-{})", report.pushed_deltas, report.pulled_deltas),
    )?;
    // Touch optional query to avoid unused import warning
    let _ = conn.query_row("SELECT 1", [], |r| r.get::<_, i64>(0)).optional()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generates_valid_s256_pkce_and_auth_url() {
        let pkce = generate_pkce_challenge();
        assert!(pkce.verifier.len() >= 43);
        assert!(pkce.challenge.len() >= 43);
        let url = build_auth_url(
            "123456.apps.googleusercontent.com",
            "http://127.0.0.1:45678/callback",
            &pkce,
        )
        .unwrap();
        assert!(url.starts_with("https://accounts.google.com/"));
        assert!(url.contains("drive.appdata"));
        assert!(url.contains("code_challenge_method=S256"));
        assert!(build_auth_url("bad-id", "http://127.0.0.1:1/cb", &pkce).is_err());
    }
}
