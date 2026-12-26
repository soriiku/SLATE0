import { api } from '../api/client';
import type {
  ActiveNav,
  AppSettings,
  AttachmentKind,
  AttachmentRecord,
  BacklinksResult,
  DocType,
  Folder,
  NoteDetail,
  NoteSnapshot,
  NoteSummary,
  PaperStyle,
  SmartFolder,
  SyncStatus,
  TagCount,
  TemplateItem,
  VaultStatus,
  WorkspaceCounts,
} from '../api/types';
import { markdownToRichJson, richJsonToMarkdown } from '../convert/docConvert';

class AppStore {
  folders = $state<Folder[]>([]);
  smartFolders = $state<SmartFolder[]>([]);
  templates = $state<TemplateItem[]>([]);
  tags = $state<TagCount[]>([]);
  notes = $state<NoteSummary[]>([]);
  noteAttachments = $state<AttachmentRecord[]>([]);
  counts = $state<WorkspaceCounts>({ all_notes: 0, pinned: 0, locked: 0, trash: 0, attachments: 0 });
  activeNav = $state<ActiveNav>({ kind: 'all' });
  activeNote = $state<NoteDetail | null>(null);
  lockedNoteId = $state<string | null>(null);
  backlinks = $state<BacklinksResult>({ incoming: [], outgoing: [] });
  snapshots = $state<NoteSnapshot[]>([]);
  searchQuery = $state('');

  vaultStatus = $state<VaultStatus>({
    configured: false,
    unlocked: false,
    failed_attempts: 0,
    locked_until: null,
    retry_after_secs: 0,
  });
  syncStatus = $state<SyncStatus>({
    gdrive_connected: false,
    gdrive_client_id: '',
    sync_folder_path: '',
    last_sync_at: null,
    device_id: '',
    last_result: 'LOCAL ONLY',
  });
  syncing = $state(false);

  settings = $state<AppSettings>({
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
  });

  // UI overlays & tools
  inspectorOpen = $state(false);
  commandOpen = $state(false);
  settingsOpen = $state(false);
  settingsTab = $state<'themes' | 'sidebar' | 'editor' | 'vault' | 'sync' | 'backup'>('themes');
  vaultModalOpen = $state(false);
  sketchModalOpen = $state(false);
  editingSketchId = $state<string | null>(null);
  pdfModalAttachment = $state<AttachmentRecord | null>(null);
  mathOpen = $state(false);
  mobileDrawerOpen = $state(false);
  mobileShowEditor = $state(false);
  saveStatus = $state<'idle' | 'saving' | 'saved' | 'error'>('idle');
  editorRevision = $state(0);
  toastMessage = $state<string | null>(null);
  initialized = $state(false);

  private saveTimer: ReturnType<typeof setTimeout> | null = null;
  private pendingTitle: string | undefined;
  private pendingContent: string | undefined;
  private pendingNoteId: string | null = null;
  private toastTimer: ReturnType<typeof setTimeout> | null = null;
  private idleTimer: ReturnType<typeof setTimeout> | null = null;

  applyThemeToDom() {
    if (typeof document === 'undefined') return;
    const root = document.documentElement;
    root.dataset.theme = this.settings.theme;
    root.dataset.mode = this.settings.mode;
    root.dataset.hardware = this.settings.hardware;
    root.dataset.monoHighlights = this.settings.mono_highlights;

    const barColors: Record<string, { dark: string; light: string }> = {
      'oled-pure': { dark: '#000000', light: '#ffffff' },
      'chassis-3a': { dark: '#050505', light: '#e9eaec' },
      'recorder-x': { dark: '#080808', light: '#ecebe6' },
      'eink-paper': { dark: '#141413', light: '#f4f1ea' },
    };
    const isDark = this.settings.mode === 'dark';
    const pair = barColors[this.settings.theme] ?? barColors['oled-pure'];
    const bgHex = isDark ? pair.dark : pair.light;
    const bridge = (window as unknown as {
      SlateAndroid?: { setSystemBarTheme?: (dark: boolean, bg: string) => void };
    }).SlateAndroid;
    bridge?.setSystemBarTheme?.(isDark, bgHex);
  }

