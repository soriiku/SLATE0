import { invoke } from '@tauri-apps/api/core';
import type {
  AppSettings,
  AttachmentKind,
  AttachmentRecord,
  BacklinksResult,
  DocType,
  Folder,
  GraphData,
  ImportReport,
  NoteDetail,
  NoteSnapshot,
  NoteSummary,
  PaperStyle,
  SearchFilter,
  SmartFolder,
  SyncRunReport,
  SyncStatus,
  TagCount,
  TemplateItem,
  UpdateNoteInput,
  VaultStatus,
  WorkspaceCounts,
} from './types';

function isTauri(): boolean {
  return typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;
}

function makeUlid(): string {
  const alphabet = '0123456789ABCDEFGHJKMNPQRSTVWXYZ';
  let out = '';
  for (let i = 0; i < 26; i++) {
    out += alphabet[Math.floor(Math.random() * alphabet.length)];
  }
  return out;
}

// Lightweight in-memory fallback (used ONLY outside Tauri, e.g., vitest/browser preview)
const memFolders: Folder[] = [
  {
    id: '01J00000000000000000000001',
    parent_id: null,
    name: 'System',
    icon: 'layers',
    sort_order: 0,
    note_count: 1,
    created_at: new Date().toISOString(),
    updated_at: new Date().toISOString(),
  },
];

const memNotes: NoteDetail[] = [
  {
    id: '01J00000000000000000000101',
    folder_id: '01J00000000000000000000001',
    title: 'SLATE(0) Preview Mode',
    doc_type: 'markdown',
    content: '# SLATE(0)\n\nRunning browser preview fallback. Native builds use SQLite FTS5, Argon2id Vault, and yrs CRDT sync in Rust. #preview\n',
    preview_text: 'SLATE(0) Running browser preview fallback.',
    paper_style: 'dot',
    is_pinned: true,
    is_locked: false,
    word_count: 18,
    char_count: 120,
    tags: ['preview'],
    created_at: new Date().toISOString(),
    updated_at: new Date().toISOString(),
    deleted_at: null,
  },
];

const memSmartFolders: SmartFolder[] = [];
const memTemplates: TemplateItem[] = [];
const memSnapshots: NoteSnapshot[] = [];
const memAttachments: Array<AttachmentRecord & { blob: string }> = [];
const memSettings: AppSettings = {
  theme: 'oled-pure',
  mode: 'dark',
  hardware: 'exposed',
  default_doc_type: 'rich',
  default_paper_style: 'dot',
  mobile_view: 'list',
  desktop_view: 'list',
  sort_by: 'updated',
  auto_sort_checklists: 'true',
  mono_highlights: 'false',
  vault_auto_lock_mins: '5',
  gdrive_client_id: '',
  sync_folder_path: '',
  show_daily_note: 'false',
  show_smart_folders: 'false',
  show_tags: 'false',
  show_attachments: 'false',
  show_graph: 'false',
  show_vault: 'false',
};

