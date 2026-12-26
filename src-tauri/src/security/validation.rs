use crate::error::{AppError, AppResult};
use once_cell::sync::Lazy;
use regex::Regex;

pub const MAX_FOLDER_NAME_LEN: usize = 120;
pub const MAX_NOTE_TITLE_LEN: usize = 300;
pub const MAX_NOTE_CONTENT_BYTES: usize = 10 * 1024 * 1024; // 10 MB
pub const MAX_ATTACHMENT_BYTES: usize = 50 * 1024 * 1024; // 50 MB
pub const MAX_SEARCH_QUERY_LEN: usize = 200;
pub const MAX_TAG_NAME_LEN: usize = 64;
pub const MAX_SETTING_VALUE_LEN: usize = 512;

static ULID_RE: Lazy<Regex> = Lazy::new(|| Regex::new(r"^[0-9A-HJKMNP-TV-Z]{26}$").unwrap());
static DATE_RE: Lazy<Regex> = Lazy::new(|| Regex::new(r"^\d{4}-\d{2}-\d{2}$").unwrap());
static SHA256_RE: Lazy<Regex> = Lazy::new(|| Regex::new(r"^[0-9a-f]{64}$").unwrap());

pub fn validate_id(id: &str) -> AppResult<&str> {
    let trimmed = id.trim();
    if !ULID_RE.is_match(trimmed) {
        return Err(AppError::Validation("Invalid identifier format.".into()));
    }
    Ok(trimmed)
}

pub fn validate_optional_id(id: Option<&str>) -> AppResult<Option<String>> {
    match id {
        None | Some("") => Ok(None),
        Some(raw) => Ok(Some(validate_id(raw)?.to_string())),
    }
}

pub fn validate_sha256(hex: &str) -> AppResult<&str> {
    let trimmed = hex.trim();
    if !SHA256_RE.is_match(trimmed) {
        return Err(AppError::Validation("Invalid content hash.".into()));
    }
    Ok(trimmed)
}

pub fn validate_folder_name(name: &str) -> AppResult<String> {
    let trimmed = name.trim();
    if trimmed.is_empty() {
        return Err(AppError::Validation("Folder name cannot be empty.".into()));
    }
    if trimmed.chars().count() > MAX_FOLDER_NAME_LEN {
        return Err(AppError::Validation("Folder name is too long.".into()));
    }
    Ok(trimmed.to_string())
}

pub fn validate_note_title(title: &str) -> AppResult<String> {
    let cleaned = title.replace(['\r', '\n', '\0'], " ");
    let trimmed = cleaned.trim();
    if trimmed.chars().count() > MAX_NOTE_TITLE_LEN {
        return Err(AppError::Validation("Note title is too long.".into()));
    }
    Ok(trimmed.to_string())
}

pub fn validate_note_content(content: &str) -> AppResult<()> {
    if content.len() > MAX_NOTE_CONTENT_BYTES {
        return Err(AppError::Validation("Note content exceeds 10 MB limit.".into()));
    }
    Ok(())
}

pub fn validate_doc_type(doc_type: &str) -> AppResult<&'static str> {
    match doc_type.trim() {
        "rich" => Ok("rich"),
        "markdown" => Ok("markdown"),
        "latex" => Ok("latex"),
        _ => Err(AppError::Validation("Unsupported document type.".into())),
    }
}

pub fn validate_paper_style(style: &str) -> AppResult<&'static str> {
    match style.trim() {
        "blank" => Ok("blank"),
        "dot" => Ok("dot"),
        "grid" => Ok("grid"),
        "lined" => Ok("lined"),
        _ => Err(AppError::Validation("Unsupported paper style.".into())),
    }
}

pub fn validate_attachment_kind(kind: &str) -> AppResult<&'static str> {
    match kind.trim() {
        "image" => Ok("image"),
        "pdf" => Ok("pdf"),
        "audio" => Ok("audio"),
        "sketch" => Ok("sketch"),
        "file" => Ok("file"),
        _ => Err(AppError::Validation("Unsupported attachment kind.".into())),
    }
}

pub fn validate_display_mode(mode: &str) -> AppResult<&'static str> {
    match mode.trim() {
        "pill" => Ok("pill"),
        "inline" => Ok("inline"),
        _ => Err(AppError::Validation("Unsupported display mode.".into())),
    }
}

pub fn validate_date_iso(date: &str) -> AppResult<String> {
    let trimmed = date.trim();
    if !DATE_RE.is_match(trimmed) {
        return Err(AppError::Validation("Invalid date format (expected YYYY-MM-DD).".into()));
    }
    if chrono::NaiveDate::parse_from_str(trimmed, "%Y-%m-%d").is_err() {
        return Err(AppError::Validation("Invalid calendar date.".into()));
    }
    Ok(trimmed.to_string())
}