  showToast(msg: string) {
    this.toastMessage = msg;
    if (this.toastTimer) clearTimeout(this.toastTimer);
    this.toastTimer = setTimeout(() => {
      this.toastMessage = null;
    }, 2600);
  }

  bumpIdleTimer() {
    if (this.idleTimer) clearTimeout(this.idleTimer);
    const mins = Number(this.settings.vault_auto_lock_mins);
    if (!this.vaultStatus.unlocked || !mins || mins <= 0) return;
    this.idleTimer = setTimeout(() => {
      void this.lockVault(true);
    }, mins * 60 * 1000);
  }

  async init() {
    try {
      this.settings = await api.getSettings();
      this.applyThemeToDom();
      await Promise.all([this.refreshSidebar(), this.refreshVaultStatus(), this.refreshSyncStatus()]);
      await this.refreshNotes();
      if (this.notes.length > 0 && !this.activeNote) {
        await this.selectNote(this.notes[0].id, false);
      }
      this.initialized = true;
    } catch {
      this.showToast('Failed to initialize workspace');
    }
  }

  async refreshSidebar() {
    const [folders, smartFolders, templates, tags, counts] = await Promise.all([
      api.listFolders(),
      api.listSmartFolders(),
      api.listTemplates(),
      api.listTags(),
      api.getWorkspaceCounts(),
    ]);
    this.folders = folders;
    this.smartFolders = smartFolders;
    this.templates = templates;
    this.tags = tags;
    this.counts = counts;
  }

  async refreshVaultStatus() {
    this.vaultStatus = await api.getVaultStatus();
  }

  async refreshSyncStatus() {
    this.syncStatus = await api.getSyncStatus();
  }

  async refreshNotes() {
    const nav = this.activeNav;
    if (nav.kind === 'attachments' || nav.kind === 'graph') return;
    this.notes = await api.searchNotes({
      query: this.searchQuery.trim() || null,
      folder_id: nav.kind === 'folder' ? nav.id : null,
      smart_folder_id: nav.kind === 'smart' ? nav.id : null,
      tag: nav.kind === 'tag' ? nav.name : null,
      pinned_only: nav.kind === 'pinned',
      include_trash: nav.kind === 'trash',
      sort_by: this.settings.sort_by,
    });
  }

  async setNav(nav: ActiveNav) {
    await this.flushPendingSave();
    this.activeNav = nav;
    this.mobileDrawerOpen = false;
    this.mobileShowEditor = false;
    await this.refreshNotes();
  }

  async setSearchQuery(q: string) {
    this.searchQuery = q;
    await this.refreshNotes();
  }

  async selectNote(id: string, openOnMobile = true) {
    await this.flushPendingSave();
    try {
      const note = await api.getNote(id);
      this.lockedNoteId = null;
      this.activeNote = note;
      if (this.activeNav.kind === 'attachments' || this.activeNav.kind === 'graph') {
        this.activeNav = { kind: 'all' };
        await this.refreshNotes();
      }
      if (openOnMobile) this.mobileShowEditor = true;
      await this.refreshInspectorAndAttachments(id);
    } catch (err: unknown) {
      const code = (err as { code?: string })?.code;
      if (code === 'VAULT_LOCKED') {
        this.activeNote = null;
        this.lockedNoteId = id;
        if (openOnMobile) this.mobileShowEditor = true;
        this.vaultModalOpen = true;
        return;
      }
      this.showToast('Note unavailable');
    }
  }

  async refreshInspectorAndAttachments(noteId: string) {
    const [bl, snaps, atts] = await Promise.all([
      api.getBacklinks(noteId),
      api.listSnapshots(noteId),
      api.listNoteAttachments(noteId),
    ]);
    this.backlinks = bl;
    this.snapshots = snaps;
    this.noteAttachments = atts;
  }

