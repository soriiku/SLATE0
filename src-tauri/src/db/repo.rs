use crate::crypto::{decrypt_bytes, encrypt_bytes, LockedPayload, VaultKey};
use crate::db::parser::{
    build_preview, build_safe_fts_query, count_chars, count_words, extract_plain_text,
    extract_tags, extract_wiki_links, parse_search_query,
};
use crate::error::{AppError, AppResult};
use crate::security::validation::{
    validate_date_iso, validate_doc_type, validate_folder_name, validate_icon,
    validate_id, validate_note_content, validate_note_title, validate_optional_id,
    validate_paper_style, validate_setting,
};
use crate::sync::crdt::MergedNoteFields;
use rusqlite::{params, types::Value as SqlValue, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use ulid::Ulid;

const MAX_AUTO_SNAPSHOTS_PER_NOTE: i64 = 30;
const TRASH_RETENTION_DAYS: i64 = 30;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Folder {
    pub id: String,
    pub parent_id: Option<String>,
    pub name: String,
    pub icon: String,
    pub sort_order: i64,
    pub note_count: i64,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NoteSummary {
    pub id: String,
    pub folder_id: Option<String>,
    pub title: String,
    pub doc_type: String,
    pub preview_text: String,
    pub paper_style: String,
    pub is_pinned: bool,
    pub is_locked: bool,
    pub word_count: i64,
    pub char_count: i64,
    pub tags: Vec<String>,
    pub created_at: String,
    pub updated_at: String,
    pub deleted_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NoteDetail {
    pub id: String,
    pub folder_id: Option<String>,
    pub title: String,
    pub doc_type: String,
    pub content: String,
    pub preview_text: String,
    pub paper_style: String,
    pub is_pinned: bool,
    pub is_locked: bool,
    pub word_count: i64,
    pub char_count: i64,
    pub tags: Vec<String>,
    pub created_at: String,
    pub updated_at: String,
    pub deleted_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TagCount {
    pub name: String,
    pub count: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NoteLinkInfo {
    pub note_id: Option<String>,
    pub title: String,
    pub doc_type: Option<String>,
    pub preview_text: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BacklinksResult {
    pub incoming: Vec<NoteLinkInfo>,
    pub outgoing: Vec<NoteLinkInfo>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NoteSnapshot {
    pub id: String,
    pub note_id: String,
    pub title: String,
    pub doc_type: String,
    pub content: String,
    pub reason: String,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SmartFolder {
    pub id: String,
    pub name: String,
    pub icon: String,
    pub rules_json: String,
    pub sort_order: i64,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SmartFolderRules {
    pub match_mode: String, // "all" | "any"
    #[serde(default)]
    pub doc_type: Option<String>,
    #[serde(default)]
    pub tag: Option<String>,
    #[serde(default)]
    pub is_pinned: Option<bool>,
    #[serde(default)]
    pub is_locked: Option<bool>,
    #[serde(default)]
    pub has_attachment_kind: Option<String>,
    #[serde(default)]
    pub updated_within_days: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TemplateItem {
    pub id: String,
    pub name: String,
    pub doc_type: String,
    pub paper_style: String,
    pub content: String,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct GraphNode {
    pub id: String,
    pub title: String,
    pub doc_type: String,
    pub is_pinned: bool,
    pub link_count: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct GraphEdge {
    pub source: String,
    pub target: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct GraphData {
    pub nodes: Vec<GraphNode>,
    pub edges: Vec<GraphEdge>,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct SearchFilter {
    pub query: Option<String>,
    pub folder_id: Option<String>,
    pub smart_folder_id: Option<String>,
    pub tag: Option<String>,
    pub doc_type: Option<String>,
    pub pinned_only: Option<bool>,
    pub include_trash: Option<bool>,
    pub sort_by: Option<String>,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct UpdateNoteInput {
    pub id: String,
    pub title: Option<String>,
    pub content: Option<String>,
    pub folder_id: Option<Option<String>>,
    pub doc_type: Option<String>,
    pub paper_style: Option<String>,
    pub is_pinned: Option<bool>,
    pub create_snapshot_reason: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct WorkspaceCounts {
    pub all_notes: i64,
    pub pinned: i64,
    pub locked: i64,
    pub trash: i64,
    pub attachments: i64,
}

fn now_iso() -> String {
    chrono::Utc::now().to_rfc3339()
}

fn new_id() -> String {
    Ulid::new().to_string()
}

pub fn default_settings() -> HashMap<String, String> {
    let mut map = HashMap::new();
    map.insert("theme".into(), "oled-pure".into());
    map.insert("mode".into(), "dark".into());
    map.insert("hardware".into(), "exposed".into());
    map.insert("default_doc_type".into(), "rich".into());
    map.insert("default_paper_style".into(), "dot".into());
    map.insert("mobile_view".into(), "list".into());
    map.insert("desktop_view".into(), "list".into());
    map.insert("sort_by".into(), "updated".into());
    map.insert("auto_sort_checklists".into(), "true".into());
    map.insert("mono_highlights".into(), "false".into());
    map.insert("vault_auto_lock_mins".into(), "5".into());
    map.insert("gdrive_client_id".into(), "".into());
    map.insert("sync_folder_path".into(), "".into());
    map.insert("show_daily_note".into(), "false".into());
    map.insert("show_smart_folders".into(), "false".into());
    map.insert("show_tags".into(), "false".into());
    map.insert("show_attachments".into(), "false".into());
    map.insert("show_graph".into(), "false".into());
    map.insert("show_vault".into(), "false".into());
    map
}

pub fn seed_if_empty(conn: &Connection) -> AppResult<()> {
    let count: i64 = conn.query_row("SELECT COUNT(*) FROM notes", [], |r| r.get(0))?;
    if count == 0 {
        let ts = now_iso();
        let f_system = new_id();
        let f_research = new_id();

        conn.execute(
            "INSERT INTO folders (id, parent_id, name, icon, sort_order, created_at, updated_at)
             VALUES (?1, NULL, ?2, 'layers', 0, ?3, ?3)",
            params![f_system, "System", ts],
        )?;
        conn.execute(
            "INSERT INTO folders (id, parent_id, name, icon, sort_order, created_at, updated_at)
             VALUES (?1, NULL, ?2, 'folder', 1, ?3, ?3)",
            params![f_research, "Research", ts],
        )?;

        let rich_json = serde_json::json!({
            "type": "doc",
            "content": [
                {
                    "type": "heading",
                    "attrs": { "level": 2, "collapsed": false },
                    "content": [{ "type": "text", "text": "Design Principles" }]
                },
                {
                    "type": "paragraph",
                    "content": [
                        { "type": "text", "text": "Welcome to " },
                        { "type": "text", "marks": [{ "type": "bold" }], "text": "SLATE(0)" },
                        { "type": "text", "text": " — a local-first notes instrument inspired by Nothing industrial design. Try Math (Σ), Vector Sketching, Audio Memos, PDF Markup, Vault Lock, Graph View, and free Google Drive sync. #welcome #slate0" }
                    ]
                },
                {
                    "type": "paragraph",
                    "content": [
                        { "type": "text", "text": "Explore starter modes: [[Markdown Spec]] and [[Optics Lab Equations]]." }
                    ]
                },
                {
                    "type": "heading",
                    "attrs": { "level": 2, "collapsed": false },
                    "content": [{ "type": "text", "text": "Checklist" }]
                },
                {
                    "type": "taskList",
                    "content": [
                        {
                            "type": "taskItem",
                            "attrs": { "checked": true },
                            "content": [{ "type": "paragraph", "content": [{ "type": "text", "text": "Local SQLite FTS5 + Argon2id/XChaCha20 Vault ready" }] }]
                        },
                        {
                            "type": "taskItem",
                            "attrs": { "checked": false },
                            "content": [{ "type": "paragraph", "content": [{ "type": "text", "text": "Open Note Settings (⋯) to switch between Rich, Markdown, and LaTeX" }] }]
                        },
                        {
                            "type": "taskItem",
                            "attrs": { "checked": false },
                            "content": [{ "type": "paragraph", "content": [{ "type": "text", "text": "Try Sketching (Dot-Stipple brush) or Σ Math Notes in the header" }] }]
                        },
                        {
                            "type": "taskItem",
                            "attrs": { "checked": false },
                            "content": [{ "type": "paragraph", "content": [{ "type": "text", "text": "Configure free Google Drive or Folder Sync inside Settings" }] }]
                        }
                    ]
                },
                {
                    "type": "heading",
                    "attrs": { "level": 2, "collapsed": false },
                    "content": [{ "type": "text", "text": "Document Modes" }]
                },
                {
                    "type": "table",
                    "content": [
                        {
                            "type": "tableRow",
                            "content": [
                                { "type": "tableHeader", "content": [{ "type": "paragraph", "content": [{ "type": "text", "text": "MODE" }] }] },
                                { "type": "tableHeader", "content": [{ "type": "paragraph", "content": [{ "type": "text", "text": "ENGINE" }] }] },
                                { "type": "tableHeader", "content": [{ "type": "paragraph", "content": [{ "type": "text", "text": "BEST FOR" }] }] }
                            ]
                        },
                        {
                            "type": "tableRow",
                            "content": [
                                { "type": "tableCell", "content": [{ "type": "paragraph", "content": [{ "type": "text", "text": "RICH" }] }] },
                                { "type": "tableCell", "content": [{ "type": "paragraph", "content": [{ "type": "text", "text": "TipTap" }] }] },
                                { "type": "tableCell", "content": [{ "type": "paragraph", "content": [{ "type": "text", "text": "Everyday notes, checklists, tables" }] }] }
                            ]
                        },
                        {
                            "type": "tableRow",
                            "content": [
                                { "type": "tableCell", "content": [{ "type": "paragraph", "content": [{ "type": "text", "text": "MARKDOWN" }] }] },
                                { "type": "tableCell", "content": [{ "type": "paragraph", "content": [{ "type": "text", "text": "CodeMirror 6" }] }] },
                                { "type": "tableCell", "content": [{ "type": "paragraph", "content": [{ "type": "text", "text": "Docs, callouts, YAML, wiki links" }] }] }
                            ]
                        },
                        {
                            "type": "tableRow",
                            "content": [
                                { "type": "tableCell", "content": [{ "type": "paragraph", "content": [{ "type": "text", "text": "LATEX" }] }] },
                                { "type": "tableCell", "content": [{ "type": "paragraph", "content": [{ "type": "text", "text": "CodeMirror + KaTeX" }] }] },
                                { "type": "tableCell", "content": [{ "type": "paragraph", "content": [{ "type": "text", "text": "Math, physics, proofs, papers" }] }] }
                            ]
                        }
                    ]
                }
            ]
        })
        .to_string();

        let n1 = create_note_internal(
            conn,
            Some(f_system),
            "SLATE(0) Welcome",
            "rich",
            &rich_json,
            "dot",
            true,
        )?;

        let md_sample = "---\nstatus: active\nversion: 0.2.0\n---\n\n# Markdown Specification\n\nWrite **GitHub Flavored Markdown** with YAML frontmatter, Obsidian callouts, inline math $E = mc^2$, and block formulas:\n\n$$\n\\sum_{k=1}^{n} k = \\frac{n(n+1)}{2}\n$$\n\n> [!NOTE]\n> Monochrome first. Active states invert. Red signals status.\n\n## Features\n\n- [x] Source / Split / Preview views\n- [x] Callouts (`[!NOTE]`, `[!TIP]`, `[!WARNING]`)\n- [x] Strict DOMPurify HTML sanitization\n\nRelated: [[SLATE(0) Welcome]] #markdown #spec/v1\n";
        create_note_internal(
            conn,
            Some(f_research.clone()),
            "Markdown Spec",
            "markdown",
            md_sample,
            "grid",
            false,
        )?;

        let tex_sample = r"\title{Wave Interference Notes}
\author{SLATE(0) Lab}
\date{2026-12-26}

\section{Superposition Principle}
When two coherent waves overlap, the resultant displacement satisfies the linear wave equation. See Equation \ref{eq:wave}. #latex #physics/optics

\begin{equation}\label{eq:wave}
\frac{\partial^2 u}{\partial t^2} = c^2 \nabla^2 u
\end{equation}

\subsection{Complex Amplitude}
\begin{equation}\label{eq:plane}
\Psi(x,t) = A e^{i(kx - \omega t)}
\end{equation}

\begin{definition}
Two sources are \textbf{coherent} when they maintain a constant relative phase difference $\Delta\phi$.
\end{definition}

Back to [[SLATE(0) Welcome]].
";
        create_note_internal(
            conn,
            Some(f_research),
            "Optics Lab Equations",
            "latex",
            tex_sample,
            "dot",
            false,
        )?;

        resolve_all_links(conn)?;
        let _ = create_snapshot_internal(conn, &n1.id, "SLATE(0) Welcome", "rich", &rich_json, "initial");
    }

    seed_smart_folders_and_templates(conn)?;
    Ok(())
}

fn seed_smart_folders_and_templates(conn: &Connection) -> AppResult<()> {
    let sf_count: i64 = conn.query_row("SELECT COUNT(*) FROM smart_folders", [], |r| r.get(0))?;
    if sf_count == 0 {
        let now = now_iso();
        let presets = [
            ("Pinned Signals", "star", serde_json::json!({ "match_mode": "all", "is_pinned": true })),
            ("Markdown Notes", "code", serde_json::json!({ "match_mode": "all", "doc_type": "markdown" })),
            ("LaTeX Papers", "flask", serde_json::json!({ "match_mode": "all", "doc_type": "latex" })),
            ("Recent (7d)", "zap", serde_json::json!({ "match_mode": "all", "updated_within_days": 7 })),
        ];
        for (i, (name, icon, rules)) in presets.into_iter().enumerate() {
            conn.execute(
                "INSERT INTO smart_folders (id, name, icon, rules_json, sort_order, created_at, updated_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?6)",
                params![new_id(), name, icon, rules.to_string(), i as i64, now],
            )?;
        }
    }

    let t_count: i64 = conn.query_row("SELECT COUNT(*) FROM templates", [], |r| r.get(0))?;
    if t_count == 0 {
        let now = now_iso();
        let templates = [
            (
                "Meeting Telemetry",
                "markdown",
                "dot",
                "# Meeting Telemetry\n\n- **Date:** \n- **Attendees:** \n\n## Agenda\n- \n\n## Action Items\n- [ ] \n\n#meeting\n",
            ),
            (
                "Daily Log",
                "markdown",
                "dot",
                "# Daily Log\n\n## Priorities\n- [ ] \n- [ ] \n- [ ] \n\n## Notes\n\n#daily\n",
            ),
            (
                "LaTeX Lab Paper",
                "latex",
                "grid",
                "\\title{Experiment Title}\n\\author{Author}\n\\date{\\today}\n\n\\section{Objective}\nDescribe goal here.\n\n\\section{Model}\n\\begin{equation}\\label{eq:model}\n  y = mx + b\n\\end{equation}\n\n\\section{Results}\nRefer to Eq. \\ref{eq:model}.\n",
            ),
            (
                "Task Checklist",
                "rich",
                "lined",
                r#"{"type":"doc","content":[{"type":"heading","attrs":{"level":2,"collapsed":false},"content":[{"type":"text","text":"Tasks"}]},{"type":"taskList","content":[{"type":"taskItem","attrs":{"checked":false},"content":[{"type":"paragraph","content":[{"type":"text","text":"First item"}]}]},{"type":"taskItem","attrs":{"checked":false},"content":[{"type":"paragraph","content":[{"type":"text","text":"Second item"}]}]}]}]}"#,
            ),
        ];
        for (name, dt, paper, content) in templates {
            conn.execute(
                "INSERT INTO templates (id, name, doc_type, paper_style, content, created_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                params![new_id(), name, dt, paper, content, now],
            )?;
        }
    }
    Ok(())
}

pub fn purge_expired_trash(conn: &Connection) -> AppResult<i64> {
    let cutoff = (chrono::Utc::now() - chrono::Duration::days(TRASH_RETENTION_DAYS)).to_rfc3339();
    let mut stmt = conn.prepare("SELECT id FROM notes WHERE deleted_at IS NOT NULL AND deleted_at < ?1")?;
    let ids: Vec<String> = stmt
        .query_map(params![cutoff], |r| r.get(0))?
        .collect::<Result<_, _>>()?;
    let deleted = ids.len() as i64;
    for id in ids {
        conn.execute("DELETE FROM notes_fts WHERE note_id = ?1", params![id])?;
        conn.execute("DELETE FROM notes WHERE id = ?1", params![id])?;
    }
    Ok(deleted)
}

pub fn list_folders(conn: &Connection) -> AppResult<Vec<Folder>> {
    let mut stmt = conn.prepare(
        "SELECT f.id, f.parent_id, f.name, f.icon, f.sort_order, f.created_at, f.updated_at,
                (SELECT COUNT(*) FROM notes n WHERE n.folder_id = f.id AND n.deleted_at IS NULL) AS note_count
         FROM folders f
         WHERE f.deleted_at IS NULL
         ORDER BY f.sort_order ASC, LOWER(f.name) ASC",
    )?;
    let rows = stmt.query_map([], |r| {
        Ok(Folder {
            id: r.get(0)?,
            parent_id: r.get(1)?,
            name: r.get(2)?,
            icon: r.get(3)?,
            sort_order: r.get(4)?,
            created_at: r.get(5)?,
            updated_at: r.get(6)?,
            note_count: r.get(7)?,
        })
    })?;
    Ok(rows.collect::<Result<_, _>>()?)
}

pub fn create_folder(
    conn: &Connection,
    name: &str,
    parent_id: Option<&str>,
    icon: Option<&str>,
) -> AppResult<Folder> {
    let clean_name = validate_folder_name(name)?;
    let clean_parent = validate_optional_id(parent_id)?;
    if let Some(ref pid) = clean_parent {
        let exists: Option<String> = conn
            .query_row(
                "SELECT id FROM folders WHERE id = ?1 AND deleted_at IS NULL",
                params![pid],
                |r| r.get(0),
            )
            .optional()?;
        if exists.is_none() {
            return Err(AppError::NotFound);
        }
    }
    let clean_icon = validate_icon(icon.unwrap_or("folder"))?;
    let id = new_id();
    let ts = now_iso();
    let next_order: i64 = conn.query_row(
        "SELECT COALESCE(MAX(sort_order), -1) + 1 FROM folders WHERE deleted_at IS NULL",
        [],
        |r| r.get(0),
    )?;
    conn.execute(
        "INSERT INTO folders (id, parent_id, name, icon, sort_order, created_at, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?6)",
        params![id, clean_parent, clean_name, clean_icon, next_order, ts],
    )?;
    Ok(Folder {
        id,
        parent_id: clean_parent,
        name: clean_name,
        icon: clean_icon,
        sort_order: next_order,
        note_count: 0,
        created_at: ts.clone(),
        updated_at: ts,
    })
}

pub fn rename_folder(conn: &Connection, id: &str, name: &str) -> AppResult<Folder> {
    let clean_id = validate_id(id)?;
    let clean_name = validate_folder_name(name)?;
    let ts = now_iso();
    let changed = conn.execute(
        "UPDATE folders SET name = ?1, updated_at = ?2 WHERE id = ?3 AND deleted_at IS NULL",
        params![clean_name, ts, clean_id],
    )?;
    if changed == 0 {
        return Err(AppError::NotFound);
    }
    let folder = conn.query_row(
        "SELECT f.id, f.parent_id, f.name, f.icon, f.sort_order, f.created_at, f.updated_at,
                (SELECT COUNT(*) FROM notes n WHERE n.folder_id = f.id AND n.deleted_at IS NULL)
         FROM folders f WHERE f.id = ?1",
        params![clean_id],
        |r| {
            Ok(Folder {
                id: r.get(0)?,
                parent_id: r.get(1)?,
                name: r.get(2)?,
                icon: r.get(3)?,
                sort_order: r.get(4)?,
                created_at: r.get(5)?,
                updated_at: r.get(6)?,
                note_count: r.get(7)?,
            })
        },
    )?;
    Ok(folder)
}

pub fn move_folder(conn: &Connection, id: &str, new_parent_id: Option<&str>) -> AppResult<()> {
    let clean_id = validate_id(id)?;
    let clean_parent = validate_optional_id(new_parent_id)?;
    if let Some(ref pid) = clean_parent {
        if pid == clean_id {
            return Err(AppError::Validation("A folder cannot be moved into itself.".into()));
        }
        let mut cursor = Some(pid.clone());
        let mut depth = 0;
        while let Some(cur) = cursor {
            if cur == clean_id {
                return Err(AppError::Validation("Cannot move folder into its own subfolder.".into()));
            }
            depth += 1;
            if depth > 64 {
                return Err(AppError::Validation("Folder nesting limit exceeded.".into()));
            }
            cursor = conn
                .query_row(
                    "SELECT parent_id FROM folders WHERE id = ?1 AND deleted_at IS NULL",
                    params![cur],
                    |r| r.get::<_, Option<String>>(0),
                )
                .optional()?
                .flatten();
        }
    }
    let ts = now_iso();
    let changed = conn.execute(
        "UPDATE folders SET parent_id = ?1, updated_at = ?2 WHERE id = ?3 AND deleted_at IS NULL",
        params![clean_parent, ts, clean_id],
    )?;
    if changed == 0 {
        return Err(AppError::NotFound);
    }
    Ok(())
}

pub fn delete_folder(conn: &Connection, id: &str) -> AppResult<()> {
    let clean_id = validate_id(id)?;
    let ts = now_iso();
    conn.execute(
        "UPDATE folders SET parent_id = NULL, updated_at = ?1 WHERE parent_id = ?2",
        params![ts, clean_id],
    )?;
    conn.execute(
        "UPDATE notes SET folder_id = NULL, updated_at = ?1 WHERE folder_id = ?2",
        params![ts, clean_id],
    )?;
    let changed = conn.execute(
        "UPDATE folders SET deleted_at = ?1, updated_at = ?1 WHERE id = ?2 AND deleted_at IS NULL",
        params![ts, clean_id],
    )?;
    if changed == 0 {
        return Err(AppError::NotFound);
    }
    Ok(())
}

fn create_note_internal(
    conn: &Connection,
    folder_id: Option<String>,
    title: &str,
    doc_type: &str,
    content: &str,
    paper_style: &str,
    is_pinned: bool,
) -> AppResult<NoteDetail> {
    let id = new_id();
    let ts = now_iso();
    let plain_text = extract_plain_text(doc_type, content);
    let preview_text = build_preview(&plain_text);
    let word_count = count_words(&plain_text);
    let char_count = count_chars(&plain_text);
    let tags = extract_tags(&format!("{title}\n{plain_text}"));
    let links = extract_wiki_links(&format!("{title}\n{plain_text}"));

    conn.execute(
        "INSERT INTO notes (id, folder_id, title, doc_type, content, plain_text, preview_text,
                            paper_style, is_pinned, is_locked, word_count, char_count, created_at, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, 0, ?10, ?11, ?12, ?12)",
        params![
            id,
            folder_id,
            title,
            doc_type,
            content,
            plain_text,
            preview_text,
            paper_style,
            if is_pinned { 1i64 } else { 0i64 },
            word_count,
            char_count,
            ts
        ],
    )?;

    sync_note_metadata(conn, &id, title, &plain_text, &tags, &links)?;

    Ok(NoteDetail {
        id,
        folder_id,
        title: title.to_string(),
        doc_type: doc_type.to_string(),
        content: content.to_string(),
        preview_text,
        paper_style: paper_style.to_string(),
        is_pinned,
        is_locked: false,
        word_count,
        char_count,
        tags,
        created_at: ts.clone(),
        updated_at: ts,
        deleted_at: None,
    })
}

pub fn create_note(
    conn: &Connection,
    folder_id: Option<&str>,
    title: Option<&str>,
    doc_type: Option<&str>,
    content: Option<&str>,
    paper_style: Option<&str>,
) -> AppResult<NoteDetail> {
    let clean_folder = validate_optional_id(folder_id)?;
    let clean_doc_type = validate_doc_type(doc_type.unwrap_or("rich"))?;
    let clean_paper = validate_paper_style(paper_style.unwrap_or("dot"))?;
    let clean_title = validate_note_title(title.unwrap_or(""))?;
    let default_content = match clean_doc_type {
        "rich" => r#"{"type":"doc","content":[{"type":"paragraph"}]}"#,
        _ => "",
    };
    let raw_content = content.unwrap_or(default_content);
    validate_note_content(raw_content)?;

    let detail = create_note_internal(
        conn,
        clean_folder,
        &clean_title,
        clean_doc_type,
        raw_content,
        clean_paper,
        false,
    )?;
    resolve_all_links(conn)?;
    Ok(detail)
}

pub fn get_note(conn: &Connection, id: &str) -> AppResult<NoteDetail> {
    get_note_with_key(conn, id, None)
}

pub fn get_note_with_key(
    conn: &Connection,
    id: &str,
    vault_key: Option<&VaultKey>,
) -> AppResult<NoteDetail> {
    let clean_id = validate_id(id)?;
    let row = conn
        .query_row(
            "SELECT id, folder_id, title, doc_type, content, preview_text, paper_style,
                    is_pinned, is_locked, word_count, char_count, created_at, updated_at, deleted_at,
                    encrypted_payload, lock_nonce
             FROM notes WHERE id = ?1",
            params![clean_id],
            |r| {
                Ok((
                    NoteDetail {
                        id: r.get(0)?,
                        folder_id: r.get(1)?,
                        title: r.get(2)?,
                        doc_type: r.get(3)?,
                        content: r.get(4)?,
                        preview_text: r.get(5)?,
                        paper_style: r.get(6)?,
                        is_pinned: r.get::<_, i64>(7)? != 0,
                        is_locked: r.get::<_, i64>(8)? != 0,
                        word_count: r.get(9)?,
                        char_count: r.get(10)?,
                        tags: Vec::new(),
                        created_at: r.get(11)?,
                        updated_at: r.get(12)?,
                        deleted_at: r.get(13)?,
                    },
                    r.get::<_, Option<Vec<u8>>>(14)?,
                    r.get::<_, Option<Vec<u8>>>(15)?,
                ))
            },
        )
        .optional()?;
    let (mut note, enc_payload, lock_nonce) = row.ok_or(AppError::NotFound)?;

    if note.is_locked {
        let key = vault_key.ok_or(AppError::VaultLocked)?;
        let ct = enc_payload.ok_or(AppError::Internal)?;
        let nonce = lock_nonce.ok_or(AppError::Internal)?;
        let plain_bytes = decrypt_bytes(key, &ct, &nonce)?;
        let payload: LockedPayload = serde_json::from_slice(&plain_bytes)
            .map_err(|_| AppError::Internal)?;
        note.content = payload.content;
        note.preview_text = payload.preview_text;
        return Ok(note);
    }

    note.tags = fetch_note_tags(conn, &note.id)?;
    Ok(note)
}

pub fn lock_note(conn: &Connection, id: &str, vault_key: &VaultKey) -> AppResult<NoteDetail> {
    let existing = get_note_with_key(conn, id, Some(vault_key))?;
    if existing.is_locked {
        return Ok(existing);
    }
    let plain = extract_plain_text(&existing.doc_type, &existing.content);
    let payload = LockedPayload {
        title_hint: existing.title.clone(),
        content: existing.content.clone(),
        plain_text: plain,
        preview_text: existing.preview_text.clone(),
    };
    let json = serde_json::to_vec(&payload).map_err(|_| AppError::Internal)?;
    let (ct, nonce) = encrypt_bytes(vault_key, &json)?;
    let ts = now_iso();

    conn.execute(
        "UPDATE notes
         SET content = '', plain_text = '', preview_text = 'LOCKED',
             is_locked = 1, encrypted_payload = ?1, lock_nonce = ?2, updated_at = ?3
         WHERE id = ?4",
        params![ct, nonce.to_vec(), ts, existing.id],
    )?;
    // Scrub locked note from FTS5, tags, links, and plaintext snapshots
    conn.execute("DELETE FROM notes_fts WHERE note_id = ?1", params![existing.id])?;
    conn.execute("DELETE FROM note_tags WHERE note_id = ?1", params![existing.id])?;
    conn.execute("DELETE FROM note_links WHERE source_note_id = ?1", params![existing.id])?;
    conn.execute("DELETE FROM note_snapshots WHERE note_id = ?1", params![existing.id])?;

    get_note_with_key(conn, &existing.id, Some(vault_key))
}

pub fn unlock_note_permanently(
    conn: &Connection,
    id: &str,
    vault_key: &VaultKey,
) -> AppResult<NoteDetail> {
    let existing = get_note_with_key(conn, id, Some(vault_key))?;
    if !existing.is_locked {
        return Ok(existing);
    }
    let plain = extract_plain_text(&existing.doc_type, &existing.content);
    let preview = build_preview(&plain);
    let words = count_words(&plain);
    let chars = count_chars(&plain);
    let tags = extract_tags(&format!("{}\n{plain}", existing.title));
    let links = extract_wiki_links(&format!("{}\n{plain}", existing.title));
    let ts = now_iso();

    conn.execute(
        "UPDATE notes
         SET content = ?1, plain_text = ?2, preview_text = ?3,
             word_count = ?4, char_count = ?5, is_locked = 0,
             encrypted_payload = NULL, lock_nonce = NULL, lock_salt = NULL, updated_at = ?6
         WHERE id = ?7",
        params![existing.content, plain, preview, words, chars, ts, existing.id],
    )?;
    sync_note_metadata(conn, &existing.id, &existing.title, &plain, &tags, &links)?;
    resolve_all_links(conn)?;
    get_note(conn, &existing.id)
}

pub fn update_note(conn: &Connection, input: UpdateNoteInput) -> AppResult<NoteDetail> {
    update_note_with_key(conn, input, None)
}

pub fn update_note_with_key(
    conn: &Connection,
    input: UpdateNoteInput,
    vault_key: Option<&VaultKey>,
) -> AppResult<NoteDetail> {
    let clean_id = validate_id(&input.id)?;
    let existing = get_note_with_key(conn, clean_id, vault_key)?;

    if !existing.is_locked {
        if let Some(ref reason) = input.create_snapshot_reason {
            let safe_reason: String = reason.chars().take(48).collect();
            create_snapshot_internal(
                conn,
                &existing.id,
                &existing.title,
                &existing.doc_type,
                &existing.content,
                &safe_reason,
            )?;
        }
    }

    let next_title = match input.title {
        Some(ref t) => validate_note_title(t)?,
        None => existing.title.clone(),
    };
    let next_doc_type = match input.doc_type {
        Some(ref dt) => validate_doc_type(dt)?.to_string(),
        None => existing.doc_type.clone(),
    };
    let next_content = match input.content {
        Some(ref c) => {
            validate_note_content(c)?;
            c.clone()
        }
        None => existing.content.clone(),
    };
    let next_paper = match input.paper_style {
        Some(ref p) => validate_paper_style(p)?.to_string(),
        None => existing.paper_style.clone(),
    };
    let next_folder = match input.folder_id {
        Some(opt) => validate_optional_id(opt.as_deref())?,
        None => existing.folder_id.clone(),
    };
    let next_pinned = input.is_pinned.unwrap_or(existing.is_pinned);
    let plain_text = extract_plain_text(&next_doc_type, &next_content);
    let preview_text = build_preview(&plain_text);
    let word_count = count_words(&plain_text);
    let char_count = count_chars(&plain_text);
    let ts = now_iso();

    if existing.is_locked {
        let key = vault_key.ok_or(AppError::VaultLocked)?;
        let payload = LockedPayload {
            title_hint: next_title.clone(),
            content: next_content,
            plain_text,
            preview_text,
        };
        let json = serde_json::to_vec(&payload).map_err(|_| AppError::Internal)?;
        let (ct, nonce) = encrypt_bytes(key, &json)?;
        conn.execute(
            "UPDATE notes
             SET folder_id = ?1, title = ?2, doc_type = ?3, content = '', plain_text = '',
                 preview_text = 'LOCKED', paper_style = ?4, is_pinned = ?5, word_count = ?6,
                 char_count = ?7, encrypted_payload = ?8, lock_nonce = ?9, updated_at = ?10
             WHERE id = ?11",
            params![
                next_folder,
                next_title,
                next_doc_type,
                next_paper,
                if next_pinned { 1i64 } else { 0i64 },
                word_count,
                char_count,
                ct,
                nonce.to_vec(),
                ts,
                clean_id
            ],
        )?;
        conn.execute("DELETE FROM notes_fts WHERE note_id = ?1", params![clean_id])?;
        return get_note_with_key(conn, clean_id, vault_key);
    }

    let title_changed = next_title != existing.title;
    let tags = extract_tags(&format!("{next_title}\n{plain_text}"));
    let links = extract_wiki_links(&format!("{next_title}\n{plain_text}"));

    conn.execute(
        "UPDATE notes
         SET folder_id = ?1, title = ?2, doc_type = ?3, content = ?4, plain_text = ?5,
             preview_text = ?6, paper_style = ?7, is_pinned = ?8, word_count = ?9,
             char_count = ?10, updated_at = ?11
         WHERE id = ?12",
        params![
            next_folder,
            next_title,
            next_doc_type,
            next_content,
            plain_text,
            preview_text,
            next_paper,
            if next_pinned { 1i64 } else { 0i64 },
            word_count,
            char_count,
            ts,
            clean_id
        ],
    )?;

    if existing.deleted_at.is_none() {
        sync_note_metadata(conn, clean_id, &next_title, &plain_text, &tags, &links)?;
        if title_changed {
            resolve_all_links(conn)?;
        }
    }

    get_note(conn, clean_id)
}

/// Inserts or updates a note originating from CRDT sync or backup import.
pub fn upsert_synced_note(conn: &Connection, note_id: &str, f: &MergedNoteFields) -> AppResult<()> {
    let clean_id = validate_id(note_id)?;
    let clean_title = validate_note_title(&f.title)?;
    let clean_dt = validate_doc_type(&f.doc_type)?;
    let clean_paper = validate_paper_style(&f.paper_style)?;
    validate_note_content(&f.content)?;

    let plain_text = extract_plain_text(clean_dt, &f.content);
    let preview_text = build_preview(&plain_text);
    let word_count = count_words(&plain_text);
    let char_count = count_chars(&plain_text);
    let tags = extract_tags(&format!("{clean_title}\n{plain_text}"));
    let links = extract_wiki_links(&format!("{clean_title}\n{plain_text}"));
    let updated = if f.updated_at.is_empty() { now_iso() } else { f.updated_at.clone() };

    let existing: Option<i64> = conn
        .query_row("SELECT is_locked FROM notes WHERE id = ?1", params![clean_id], |r| r.get(0))
        .optional()?;

    match existing {
        Some(1) => return Ok(()),
        Some(_) => {
            conn.execute(
                "UPDATE notes
                 SET title = ?1, doc_type = ?2, content = ?3, plain_text = ?4, preview_text = ?5,
                     paper_style = ?6, is_pinned = ?7, word_count = ?8, char_count = ?9,
                     updated_at = ?10, deleted_at = ?11
                 WHERE id = ?12",
                params![
                    clean_title,
                    clean_dt,
                    f.content,
                    plain_text,
                    preview_text,
                    clean_paper,
                    if f.is_pinned { 1i64 } else { 0i64 },
                    word_count,
                    char_count,
                    updated,
                    f.deleted_at,
                    clean_id
                ],
            )?;
        }
        None => {
            conn.execute(
                "INSERT INTO notes (id, folder_id, title, doc_type, content, plain_text, preview_text,
                                    paper_style, is_pinned, is_locked, word_count, char_count,
                                    created_at, updated_at, deleted_at)
                 VALUES (?1, NULL, ?2, ?3, ?4, ?5, ?6, ?7, ?8, 0, ?9, ?10, ?11, ?11, ?12)",
                params![
                    clean_id,
                    clean_title,
                    clean_dt,
                    f.content,
                    plain_text,
                    preview_text,
                    clean_paper,
                    if f.is_pinned { 1i64 } else { 0i64 },
                    word_count,
                    char_count,
                    updated,
                    f.deleted_at
                ],
            )?;
        }
    }

    if f.deleted_at.is_none() {
        sync_note_metadata(conn, clean_id, &clean_title, &plain_text, &tags, &links)?;
    } else {
        conn.execute("DELETE FROM notes_fts WHERE note_id = ?1", params![clean_id])?;
    }
    resolve_all_links(conn)?;
    Ok(())
}

pub fn soft_delete_note(conn: &Connection, id: &str) -> AppResult<()> {
    let clean_id = validate_id(id)?;
    let ts = now_iso();
    let changed = conn.execute(
        "UPDATE notes SET deleted_at = ?1, is_pinned = 0, updated_at = ?1 WHERE id = ?2 AND deleted_at IS NULL",
        params![ts, clean_id],
    )?;
    if changed == 0 {
        return Err(AppError::NotFound);
    }
    conn.execute("DELETE FROM notes_fts WHERE note_id = ?1", params![clean_id])?;
    Ok(())
}

pub fn restore_note(conn: &Connection, id: &str) -> AppResult<NoteDetail> {
    let clean_id = validate_id(id)?;
    let ts = now_iso();
    let changed = conn.execute(
        "UPDATE notes SET deleted_at = NULL, updated_at = ?1 WHERE id = ?2 AND deleted_at IS NOT NULL",
        params![ts, clean_id],
    )?;
    if changed == 0 {
        return Err(AppError::NotFound);
    }
    let row: (String, String, String, i64) = conn.query_row(
        "SELECT title, doc_type, content, is_locked FROM notes WHERE id = ?1",
        params![clean_id],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
    )?;
    if row.3 == 0 {
        let plain = extract_plain_text(&row.1, &row.2);
        let tags = extract_tags(&format!("{}\n{}", row.0, plain));
        let links = extract_wiki_links(&format!("{}\n{}", row.0, plain));
        sync_note_metadata(conn, clean_id, &row.0, &plain, &tags, &links)?;
    }
    Ok(NoteDetail {
        id: clean_id.to_string(),
        folder_id: None,
        title: row.0,
        doc_type: row.1,
        content: if row.3 == 0 { row.2 } else { String::new() },
        preview_text: if row.3 == 0 { String::new() } else { "LOCKED".into() },
        paper_style: "dot".into(),
        is_pinned: false,
        is_locked: row.3 != 0,
        word_count: 0,
        char_count: 0,
        tags: Vec::new(),
        created_at: ts.clone(),
        updated_at: ts,
        deleted_at: None,
    })
}

pub fn delete_note_permanently(conn: &Connection, id: &str) -> AppResult<()> {
    let clean_id = validate_id(id)?;
    conn.execute("DELETE FROM notes_fts WHERE note_id = ?1", params![clean_id])?;
    let changed = conn.execute("DELETE FROM notes WHERE id = ?1", params![clean_id])?;
    if changed == 0 {
        return Err(AppError::NotFound);
    }
    Ok(())
}

pub fn empty_trash(conn: &Connection) -> AppResult<i64> {
    let mut stmt = conn.prepare("SELECT id FROM notes WHERE deleted_at IS NOT NULL")?;
    let ids: Vec<String> = stmt.query_map([], |r| r.get(0))?.collect::<Result<_, _>>()?;
    let count = ids.len() as i64;
    for id in ids {
        conn.execute("DELETE FROM notes_fts WHERE note_id = ?1", params![id])?;
        conn.execute("DELETE FROM notes WHERE id = ?1", params![id])?;
    }
    Ok(count)
}

pub fn get_or_create_daily_note(conn: &Connection, date_iso: &str) -> AppResult<NoteDetail> {
    let valid_date = validate_date_iso(date_iso)?;
    let daily_folder_id: String = match conn
        .query_row(
            "SELECT id FROM folders WHERE LOWER(name) = 'daily' AND deleted_at IS NULL LIMIT 1",
            [],
            |r| r.get(0),
        )
        .optional()?
    {
        Some(id) => id,
        None => create_folder(conn, "Daily", None, Some("inbox"))?.id,
    };

    if let Some(existing_id) = conn
        .query_row(
            "SELECT id FROM notes WHERE title = ?1 AND folder_id = ?2 AND deleted_at IS NULL LIMIT 1",
            params![valid_date, daily_folder_id],
            |r| r.get::<_, String>(0),
        )
        .optional()?
    {
        return get_note(conn, &existing_id);
    }

    let content = format!("# {valid_date}\n\n## Focus\n- [ ] \n\n## Notes\n\n#daily\n");
    create_note(
        conn,
        Some(&daily_folder_id),
        Some(&valid_date),
        Some("markdown"),
        Some(&content),
        Some("dot"),
    )
}

pub fn search_notes(conn: &Connection, filter: &SearchFilter) -> AppResult<Vec<NoteSummary>> {
    let include_trash = filter.include_trash.unwrap_or(false);
    let parsed = filter
        .query
        .as_deref()
        .map(parse_search_query)
        .unwrap_or_default();

    let mut effective_tag = filter.tag.clone().or(parsed.tag);
    let mut effective_doc_type = filter.doc_type.clone().or(parsed.doc_type);
    let mut pinned_only = filter.pinned_only.unwrap_or(false) || parsed.pinned_only;

    let mut sql = String::from(
        "SELECT n.id, n.folder_id, n.title, n.doc_type, n.preview_text, n.paper_style,
                n.is_pinned, n.is_locked, n.word_count, n.char_count,
                n.created_at, n.updated_at, n.deleted_at
         FROM notes n",
    );
    let mut clauses: Vec<String> = Vec::new();
    let mut args: Vec<SqlValue> = Vec::new();

    let fts_match = build_safe_fts_query(&parsed.terms);
    if let Some(match_expr) = fts_match {
        sql.push_str(" INNER JOIN notes_fts fts ON fts.note_id = n.id");
        args.push(SqlValue::Text(match_expr));
        clauses.push(format!("notes_fts MATCH ?{}", args.len()));
    }

    if include_trash {
        clauses.push("n.deleted_at IS NOT NULL".to_string());
    } else {
        clauses.push("n.deleted_at IS NULL".to_string());
    }

    // Apply Smart Folder rules if selected
    if let Some(ref sf_id) = filter.smart_folder_id {
        let clean_sf = validate_id(sf_id)?;
        let rules_json: String = conn
            .query_row(
                "SELECT rules_json FROM smart_folders WHERE id = ?1",
                params![clean_sf],
                |r| r.get(0),
            )
            .optional()?
            .ok_or(AppError::NotFound)?;
        let rules: SmartFolderRules = serde_json::from_str(&rules_json)
            .map_err(|_| AppError::Validation("Invalid smart folder rules.".into()))?;
        let mut sf_parts: Vec<String> = Vec::new();
        if let Some(ref dt) = rules.doc_type {
            let valid_dt = validate_doc_type(dt)?;
            args.push(SqlValue::Text(valid_dt.to_string()));
            sf_parts.push(format!("n.doc_type = ?{}", args.len()));
        }
        if let Some(ref tg) = rules.tag {
            let clean_t = tg.trim().trim_start_matches('#').to_lowercase();
            args.push(SqlValue::Text(clean_t));
            sf_parts.push(format!(
                "EXISTS (SELECT 1 FROM note_tags nt JOIN tags t ON t.id = nt.tag_id WHERE nt.note_id = n.id AND t.name = ?{})",
                args.len()
            ));
        }
        if let Some(pin) = rules.is_pinned {
            sf_parts.push(if pin { "n.is_pinned = 1" } else { "n.is_pinned = 0" }.to_string());
        }
        if let Some(lk) = rules.is_locked {
            sf_parts.push(if lk { "n.is_locked = 1" } else { "n.is_locked = 0" }.to_string());
        }
        if let Some(ref kind) = rules.has_attachment_kind {
            if matches!(kind.as_str(), "image" | "pdf" | "audio" | "sketch" | "file") {
                args.push(SqlValue::Text(kind.clone()));
                sf_parts.push(format!(
                    "EXISTS (SELECT 1 FROM attachments a WHERE a.note_id = n.id AND a.kind = ?{})",
                    args.len()
                ));
            }
        }
        if let Some(days) = rules.updated_within_days {
            if days > 0 && days <= 3650 {
                let cutoff = (chrono::Utc::now() - chrono::Duration::days(days)).to_rfc3339();
                args.push(SqlValue::Text(cutoff));
                sf_parts.push(format!("n.updated_at >= ?{}", args.len()));
            }
        }
        if !sf_parts.is_empty() {
            let joiner = if rules.match_mode == "any" { " OR " } else { " AND " };
            clauses.push(format!("({})", sf_parts.join(joiner)));
        }
        // Clear duplicates
        effective_tag = filter.tag.clone();
        effective_doc_type = filter.doc_type.clone();
        pinned_only = filter.pinned_only.unwrap_or(false);
    }

    if let Some(ref fid) = filter.folder_id {
        if !fid.is_empty() {
            let clean_fid = validate_id(fid)?;
            args.push(SqlValue::Text(clean_fid.to_string()));
            clauses.push(format!("n.folder_id = ?{}", args.len()));
        }
    }

    if let Some(ref tag) = effective_tag {
        let clean_tag = tag.trim().trim_start_matches('#').to_lowercase();
        if !clean_tag.is_empty() {
            args.push(SqlValue::Text(clean_tag.clone()));
            let exact_idx = args.len();
            args.push(SqlValue::Text(format!("{clean_tag}/%")));
            let prefix_idx = args.len();
            clauses.push(format!(
                "EXISTS (SELECT 1 FROM note_tags nt JOIN tags t ON t.id = nt.tag_id
                         WHERE nt.note_id = n.id AND (t.name = ?{exact_idx} OR t.name LIKE ?{prefix_idx}))"
            ));
        }
    }

    if let Some(ref dt) = effective_doc_type {
        let clean_dt = validate_doc_type(dt)?;
        args.push(SqlValue::Text(clean_dt.to_string()));
        clauses.push(format!("n.doc_type = ?{}", args.len()));
    }

    if pinned_only {
        clauses.push("n.is_pinned = 1".to_string());
    }

    if !clauses.is_empty() {
        sql.push_str(" WHERE ");
        sql.push_str(&clauses.join(" AND "));
    }

    let order_clause = match filter.sort_by.as_deref() {
        Some("created") => "n.is_pinned DESC, n.created_at DESC",
        Some("title") => "n.is_pinned DESC, LOWER(n.title) ASC",
        _ => "n.is_pinned DESC, n.updated_at DESC",
    };
    sql.push_str(" ORDER BY ");
    sql.push_str(order_clause);
    sql.push_str(" LIMIT 500");

    let mut stmt = conn.prepare(&sql)?;
    let rows = stmt.query_map(rusqlite::params_from_iter(args.iter()), |r| {
        Ok(NoteSummary {
            id: r.get(0)?,
            folder_id: r.get(1)?,
            title: r.get(2)?,
            doc_type: r.get(3)?,
            preview_text: r.get(4)?,
            paper_style: r.get(5)?,
            is_pinned: r.get::<_, i64>(6)? != 0,
            is_locked: r.get::<_, i64>(7)? != 0,
            word_count: r.get(8)?,
            char_count: r.get(9)?,
            tags: Vec::new(),
            created_at: r.get(10)?,
            updated_at: r.get(11)?,
            deleted_at: r.get(12)?,
        })
    })?;

    let mut summaries: Vec<NoteSummary> = rows.collect::<Result<_, _>>()?;
    for note in &mut summaries {
        if !note.is_locked {
            note.tags = fetch_note_tags(conn, &note.id)?;
        }
    }
    Ok(summaries)
}

pub fn list_tags(conn: &Connection) -> AppResult<Vec<TagCount>> {
    let mut stmt = conn.prepare(
        "SELECT t.name, COUNT(DISTINCT n.id) AS cnt
         FROM tags t
         JOIN note_tags nt ON nt.tag_id = t.id
         JOIN notes n ON n.id = nt.note_id
         WHERE n.deleted_at IS NULL AND n.is_locked = 0
         GROUP BY t.name
         ORDER BY LOWER(t.name) ASC",
    )?;
    let rows = stmt.query_map([], |r| {
        Ok(TagCount {
            name: r.get(0)?,
            count: r.get(1)?,
        })
    })?;
    Ok(rows.collect::<Result<_, _>>()?)
}

pub fn list_smart_folders(conn: &Connection) -> AppResult<Vec<SmartFolder>> {
    let mut stmt = conn.prepare(
        "SELECT id, name, icon, rules_json, sort_order, created_at, updated_at
         FROM smart_folders ORDER BY sort_order ASC, LOWER(name) ASC",
    )?;
    let rows = stmt.query_map([], |r| {
        Ok(SmartFolder {
            id: r.get(0)?,
            name: r.get(1)?,
            icon: r.get(2)?,
            rules_json: r.get(3)?,
            sort_order: r.get(4)?,
            created_at: r.get(5)?,
            updated_at: r.get(6)?,
        })
    })?;
    Ok(rows.collect::<Result<_, _>>()?)
}

pub fn create_smart_folder(
    conn: &Connection,
    name: &str,
    icon: Option<&str>,
    rules_json: &str,
) -> AppResult<SmartFolder> {
    let clean_name = validate_folder_name(name)?;
    let clean_icon = validate_icon(icon.unwrap_or("star"))?;
    let _parsed: SmartFolderRules = serde_json::from_str(rules_json)
        .map_err(|_| AppError::Validation("Invalid smart folder rule definition.".into()))?;
    let id = new_id();
    let now = now_iso();
    let next_order: i64 = conn.query_row(
        "SELECT COALESCE(MAX(sort_order), -1) + 1 FROM smart_folders",
        [],
        |r| r.get(0),
    )?;
    conn.execute(
        "INSERT INTO smart_folders (id, name, icon, rules_json, sort_order, created_at, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?6)",
        params![id, clean_name, clean_icon, rules_json, next_order, now],
    )?;
    Ok(SmartFolder {
        id,
        name: clean_name,
        icon: clean_icon,
        rules_json: rules_json.to_string(),
        sort_order: next_order,
        created_at: now.clone(),
        updated_at: now,
    })
}

pub fn delete_smart_folder(conn: &Connection, id: &str) -> AppResult<()> {
    let clean_id = validate_id(id)?;
    let changed = conn.execute("DELETE FROM smart_folders WHERE id = ?1", params![clean_id])?;
    if changed == 0 {
        return Err(AppError::NotFound);
    }
    Ok(())
}

pub fn list_templates(conn: &Connection) -> AppResult<Vec<TemplateItem>> {
    let mut stmt = conn.prepare(
        "SELECT id, name, doc_type, paper_style, content, created_at
         FROM templates ORDER BY LOWER(name) ASC",
    )?;
    let rows = stmt.query_map([], |r| {
        Ok(TemplateItem {
            id: r.get(0)?,
            name: r.get(1)?,
            doc_type: r.get(2)?,
            paper_style: r.get(3)?,
            content: r.get(4)?,
            created_at: r.get(5)?,
        })
    })?;
    Ok(rows.collect::<Result<_, _>>()?)
}

pub fn create_template(
    conn: &Connection,
    name: &str,
    doc_type: &str,
    paper_style: &str,
    content: &str,
) -> AppResult<TemplateItem> {
    let clean_name = validate_folder_name(name)?;
    let clean_dt = validate_doc_type(doc_type)?;
    let clean_paper = validate_paper_style(paper_style)?;
    validate_note_content(content)?;
    let id = new_id();
    let now = now_iso();
    conn.execute(
        "INSERT INTO templates (id, name, doc_type, paper_style, content, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        params![id, clean_name, clean_dt, clean_paper, content, now],
    )?;
    Ok(TemplateItem {
        id,
        name: clean_name,
        doc_type: clean_dt.to_string(),
        paper_style: clean_paper.to_string(),
        content: content.to_string(),
        created_at: now,
    })
}

pub fn delete_template(conn: &Connection, id: &str) -> AppResult<()> {
    let clean_id = validate_id(id)?;
    conn.execute("DELETE FROM templates WHERE id = ?1", params![clean_id])?;
    Ok(())
}

pub fn get_graph_data(conn: &Connection) -> AppResult<GraphData> {
    let mut e_stmt = conn.prepare(
        "SELECT l.source_note_id, l.target_note_id
         FROM note_links l
         JOIN notes ns ON ns.id = l.source_note_id AND ns.deleted_at IS NULL AND ns.is_locked = 0
         JOIN notes nt ON nt.id = l.target_note_id AND nt.deleted_at IS NULL AND nt.is_locked = 0
         WHERE l.source_note_id != l.target_note_id",
    )?;
    let edges: Vec<GraphEdge> = e_stmt
        .query_map([], |r| {
            Ok(GraphEdge {
                source: r.get(0)?,
                target: r.get(1)?,
            })
        })?
        .collect::<Result<_, _>>()?;

    let mut link_counts: HashMap<String, i64> = HashMap::new();
    for e in &edges {
        *link_counts.entry(e.source.clone()).or_insert(0) += 1;
        *link_counts.entry(e.target.clone()).or_insert(0) += 1;
    }

    let mut n_stmt = conn.prepare(
        "SELECT id, title, doc_type, is_pinned FROM notes WHERE deleted_at IS NULL AND is_locked = 0 LIMIT 250",
    )?;
    let nodes: Vec<GraphNode> = n_stmt
        .query_map([], |r| {
            let id: String = r.get(0)?;
            let count = link_counts.get(&id).copied().unwrap_or(0);
            Ok(GraphNode {
                id,
                title: r.get(1)?,
                doc_type: r.get(2)?,
                is_pinned: r.get::<_, i64>(3)? != 0,
                link_count: count,
            })
        })?
        .collect::<Result<_, _>>()?;

    Ok(GraphData { nodes, edges })
}

pub fn get_backlinks(conn: &Connection, note_id: &str) -> AppResult<BacklinksResult> {
    let clean_id = validate_id(note_id)?;
    let mut in_stmt = conn.prepare(
        "SELECT DISTINCT n.id, n.title, n.doc_type, n.preview_text
         FROM note_links l
         JOIN notes n ON n.id = l.source_note_id
         WHERE l.target_note_id = ?1 AND l.source_note_id != ?1 AND n.deleted_at IS NULL AND n.is_locked = 0
         ORDER BY LOWER(n.title) ASC",
    )?;
    let incoming = in_stmt
        .query_map(params![clean_id], |r| {
            Ok(NoteLinkInfo {
                note_id: Some(r.get(0)?),
                title: r.get(1)?,
                doc_type: Some(r.get(2)?),
                preview_text: Some(r.get(3)?),
            })
        })?
        .collect::<Result<_, _>>()?;

    let mut out_stmt = conn.prepare(
        "SELECT l.target_note_id, l.target_title, n.doc_type, n.preview_text
         FROM note_links l
         LEFT JOIN notes n ON n.id = l.target_note_id AND n.deleted_at IS NULL AND n.is_locked = 0
         WHERE l.source_note_id = ?1
         ORDER BY LOWER(l.target_title) ASC",
    )?;
    let outgoing = out_stmt
        .query_map(params![clean_id], |r| {
            let tid: Option<String> = r.get(0)?;
            let doc_type: Option<String> = r.get(2)?;
            let preview_text: Option<String> = r.get(3)?;
            Ok(NoteLinkInfo {
                note_id: if doc_type.is_some() { tid } else { None },
                title: r.get(1)?,
                doc_type,
                preview_text,
            })
        })?
        .collect::<Result<_, _>>()?;

    Ok(BacklinksResult { incoming, outgoing })
}

pub fn get_workspace_counts(conn: &Connection) -> AppResult<WorkspaceCounts> {
    let all_notes: i64 =
        conn.query_row("SELECT COUNT(*) FROM notes WHERE deleted_at IS NULL", [], |r| r.get(0))?;
    let pinned: i64 = conn.query_row(
        "SELECT COUNT(*) FROM notes WHERE deleted_at IS NULL AND is_pinned = 1",
        [],
        |r| r.get(0),
    )?;
    let locked: i64 = conn.query_row(
        "SELECT COUNT(*) FROM notes WHERE deleted_at IS NULL AND is_locked = 1",
        [],
        |r| r.get(0),
    )?;
    let trash: i64 =
        conn.query_row("SELECT COUNT(*) FROM notes WHERE deleted_at IS NOT NULL", [], |r| r.get(0))?;
    let attachments: i64 = conn.query_row(
        "SELECT COUNT(*) FROM attachments a JOIN notes n ON n.id = a.note_id WHERE n.deleted_at IS NULL AND n.is_locked = 0",
        [],
        |r| r.get(0),
    )?;
    Ok(WorkspaceCounts {
        all_notes,
        pinned,
        locked,
        trash,
        attachments,
    })
}

fn create_snapshot_internal(
    conn: &Connection,
    note_id: &str,
    title: &str,
    doc_type: &str,
    content: &str,
    reason: &str,
) -> AppResult<NoteSnapshot> {
    let id = new_id();
    let ts = now_iso();
    conn.execute(
        "INSERT INTO note_snapshots (id, note_id, title, doc_type, content, reason, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        params![id, note_id, title, doc_type, content, reason, ts],
    )?;

    conn.execute(
        "DELETE FROM note_snapshots
         WHERE note_id = ?1 AND id NOT IN (
             SELECT id FROM note_snapshots WHERE note_id = ?1 ORDER BY created_at DESC LIMIT ?2
         )",
        params![note_id, MAX_AUTO_SNAPSHOTS_PER_NOTE],
    )?;

    Ok(NoteSnapshot {
        id,
        note_id: note_id.to_string(),
        title: title.to_string(),
        doc_type: doc_type.to_string(),
        content: content.to_string(),
        reason: reason.to_string(),
        created_at: ts,
    })
}

pub fn create_snapshot(conn: &Connection, note_id: &str, reason: Option<&str>) -> AppResult<NoteSnapshot> {
    let note = get_note(conn, note_id)?;
    let safe_reason: String = reason.unwrap_or("manual").chars().take(48).collect();
    create_snapshot_internal(
        conn,
        &note.id,
        &note.title,
        &note.doc_type,
        &note.content,
        &safe_reason,
    )
}

pub fn list_snapshots(conn: &Connection, note_id: &str) -> AppResult<Vec<NoteSnapshot>> {
    let clean_id = validate_id(note_id)?;
    let mut stmt = conn.prepare(
        "SELECT id, note_id, title, doc_type, content, reason, created_at
         FROM note_snapshots WHERE note_id = ?1 ORDER BY created_at DESC LIMIT 30",
    )?;
    let rows = stmt.query_map(params![clean_id], |r| {
        Ok(NoteSnapshot {
            id: r.get(0)?,
            note_id: r.get(1)?,
            title: r.get(2)?,
            doc_type: r.get(3)?,
            content: r.get(4)?,
            reason: r.get(5)?,
            created_at: r.get(6)?,
        })
    })?;
    Ok(rows.collect::<Result<_, _>>()?)
}

pub fn restore_snapshot(conn: &Connection, snapshot_id: &str) -> AppResult<NoteDetail> {
    let clean_snap = validate_id(snapshot_id)?;
    let snap: NoteSnapshot = conn
        .query_row(
            "SELECT id, note_id, title, doc_type, content, reason, created_at
             FROM note_snapshots WHERE id = ?1",
            params![clean_snap],
            |r| {
                Ok(NoteSnapshot {
                    id: r.get(0)?,
                    note_id: r.get(1)?,
                    title: r.get(2)?,
                    doc_type: r.get(3)?,
                    content: r.get(4)?,
                    reason: r.get(5)?,
                    created_at: r.get(6)?,
                })
            },
        )
        .optional()?
        .ok_or(AppError::NotFound)?;

    update_note(
        conn,
        UpdateNoteInput {
            id: snap.note_id,
            title: Some(snap.title),
            content: Some(snap.content),
            doc_type: Some(snap.doc_type),
            create_snapshot_reason: Some("before_restore".into()),
            ..Default::default()
        },
    )
}

pub fn get_settings(conn: &Connection) -> AppResult<HashMap<String, String>> {
    let mut map = default_settings();
    let mut stmt = conn.prepare("SELECT key, value FROM settings")?;
    let rows = stmt.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?;
    for row in rows {
        let (k, v) = row?;
        map.insert(k, v);
    }
    Ok(map)
}

pub fn update_setting(conn: &Connection, key: &str, value: &str) -> AppResult<HashMap<String, String>> {
    let (clean_key, clean_val) = validate_setting(key, value)?;
    conn.execute(
        "INSERT INTO settings (key, value) VALUES (?1, ?2)
         ON CONFLICT(key) DO UPDATE SET value = excluded.value",
        params![clean_key, clean_val],
    )?;
    get_settings(conn)
}

fn fetch_note_tags(conn: &Connection, note_id: &str) -> AppResult<Vec<String>> {
    let mut stmt = conn.prepare(
        "SELECT t.name FROM tags t
         JOIN note_tags nt ON nt.tag_id = t.id
         WHERE nt.note_id = ?1
         ORDER BY LOWER(t.name) ASC",
    )?;
    let tags = stmt
        .query_map(params![note_id], |r| r.get(0))?
        .collect::<Result<_, _>>()?;
    Ok(tags)
}

fn sync_note_metadata(
    conn: &Connection,
    note_id: &str,
    title: &str,
    plain_text: &str,
    tags: &[String],
    links: &[String],
) -> AppResult<()> {
    conn.execute("DELETE FROM note_tags WHERE note_id = ?1", params![note_id])?;
    for tag in tags {
        let tag_id: String = match conn
            .query_row("SELECT id FROM tags WHERE name = ?1", params![tag], |r| r.get(0))
            .optional()?
        {
            Some(id) => id,
            None => {
                let id = new_id();
                conn.execute("INSERT INTO tags (id, name) VALUES (?1, ?2)", params![id, tag])?;
                id
            }
        };
        conn.execute(
            "INSERT OR IGNORE INTO note_tags (note_id, tag_id) VALUES (?1, ?2)",
            params![note_id, tag_id],
        )?;
    }
    conn.execute(
        "DELETE FROM tags WHERE id NOT IN (SELECT DISTINCT tag_id FROM note_tags)",
        [],
    )?;

    conn.execute("DELETE FROM note_links WHERE source_note_id = ?1", params![note_id])?;
    for link_title in links {
        let target_id: Option<String> = conn
            .query_row(
                "SELECT id FROM notes WHERE LOWER(title) = LOWER(?1) AND deleted_at IS NULL AND is_locked = 0 LIMIT 1",
                params![link_title],
                |r| r.get(0),
            )
            .optional()?;
        conn.execute(
            "INSERT OR IGNORE INTO note_links (source_note_id, target_title, target_note_id)
             VALUES (?1, ?2, ?3)",
            params![note_id, link_title, target_id],
        )?;
    }

    let tags_str = tags.join(" ");
    conn.execute("DELETE FROM notes_fts WHERE note_id = ?1", params![note_id])?;
    conn.execute(
        "INSERT INTO notes_fts (note_id, title, plain_text, tags) VALUES (?1, ?2, ?3, ?4)",
        params![note_id, title, plain_text, tags_str],
    )?;

    Ok(())
}

fn resolve_all_links(conn: &Connection) -> AppResult<()> {
    conn.execute(
        "UPDATE note_links
         SET target_note_id = (
             SELECT n.id FROM notes n
             WHERE LOWER(n.title) = LOWER(note_links.target_title)
               AND n.deleted_at IS NULL AND n.is_locked = 0
             LIMIT 1
         )",
        [],
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::crypto::setup_vault;
    use crate::db::configure_and_migrate;

    fn mem_db() -> Connection {
        let conn = Connection::open_in_memory().unwrap();
        configure_and_migrate(&conn).unwrap();
        conn
    }

    #[test]
    fn seeds_starter_notes_smart_folders_templates_and_graph() {
        let conn = mem_db();
        seed_if_empty(&conn).unwrap();
        assert_eq!(search_notes(&conn, &SearchFilter::default()).unwrap().len(), 3);
        assert_eq!(list_smart_folders(&conn).unwrap().len(), 4);
        assert_eq!(list_templates(&conn).unwrap().len(), 4);

        let graph = get_graph_data(&conn).unwrap();
        assert_eq!(graph.nodes.len(), 3);
        assert_eq!(graph.edges.len(), 4);
    }

    #[test]
    fn locked_notes_are_scrubbed_from_fts_and_require_vault_key() {
        let conn = mem_db();
        let key = setup_vault(&conn, "vault-secret-123").unwrap();
        let note = create_note(&conn, None, Some("Private"), Some("markdown"), Some("ultra-secret-keyword"), None).unwrap();

        let _locked = lock_note(&conn, &note.id, &key).unwrap();

        // FTS search MUST NOT find locked note
        let hits = search_notes(
            &conn,
            &SearchFilter {
                query: Some("ultra-secret-keyword".into()),
                ..Default::default()
            },
        )
        .unwrap();
        assert!(hits.is_empty());

        // Reading without vault key returns VaultLocked
        assert!(matches!(get_note_with_key(&conn, &note.id, None), Err(AppError::VaultLocked)));

        // Reading with vault key decrypts properly
        let dec = get_note_with_key(&conn, &note.id, Some(&key)).unwrap();
        assert_eq!(dec.content, "ultra-secret-keyword");

        // Permanently unlocking restores FTS searchability
        unlock_note_permanently(&conn, &note.id, &key).unwrap();
        let hits2 = search_notes(
            &conn,
            &SearchFilter {
                query: Some("ultra-secret-keyword".into()),
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(hits2.len(), 1);
    }

    #[test]
    fn smart_folder_filters_work() {
        let conn = mem_db();
        seed_if_empty(&conn).unwrap();
        let sfs = list_smart_folders(&conn).unwrap();
        let tex_sf = sfs.iter().find(|s| s.name == "LaTeX Papers").unwrap();
        let res = search_notes(
            &conn,
            &SearchFilter {
                smart_folder_id: Some(tex_sf.id.clone()),
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(res.len(), 1);
        assert_eq!(res[0].doc_type, "latex");
    }

    #[test]
    fn fts5_search_handles_injection_and_special_chars() {
        let conn = mem_db();
        seed_if_empty(&conn).unwrap();
        for malicious in ["' OR 1=1 --", "\" OR * NEAR/0", "title:secret", "(((unbalanced"] {
            assert!(search_notes(
                &conn,
                &SearchFilter {
                    query: Some(malicious.into()),
                    ..Default::default()
                }
            )
            .is_ok());
        }
    }

    #[test]
    fn prevents_folder_cycles() {
        let conn = mem_db();
        let a = create_folder(&conn, "A", None, None).unwrap();
        let b = create_folder(&conn, "B", Some(&a.id), None).unwrap();
        assert!(move_folder(&conn, &a.id, Some(&b.id)).is_err());
    }

    #[test]
    fn public_error_never_leaks_sql_or_paths() {
        let err = AppError::Database(rusqlite::Error::InvalidPath("/Users/secret/path.db".into()));
        let public = err.to_public();
        assert!(!public.message.contains("secret"));
        assert_eq!(public.code, "DATABASE_ERROR");
    }
}