pub fn validate_icon(icon: &str) -> AppResult<String> {
    let allowed = [
        "folder", "book", "code", "cpu", "file", "flask", "hash", "home",
        "inbox", "layers", "music", "pen", "star", "tag", "terminal", "zap",
    ];
    let trimmed = icon.trim();
    if allowed.contains(&trimmed) {
        Ok(trimmed.to_string())
    } else {
        Ok("folder".to_string())
    }
}

pub fn validate_setting(key: &str, value: &str) -> AppResult<(&'static str, String)> {
    if value.len() > MAX_SETTING_VALUE_LEN {
        return Err(AppError::Validation("Setting value is too long.".into()));
    }
    let val = value.trim();
    match key.trim() {
        "theme" if ["oled-pure", "chassis-3a", "recorder-x", "eink-paper"].contains(&val) => {
            Ok(("theme", val.to_string()))
        }
        "mode" if ["dark", "light"].contains(&val) => Ok(("mode", val.to_string())),
        "hardware" if ["minimal", "exposed"].contains(&val) => Ok(("hardware", val.to_string())),
        "default_doc_type" if ["rich", "markdown", "latex"].contains(&val) => {
            Ok(("default_doc_type", val.to_string()))
        }
        "default_paper_style" if ["blank", "dot", "grid", "lined"].contains(&val) => {
            Ok(("default_paper_style", val.to_string()))
        }
        "mobile_view" if ["list", "grid"].contains(&val) => Ok(("mobile_view", val.to_string())),
        "desktop_view" if ["list", "grid"].contains(&val) => Ok(("desktop_view", val.to_string())),
        "sort_by" if ["updated", "created", "title"].contains(&val) => Ok(("sort_by", val.to_string())),
        "auto_sort_checklists" if ["true", "false"].contains(&val) => {
            Ok(("auto_sort_checklists", val.to_string()))
        }
        "mono_highlights" if ["true", "false"].contains(&val) => {
            Ok(("mono_highlights", val.to_string()))
        }
        "vault_auto_lock_mins" if ["0", "1", "5", "15", "30"].contains(&val) => {
            Ok(("vault_auto_lock_mins", val.to_string()))
        }
        "gdrive_client_id" => Ok(("gdrive_client_id", val.to_string())),
        "sync_folder_path" => Ok(("sync_folder_path", val.to_string())),
        "show_daily_note" if ["true", "false"].contains(&val) => {
            Ok(("show_daily_note", val.to_string()))
        }
        "show_smart_folders" if ["true", "false"].contains(&val) => {
            Ok(("show_smart_folders", val.to_string()))
        }
        "show_tags" if ["true", "false"].contains(&val) => {
            Ok(("show_tags", val.to_string()))
        }
        "show_attachments" if ["true", "false"].contains(&val) => {
            Ok(("show_attachments", val.to_string()))
        }
        "show_graph" if ["true", "false"].contains(&val) => {
            Ok(("show_graph", val.to_string()))
        }
        "show_vault" if ["true", "false"].contains(&val) => {
            Ok(("show_vault", val.to_string()))
        }
        _ => Err(AppError::Validation("Invalid setting key or value.".into())),
    }
}

pub fn sanitize_filename(name: &str) -> String {
    let stripped = name
        .replace(['/', '\\', '\0', ':', '*', '?', '"', '<', '>', '|'], "_")
        .replace("..", "_");
    let trimmed = stripped.trim().trim_matches('.');
    if trimmed.is_empty() || trimmed.chars().all(|c| c == '_') {
        "untitled".to_string()
    } else {
        trimmed.chars().take(120).collect()
    }
}

pub fn is_executable_magic(bytes: &[u8]) -> bool {
    if bytes.len() < 2 {
        return false;
    }
    // Windows PE / DOS MZ
    if &bytes[0..2] == b"MZ" {
        return true;
    }
    // Shebang script
    if &bytes[0..2] == b"#!" {
        return true;
    }
    if bytes.len() >= 4 {
        let head = &bytes[0..4];
        // ELF
        if head == b"\x7fELF" {
            return true;
        }
        // Mach-O 32/64 & universal fat binary
        if matches!(
            head,
            b"\xfe\xed\xfa\xce"
                | b"\xce\xfa\xed\xfe"
                | b"\xfe\xed\xfa\xcf"
                | b"\xcf\xfa\xed\xfe"
                | b"\xca\xfe\xba\xbe"
        ) {
            return true;
        }
    }
    false
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DetectedFileType {
    Png,
    Jpeg,
    Webp,
    Gif,
    Pdf,
    Wav,
    Mp3,
    Ogg,
    Webm,
    M4a,
}

impl DetectedFileType {
    pub fn mime_type(&self) -> &'static str {
        match self {
            DetectedFileType::Png => "image/png",
            DetectedFileType::Jpeg => "image/jpeg",
            DetectedFileType::Webp => "image/webp",
            DetectedFileType::Gif => "image/gif",
            DetectedFileType::Pdf => "application/pdf",
            DetectedFileType::Wav => "audio/wav",
            DetectedFileType::Mp3 => "audio/mpeg",
            DetectedFileType::Ogg => "audio/ogg",
            DetectedFileType::Webm => "audio/webm",
            DetectedFileType::M4a => "audio/mp4",
        }
    }
}