  async createNote(opts?: { doc_type?: DocType; title?: string; content?: string; paper_style?: PaperStyle }) {
    await this.flushPendingSave();
    const folderId = this.activeNav.kind === 'folder' ? this.activeNav.id : null;
    const doc_type = opts?.doc_type ?? this.settings.default_doc_type;
    const note = await api.createNote({
      folder_id: folderId,
      title: opts?.title ?? '',
      doc_type,
      content: opts?.content,
      paper_style: opts?.paper_style ?? this.settings.default_paper_style,
    });
    if (this.activeNav.kind === 'trash' || this.activeNav.kind === 'pinned' || this.activeNav.kind === 'attachments' || this.activeNav.kind === 'graph') {
      this.activeNav = { kind: 'all' };
    }
    this.lockedNoteId = null;
    this.activeNote = note;
    this.mobileShowEditor = true;
    await Promise.all([this.refreshSidebar(), this.refreshNotes(), this.refreshInspectorAndAttachments(note.id)]);
  }

  async createNoteFromTemplate(tpl: TemplateItem) {
    await this.createNote({
      title: tpl.name,
      doc_type: tpl.doc_type,
      paper_style: tpl.paper_style,
      content: tpl.content,
    });
    this.showToast(`Created from "${tpl.name}"`);
  }

  async saveActiveAsTemplate(name: string) {
    const n = this.activeNote;
    if (!n || !name.trim()) return;
    await api.createTemplate(name.trim(), n.doc_type, n.paper_style, n.content);
    await this.refreshSidebar();
    this.showToast('Template saved');
  }

  async openDailyNote() {
    await this.flushPendingSave();
    const d = new Date();
    const iso = `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, '0')}-${String(d.getDate()).padStart(2, '0')}`;
    const note = await api.getOrCreateDailyNote(iso);
    this.lockedNoteId = null;
    this.activeNote = note;
    this.mobileShowEditor = true;
    this.commandOpen = false;
    this.mobileDrawerOpen = false;
    await Promise.all([this.refreshSidebar(), this.refreshNotes(), this.refreshInspectorAndAttachments(note.id)]);
  }

  scheduleSave(patch: { title?: string; content?: string }) {
    const note = this.activeNote;
    if (!note || note.deleted_at) return;
    this.bumpIdleTimer();
    if (patch.title !== undefined) {
      note.title = patch.title;
      this.pendingTitle = patch.title;
    }
    if (patch.content !== undefined) {
      note.content = patch.content;
      this.pendingContent = patch.content;
    }
    this.pendingNoteId = note.id;
    this.saveStatus = 'saving';
    if (this.saveTimer) clearTimeout(this.saveTimer);
    this.saveTimer = setTimeout(() => {
      void this.flushPendingSave();
    }, 400);
  }

  async flushPendingSave() {
    if (this.saveTimer) {
      clearTimeout(this.saveTimer);
      this.saveTimer = null;
    }
    if (!this.pendingNoteId || (this.pendingTitle === undefined && this.pendingContent === undefined)) {
      return;
    }
    const id = this.pendingNoteId;
    const title = this.pendingTitle;
    const content = this.pendingContent;
    this.pendingNoteId = null;
    this.pendingTitle = undefined;
    this.pendingContent = undefined;

    try {
      const updated = await api.updateNote({ id, title, content });
      if (this.activeNote && this.activeNote.id === id) {
        this.activeNote.preview_text = updated.preview_text;
        this.activeNote.word_count = updated.word_count;
        this.activeNote.char_count = updated.char_count;
        this.activeNote.tags = updated.tags;
        this.activeNote.updated_at = updated.updated_at;
      }
      this.saveStatus = 'saved';
      const tasks: Promise<unknown>[] = [this.refreshNotes(), this.refreshSidebar()];
      if (this.inspectorOpen) {
        tasks.push(this.refreshInspectorAndAttachments(id));
      }
      await Promise.all(tasks);
    } catch {
      this.saveStatus = 'error';
      this.showToast('Auto-save failed');
    }
  }