function extractTagsSimple(text: string): string[] {
  const m = text.matchAll(/(?:^|[\s(,;\[])#([a-zA-Z][a-zA-Z0-9_/-]{0,63})/g);
  return Array.from(new Set(Array.from(m, (x) => x[1].toLowerCase()))).sort();
}

export const api = {
  async listFolders(): Promise<Folder[]> {
    if (isTauri()) return invoke('list_folders');
    return memFolders.map((f) => ({
      ...f,
      note_count: memNotes.filter((n) => !n.deleted_at && n.folder_id === f.id).length,
    }));
  },

  async createFolder(name: string, parent_id?: string | null, icon?: string): Promise<Folder> {
    if (isTauri()) return invoke('create_folder', { name, parentId: parent_id ?? null, icon: icon ?? null });
    const f: Folder = {
      id: makeUlid(),
      parent_id: parent_id ?? null,
      name: name.trim(),
      icon: icon ?? 'folder',
      sort_order: memFolders.length,
      note_count: 0,
      created_at: new Date().toISOString(),
      updated_at: new Date().toISOString(),
    };
    memFolders.push(f);
    return f;
  },

  async renameFolder(id: string, name: string): Promise<Folder> {
    if (isTauri()) return invoke('rename_folder', { id, name });
    const f = memFolders.find((x) => x.id === id);
    if (!f) throw new Error('Folder not found');
    f.name = name.trim();
    return { ...f };
  },

  async deleteFolder(id: string): Promise<void> {
    if (isTauri()) return invoke('delete_folder', { id });
    const idx = memFolders.findIndex((x) => x.id === id);
    if (idx >= 0) memFolders.splice(idx, 1);
  },

  async searchNotes(filter: SearchFilter): Promise<NoteSummary[]> {
    if (isTauri()) return invoke('search_notes', { filter });
    const incTrash = !!filter.include_trash;
    const q = (filter.query ?? '').toLowerCase().trim();
    return memNotes
      .filter((n) => (incTrash ? !!n.deleted_at : !n.deleted_at))
      .filter((n) => (!filter.folder_id ? true : n.folder_id === filter.folder_id))
      .filter((n) => (!filter.tag ? true : n.tags.includes(filter.tag.toLowerCase())))
      .filter((n) => (!filter.doc_type ? true : n.doc_type === filter.doc_type))
      .filter((n) => (!filter.pinned_only ? true : n.is_pinned))
      .filter((n) => (!q ? true : n.title.toLowerCase().includes(q) || n.content.toLowerCase().includes(q)))
      .map(({ content: _c, ...rest }) => rest);
  },

  async getNote(id: string): Promise<NoteDetail> {
    if (isTauri()) return invoke('get_note', { id });
    const n = memNotes.find((x) => x.id === id);
    if (!n) throw new Error('Note not found');
    return { ...n };
  },

  async createNote(params: {
    folder_id?: string | null;
    title?: string;
    doc_type?: DocType;
    content?: string;
    paper_style?: PaperStyle;
  }): Promise<NoteDetail> {
    if (isTauri()) {
      return invoke('create_note', {
        folderId: params.folder_id ?? null,
        title: params.title ?? null,
        docType: params.doc_type ?? null,
        content: params.content ?? null,
        paperStyle: params.paper_style ?? null,
      });
    }
    const now = new Date().toISOString();
    const dt = params.doc_type ?? 'rich';
    const content = params.content ?? (dt === 'rich' ? '{"type":"doc","content":[{"type":"paragraph"}]}' : '');
    const n: NoteDetail = {
      id: makeUlid(),
      folder_id: params.folder_id ?? null,
      title: params.title ?? '',
      doc_type: dt,
      content,
      preview_text: '',
      paper_style: params.paper_style ?? 'dot',
      is_pinned: false,
      is_locked: false,
      word_count: 0,
      char_count: 0,
      tags: extractTagsSimple(content),
      created_at: now,
      updated_at: now,
      deleted_at: null,
    };
    memNotes.unshift(n);
    return { ...n };
  },

  async updateNote(input: UpdateNoteInput): Promise<NoteDetail> {
    if (isTauri()) return invoke('update_note', { input });
    const n = memNotes.find((x) => x.id === input.id);
    if (!n) throw new Error('Note not found');
    if (input.title !== undefined) n.title = input.title;
    if (input.content !== undefined) n.content = input.content;
    if (input.doc_type !== undefined) n.doc_type = input.doc_type;
    if (input.paper_style !== undefined) n.paper_style = input.paper_style;
    if (input.folder_id !== undefined) n.folder_id = input.folder_id;
    if (input.is_pinned !== undefined) n.is_pinned = input.is_pinned;
    n.tags = extractTagsSimple(`${n.title}\n${n.content}`);
    n.updated_at = new Date().toISOString();
    return { ...n };
  },

  async softDeleteNote(id: string): Promise<void> {
    if (isTauri()) return invoke('soft_delete_note', { id });
    const n = memNotes.find((x) => x.id === id);
    if (n) n.deleted_at = new Date().toISOString();
  },

  async restoreNote(id: string): Promise<NoteDetail> {
    if (isTauri()) return invoke('restore_note', { id });
    const n = memNotes.find((x) => x.id === id);
    if (!n) throw new Error('Note not found');
    n.deleted_at = null;
    return { ...n };
  },

  async deleteNotePermanently(id: string): Promise<void> {
    if (isTauri()) return invoke('delete_note_permanently', { id });
    const idx = memNotes.findIndex((x) => x.id === id);
    if (idx >= 0) memNotes.splice(idx, 1);
  },

  async emptyTrash(): Promise<number> {
    if (isTauri()) return invoke('empty_trash');
    return 0;
  },

  async getOrCreateDailyNote(date_iso: string): Promise<NoteDetail> {
    if (isTauri()) return invoke('get_or_create_daily_note', { dateIso: date_iso });
    const existing = memNotes.find((n) => !n.deleted_at && n.title === date_iso);
    if (existing) return { ...existing };
    return this.createNote({ title: date_iso, doc_type: 'markdown', content: `# ${date_iso}\n\n#daily\n` });
  },

  async listTags(): Promise<TagCount[]> {
    if (isTauri()) return invoke('list_tags');
    return [];
  },

  async listSmartFolders(): Promise<SmartFolder[]> {
    if (isTauri()) return invoke('list_smart_folders');
    return [...memSmartFolders];
  },

  async createSmartFolder(name: string, icon: string, rules_json: string): Promise<SmartFolder> {
    if (isTauri()) return invoke('create_smart_folder', { name, icon, rulesJson: rules_json });
    const sf: SmartFolder = {
      id: makeUlid(),
      name,
      icon,
      rules_json,
      sort_order: memSmartFolders.length,
      created_at: new Date().toISOString(),
      updated_at: new Date().toISOString(),
    };
    memSmartFolders.push(sf);
    return sf;
  },

  async deleteSmartFolder(id: string): Promise<void> {
    if (isTauri()) return invoke('delete_smart_folder', { id });
  },

  async listTemplates(): Promise<TemplateItem[]> {
    if (isTauri()) return invoke('list_templates');
    return [...memTemplates];
  },

  async createTemplate(name: string, doc_type: DocType, paper_style: PaperStyle, content: string): Promise<TemplateItem> {
    if (isTauri()) return invoke('create_template', { name, docType: doc_type, paperStyle: paper_style, content });
    const t: TemplateItem = { id: makeUlid(), name, doc_type, paper_style, content, created_at: new Date().toISOString() };
    memTemplates.push(t);
    return t;
  },

  async deleteTemplate(id: string): Promise<void> {
    if (isTauri()) return invoke('delete_template', { id });
  },

  async getBacklinks(note_id: string): Promise<BacklinksResult> {
    if (isTauri()) return invoke('get_backlinks', { noteId: note_id });
    return { incoming: [], outgoing: [] };
  },

  async getGraphData(): Promise<GraphData> {
    if (isTauri()) return invoke('get_graph_data');
    return { nodes: memNotes.map((n) => ({ id: n.id, title: n.title, doc_type: n.doc_type, is_pinned: n.is_pinned, link_count: 0 })), edges: [] };
  },

  async getWorkspaceCounts(): Promise<WorkspaceCounts> {
    if (isTauri()) return invoke('get_workspace_counts');
    return {
      all_notes: memNotes.filter((n) => !n.deleted_at).length,
      pinned: memNotes.filter((n) => !n.deleted_at && n.is_pinned).length,
      locked: memNotes.filter((n) => !n.deleted_at && n.is_locked).length,
      trash: memNotes.filter((n) => !!n.deleted_at).length,
      attachments: memAttachments.length,
    };
  },

  async createSnapshot(note_id: string, reason = 'manual'): Promise<NoteSnapshot> {
    if (isTauri()) return invoke('create_snapshot', { noteId: note_id, reason });
    const s: NoteSnapshot = { id: makeUlid(), note_id, title: '', doc_type: 'rich', content: '', reason, created_at: new Date().toISOString() };
    memSnapshots.push(s);
    return s;
  },

  async listSnapshots(note_id: string): Promise<NoteSnapshot[]> {
    if (isTauri()) return invoke('list_snapshots', { noteId: note_id });
    return memSnapshots.filter((s) => s.note_id === note_id);
  },

  async restoreSnapshot(snapshot_id: string): Promise<NoteDetail> {
    if (isTauri()) return invoke('restore_snapshot', { snapshotId: snapshot_id });
    throw new Error('Not available');
  },

  async getSettings(): Promise<AppSettings> {
    if (isTauri()) {
      const raw = (await invoke('get_settings')) as Partial<AppSettings>;
      return { ...memSettings, ...raw };
    }
    return { ...memSettings };
  },

  async updateSetting<K extends keyof AppSettings>(key: K, value: AppSettings[K]): Promise<AppSettings> {
    if (isTauri()) {
      const raw = (await invoke('update_setting', { key, value })) as Partial<AppSettings>;
      return { ...memSettings, ...raw };
    }
    memSettings[key] = value;
    return { ...memSettings };
  },

  // Vault
  async getVaultStatus(): Promise<VaultStatus> {
    if (isTauri()) return invoke('get_vault_status');
    return { configured: false, unlocked: false, failed_attempts: 0, locked_until: null, retry_after_secs: 0 };
  },

  async setupVault(passphrase: string): Promise<VaultStatus> {
    if (isTauri()) return invoke('setup_vault', { passphrase });
    return { configured: true, unlocked: true, failed_attempts: 0, locked_until: null, retry_after_secs: 0 };
  },

  async unlockVault(passphrase: string): Promise<VaultStatus> {
    if (isTauri()) return invoke('unlock_vault', { passphrase });
    return { configured: true, unlocked: true, failed_attempts: 0, locked_until: null, retry_after_secs: 0 };
  },

  async lockVault(): Promise<VaultStatus> {
    if (isTauri()) return invoke('lock_vault');
    return { configured: true, unlocked: false, failed_attempts: 0, locked_until: null, retry_after_secs: 0 };
  },

  async lockNote(id: string): Promise<NoteDetail> {
    if (isTauri()) return invoke('lock_note', { id });
    return this.getNote(id);
  },

  async unlockNotePermanently(id: string): Promise<NoteDetail> {
    if (isTauri()) return invoke('unlock_note_permanently', { id });
    return this.getNote(id);
  },

  // Attachments
  async saveAttachment(input: {
    note_id: string;
    filename: string;
    kind: AttachmentKind;
    data_base64: string;
    display_mode?: 'pill' | 'inline';
    ocr_text?: string;
    transcript_json?: string;
  }): Promise<AttachmentRecord> {
    if (isTauri()) return invoke('save_attachment', { input });
    const rec: AttachmentRecord = {
      id: makeUlid(),
      note_id: input.note_id,
      note_title: '',
      sha256: '0'.repeat(64),
      mime_type: input.kind === 'sketch' ? 'application/vnd.slate0.sketch+json' : 'application/octet-stream',
      filename: input.filename,
      byte_size: input.data_base64.length,
      kind: input.kind,
      display_mode: input.display_mode ?? 'inline',
      ocr_text: input.ocr_text ?? '',
      transcript_json: input.transcript_json ?? '',
      annotations_json: '',
      is_encrypted: false,
      created_at: new Date().toISOString(),
    };
    memAttachments.push({ ...rec, blob: input.data_base64 });
    return rec;
  },

  async listNoteAttachments(note_id: string): Promise<AttachmentRecord[]> {
    if (isTauri()) return invoke('list_note_attachments', { noteId: note_id });
    return memAttachments.filter((a) => a.note_id === note_id).map(({ blob: _b, ...r }) => r);
  },

  async listAllAttachments(kind?: AttachmentKind | null): Promise<AttachmentRecord[]> {
    if (isTauri()) return invoke('list_all_attachments', { kind: kind ?? null });
    return memAttachments
      .filter((a) => (!kind ? true : a.kind === kind))
      .map(({ blob: _b, ...r }) => r);
  },

  async readAttachmentBase64(id: string): Promise<string> {
    if (isTauri()) return invoke('read_attachment_base64', { id });
    return memAttachments.find((a) => a.id === id)?.blob ?? '';
  },

  async updateAttachmentMeta(input: {
    id: string;
    display_mode?: 'pill' | 'inline';
    ocr_text?: string;
    transcript_json?: string;
    annotations_json?: string;
  }): Promise<AttachmentRecord> {
    if (isTauri()) return invoke('update_attachment_meta', { input });
    const a = memAttachments.find((x) => x.id === input.id);
    if (!a) throw new Error('Attachment not found');
    if (input.display_mode) a.display_mode = input.display_mode;
    if (input.ocr_text !== undefined) a.ocr_text = input.ocr_text;
    if (input.transcript_json !== undefined) a.transcript_json = input.transcript_json;
    if (input.annotations_json !== undefined) a.annotations_json = input.annotations_json;
    const { blob: _b, ...rest } = a;
    return rest;
  },

  async deleteAttachment(id: string): Promise<void> {
    if (isTauri()) return invoke('delete_attachment', { id });
    const idx = memAttachments.findIndex((x) => x.id === id);
    if (idx >= 0) memAttachments.splice(idx, 1);
  },

  // Sync
  async getSyncStatus(): Promise<SyncStatus> {
    if (isTauri()) return invoke('get_sync_status');
    return {
      gdrive_connected: false,
      gdrive_client_id: memSettings.gdrive_client_id,
      sync_folder_path: memSettings.sync_folder_path,
      last_sync_at: null,
      device_id: 'PREVIEW',
      last_result: 'LOCAL ONLY',
    };
  },

  async syncFolderNow(sync_passphrase?: string): Promise<SyncRunReport> {
    if (isTauri()) return invoke('sync_folder_now', { syncPassphrase: sync_passphrase ?? null });
    throw new Error('Folder sync requires the native desktop/mobile app.');
  },

  async startGdriveOauth(client_id: string): Promise<string> {
    if (isTauri()) return invoke('start_gdrive_oauth', { clientId: client_id });
    throw new Error('Google Drive OAuth requires the native app.');
  },

  async syncGdriveNow(sync_passphrase?: string): Promise<SyncRunReport> {
    if (isTauri()) return invoke('sync_gdrive_now', { syncPassphrase: sync_passphrase ?? null });
    throw new Error('Google Drive sync requires the native app.');
  },

  async disconnectGdrive(): Promise<void> {
    if (isTauri()) return invoke('disconnect_gdrive');
  },

  // Backup / Portability
  async exportBackup(passphrase?: string): Promise<string> {
    if (isTauri()) return invoke('export_backup', { passphrase: passphrase ?? null });
    return JSON.stringify({ format: 'SLATE0_BACKUP_V1', notes: memNotes });
  },

  async importBackup(raw_json: string, passphrase?: string): Promise<ImportReport> {
    if (isTauri()) return invoke('import_backup', { rawJson: raw_json, passphrase: passphrase ?? null });
    return { folders_imported: 0, notes_imported: 0 };
  },
};