/// Validates file contents by inspecting magic bytes rather than trusting filename extensions.
pub fn validate_magic_bytes(bytes: &[u8]) -> AppResult<DetectedFileType> {
    if bytes.len() < 4 {
        return Err(AppError::Validation("Unsupported or truncated file.".into()));
    }
    if bytes.len() >= 8 && &bytes[0..8] == b"\x89PNG\r\n\x1a\n" {
        return Ok(DetectedFileType::Png);
    }
    if bytes.len() >= 3 && &bytes[0..3] == b"\xFF\xD8\xFF" {
        return Ok(DetectedFileType::Jpeg);
    }
    if bytes.len() >= 6 && (&bytes[0..6] == b"GIF87a" || &bytes[0..6] == b"GIF89a") {
        return Ok(DetectedFileType::Gif);
    }
    if bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        return Ok(DetectedFileType::Webp);
    }
    if bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WAVE" {
        return Ok(DetectedFileType::Wav);
    }
    if bytes.len() >= 5 && &bytes[0..5] == b"%PDF-" {
        return Ok(DetectedFileType::Pdf);
    }
    if bytes.len() >= 4 && &bytes[0..4] == b"OggS" {
        return Ok(DetectedFileType::Ogg);
    }
    if bytes.len() >= 4 && &bytes[0..4] == b"\x1A\x45\xDF\xA3" {
        return Ok(DetectedFileType::Webm);
    }
    if bytes.len() >= 3 && &bytes[0..3] == b"ID3" {
        return Ok(DetectedFileType::Mp3);
    }
    if bytes.len() >= 2 && bytes[0] == 0xFF && (bytes[1] & 0xE0) == 0xE0 {
        return Ok(DetectedFileType::Mp3);
    }
    if bytes.len() >= 12 && &bytes[4..8] == b"ftyp" {
        let brand = &bytes[8..12];
        if brand == b"M4A " || brand == b"isom" || brand == b"mp42" || brand == b"qt  " {
            return Ok(DetectedFileType::M4a);
        }
    }
    Err(AppError::Validation("Unsupported file signature.".into()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_magic_bytes_strictly() {
        let png = b"\x89PNG\r\n\x1a\n\x00\x00\x00\rIHDR";
        assert_eq!(validate_magic_bytes(png).unwrap(), DetectedFileType::Png);

        let pdf = b"%PDF-1.7\n1 0 obj";
        assert_eq!(validate_magic_bytes(pdf).unwrap(), DetectedFileType::Pdf);

        let jpeg = b"\xFF\xD8\xFF\xE0\x00\x10JFIF";
        assert_eq!(validate_magic_bytes(jpeg).unwrap(), DetectedFileType::Jpeg);

        let webp = b"RIFF\x24\x00\x00\x00WEBP";
        assert_eq!(validate_magic_bytes(webp).unwrap(), DetectedFileType::Webp);

        let fake_png = b"<script>alert(1)</script>";
        assert!(validate_magic_bytes(fake_png).is_err());
        assert!(validate_magic_bytes(b"ab").is_err());
    }

    #[test]
    fn rejects_executable_magic_bytes() {
        assert!(is_executable_magic(b"MZ\x90\x00"));
        assert!(is_executable_magic(b"\x7fELF\x02\x01"));
        assert!(is_executable_magic(b"\xcf\xfa\xed\xfe"));
        assert!(is_executable_magic(b"#!/bin/sh"));
        assert!(!is_executable_magic(b"plain text note"));
    }

    #[test]
    fn sanitizes_filenames_and_rejects_traversal() {
        assert_eq!(sanitize_filename("../../etc/passwd"), "____etc_passwd");
        assert_eq!(sanitize_filename(".."), "untitled");
        assert_eq!(sanitize_filename("Report: Q4/2026.md"), "Report_ Q4_2026.md");
    }

    #[test]
    fn validates_settings_allowlist() {
        assert!(validate_setting("theme", "chassis-3a").is_ok());
        assert!(validate_setting("vault_auto_lock_mins", "5").is_ok());
        assert!(validate_setting("show_tags", "true").is_ok());
        assert!(validate_setting("show_smart_folders", "false").is_ok());
        assert!(validate_setting("show_daily_note", "maybe").is_err());
        assert!(validate_setting("vault_auto_lock_mins", "999").is_err());
        assert!(validate_setting("theme", "arbitrary-css").is_err());
        assert!(validate_setting("unknown_key", "true").is_err());
    }
}