  async switchDocType(target: DocType) {
    await this.flushPendingSave();
    const note = this.activeNote;
    if (!note || note.doc_type === target) return;

    let nextContent = note.content;
    if (note.doc_type === 'rich' && target === 'markdown') {
      nextContent = richJsonToMarkdown(note.content);
    } else if (note.doc_type === 'markdown' && target === 'rich') {
      nextContent = markdownToRichJson(note.content);
    } else if (note.doc_type === 'rich' && target === 'latex') {
      const md = richJsonToMarkdown(note.content);
      nextContent = `% Converted from Rich Note\n\\section{${note.title || 'Notes'}}\n${md}\n`;
    }

    const updated = await api.updateNote({
      id: note.id,
      doc_type: target,
      content: nextContent,
      create_snapshot_reason: `mode_${note.doc_type}_to_${target}`,
    });
    this.activeNote = updated;
    await Promise.all([this.refreshNotes(), this.refreshInspectorAndAttachments(note.id)]);
    this.showToast(`Switched to ${target.toUpperCase()} (snapshot saved)`);
  }

  async setPaperStyle(style: PaperStyle) {
    const note = this.activeNote;
    if (!note) return;
    const updated = await api.updateNote({ id: note.id, paper_style: style });
    this.activeNote = updated;
    await this.refreshNotes();
  }

  async togglePin(noteId?: string) {
    const id = noteId ?? this.activeNote?.id;
    if (!id) return;
    const current = this.activeNote?.id === id
      ? this.activeNote.is_pinned
      : this.notes.find((n) => n.id === id)?.is_pinned ?? false;
    const updated = await api.updateNote({ id, is_pinned: !current });
    if (this.activeNote?.id === id) this.activeNote = updated;
    await Promise.all([this.refreshNotes(), this.refreshSidebar()]);
  }

  async moveNoteToFolder(noteId: string, folderId: string | null) {
    const updated = await api.updateNote({ id: noteId, folder_id: folderId });
    if (this.activeNote?.id === noteId) this.activeNote = updated;
    await Promise.all([this.refreshNotes(), this.refreshSidebar()]);
    this.showToast('Note moved');
  }

  async toggleLockCurrentNote() {
    const note = this.activeNote;
    if (!note) return;
    await this.flushPendingSave();
    await this.refreshVaultStatus();
    if (!this.vaultStatus.configured || !this.vaultStatus.unlocked) {
      this.vaultModalOpen = true;
      return;
    }
    if (note.is_locked) {
      this.activeNote = await api.unlockNotePermanently(note.id);
      this.showToast('Note decrypted & unlocked');
    } else {
      this.activeNote = await api.lockNote(note.id);
      this.showToast('Note encrypted in Vault');
    }
    await Promise.all([this.refreshSidebar(), this.refreshNotes()]);
  }

  async lockVault(auto = false) {
    await this.flushPendingSave();
    this.vaultStatus = await api.lockVault();
    if (this.activeNote?.is_locked) {
      this.lockedNoteId = this.activeNote.id;
      this.activeNote = null;
    }
    if (this.idleTimer) clearTimeout(this.idleTimer);
    this.showToast(auto ? 'Vault auto-locked' : 'Vault locked');
  }

  async deleteActiveOrNote(noteId?: string) {
    const id = noteId ?? this.activeNote?.id;
    if (!id) return;
    await this.flushPendingSave();
    await api.softDeleteNote(id);
    if (this.activeNote?.id === id) {
      this.activeNote = null;
      this.noteAttachments = [];
      this.mobileShowEditor = false;
    }
    await Promise.all([this.refreshSidebar(), this.refreshNotes()]);
    if (!this.activeNote && this.notes.length > 0) {
      await this.selectNote(this.notes[0].id, false);
    }
    this.showToast('Moved to Trash');
  }

  async restoreNote(id: string) {
    const restored = await api.restoreNote(id);
    this.activeNote = restored;
    await Promise.all([this.refreshSidebar(), this.refreshNotes()]);
    this.showToast('Note restored');
  }

  async deletePermanently(id: string) {
    await api.deleteNotePermanently(id);
    if (this.activeNote?.id === id) {
      this.activeNote = null;
      this.mobileShowEditor = false;
    }
    await Promise.all([this.refreshSidebar(), this.refreshNotes()]);
    this.showToast('Deleted permanently');
  }

  async emptyTrash() {
    await api.emptyTrash();
    if (this.activeNav.kind === 'trash') {
      this.activeNote = null;
      this.mobileShowEditor = false;
    }
    await Promise.all([this.refreshSidebar(), this.refreshNotes()]);
    this.showToast('Trash emptied');
  }

  async createFolder(name: string, parentId: string | null = null) {
    if (!name.trim()) return;
    await api.createFolder(name, parentId);
    await this.refreshSidebar();
    this.showToast(`Folder "${name.trim()}" created`);
  }

  async deleteFolder(id: string) {
    await api.deleteFolder(id);
    if (this.activeNav.kind === 'folder' && this.activeNav.id === id) {
      this.activeNav = { kind: 'all' };
    }
    await Promise.all([this.refreshSidebar(), this.refreshNotes()]);
    this.showToast('Folder removed (notes kept)');
  }

  async createSmartFolder(name: string, rulesJson: string) {
    await api.createSmartFolder(name, 'star', rulesJson);
    await this.refreshSidebar();
    this.showToast(`Smart folder "${name}" created`);
  }

  async deleteSmartFolder(id: string) {
    await api.deleteSmartFolder(id);
    if (this.activeNav.kind === 'smart' && this.activeNav.id === id) {
      this.activeNav = { kind: 'all' };
      await this.refreshNotes();
    }
    await this.refreshSidebar();
  }

  async saveSnapshot(reason = 'manual') {
    const note = this.activeNote;
    if (!note) return;
    await this.flushPendingSave();
    await api.createSnapshot(note.id, reason);
    await this.refreshInspectorAndAttachments(note.id);
    this.showToast('Snapshot saved');
  }

  async restoreSnapshot(snapshotId: string) {
    const restored = await api.restoreSnapshot(snapshotId);
    this.activeNote = restored;
    this.editorRevision++;
    await Promise.all([this.refreshNotes(), this.refreshInspectorAndAttachments(restored.id)]);
    this.showToast('Version restored');
  }

  async addAttachment(input: {
    filename: string;
    kind: AttachmentKind;
    data_base64: string;
    ocr_text?: string;
    transcript_json?: string;
  }) {
    if (!this.activeNote) return;
    await api.saveAttachment({ note_id: this.activeNote.id, ...input });
    await Promise.all([this.refreshInspectorAndAttachments(this.activeNote.id), this.refreshSidebar()]);
    this.showToast(`Attached ${input.filename}`);
  }

  async openOrCreateWikiLink(title: string) {
    const existing = await api.searchNotes({ query: title, include_trash: false });
    const exact = existing.find((n) => n.title.toLowerCase() === title.toLowerCase());
    if (exact) {
      await this.selectNote(exact.id);
      return;
    }
    await this.createNote({ title, doc_type: this.settings.default_doc_type });
  }

  async triggerSync(passphrase?: string) {
    if (this.syncing) return;
    await this.flushPendingSave();
    this.syncing = true;
    try {
      if (this.syncStatus.gdrive_connected) {
        const rep = await api.syncGdriveNow(passphrase);
        this.showToast(`Drive synced (+${rep.pushed_deltas}/-${rep.pulled_deltas})`);
      } else if (this.syncStatus.sync_folder_path) {
        const rep = await api.syncFolderNow(passphrase);
        this.showToast(`Folder synced (+${rep.pushed_deltas}/-${rep.pulled_deltas})`);
      } else {
        this.settingsTab = 'sync';
        this.settingsOpen = true;
        return;
      }
      await Promise.all([this.refreshSyncStatus(), this.refreshSidebar(), this.refreshNotes()]);
    } catch (e: unknown) {
      const msg = (e as { message?: string })?.message ?? 'Sync failed';
      this.showToast(msg);
    } finally {
      this.syncing = false;
    }
  }

  async setSetting<K extends keyof AppSettings>(key: K, value: AppSettings[K]) {
    this.settings = await api.updateSetting(key, value);
    this.applyThemeToDom();
    if (key === 'sort_by') {
      await this.refreshNotes();
    }
    if (key === 'sync_folder_path' || key === 'gdrive_client_id') {
      await this.refreshSyncStatus();
    }
    if (key === 'vault_auto_lock_mins') {
      this.bumpIdleTimer();
    }
  }
}

export const store = new AppStore();
