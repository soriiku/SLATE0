export type DocType = 'rich' | 'markdown' | 'latex';
export type PaperStyle = 'blank' | 'dot' | 'grid' | 'lined';
export type ThemeId = 'oled-pure' | 'chassis-3a' | 'recorder-x' | 'eink-paper';
export type ColorMode = 'dark' | 'light';
export type HardwareMode = 'minimal' | 'exposed';
export type ViewMode = 'list' | 'grid';
export type SortBy = 'updated' | 'created' | 'title';
export type AttachmentKind = 'image' | 'pdf' | 'audio' | 'sketch' | 'file';

export interface Folder {
  id: string;
  parent_id: string | null;
  name: string;
  icon: string;
  sort_order: number;
  note_count: number;
  created_at: string;
  updated_at: string;
}

export interface NoteSummary {
  id: string;
  folder_id: string | null;
  title: string;
  doc_type: DocType;
  preview_text: string;
  paper_style: PaperStyle;
  is_pinned: boolean;
  is_locked: boolean;
  word_count: number;
  char_count: number;
  tags: string[];
  created_at: string;
  updated_at: string;
  deleted_at: string | null;
}

export interface NoteDetail extends NoteSummary {
  content: string;
}

export interface TagCount {
  name: string;
  count: number;
}

export interface SmartFolder {
  id: string;
  name: string;
  icon: string;
  rules_json: string;
  sort_order: number;
  created_at: string;
  updated_at: string;
}

export interface SmartFolderRules {
  match_mode: 'all' | 'any';
  doc_type?: DocType | null;
  tag?: string | null;
  is_pinned?: boolean | null;
  is_locked?: boolean | null;
  has_attachment_kind?: AttachmentKind | null;
  updated_within_days?: number | null;
}

export interface TemplateItem {
  id: string;
  name: string;
  doc_type: DocType;
  paper_style: PaperStyle;
  content: string;
  created_at: string;
}

export interface GraphNode {
  id: string;
  title: string;
  doc_type: DocType;
  is_pinned: boolean;
  link_count: number;
}

export interface GraphEdge {
  source: string;
  target: string;
}

export interface GraphData {
  nodes: GraphNode[];
  edges: GraphEdge[];
}

export interface NoteLinkInfo {
  note_id: string | null;
  title: string;
  doc_type: DocType | null;
  preview_text: string | null;
}

export interface BacklinksResult {
  incoming: NoteLinkInfo[];
  outgoing: NoteLinkInfo[];
}

export interface NoteSnapshot {
  id: string;
  note_id: string;
  title: string;
  doc_type: DocType;
  content: string;
  reason: string;
  created_at: string;
}

export interface AttachmentRecord {
  id: string;
  note_id: string;
  note_title: string;
  sha256: string;
  mime_type: string;
  filename: string;
  byte_size: number;
  kind: AttachmentKind;
  display_mode: 'pill' | 'inline';
  ocr_text: string;
  transcript_json: string;
  annotations_json: string;
  is_encrypted: boolean;
  created_at: string;
}

export interface VaultStatus {
  configured: boolean;
  unlocked: boolean;
  failed_attempts: number;
  locked_until: string | null;
  retry_after_secs: number;
}

export interface SyncStatus {
  gdrive_connected: boolean;
  gdrive_client_id: string;
  sync_folder_path: string;
  last_sync_at: string | null;
  device_id: string;
  last_result: string;
}

export interface SyncRunReport {
  pushed_deltas: number;
  pulled_deltas: number;
  pushed_blobs: number;
  pulled_blobs: number;
  synced_at: string;
}

export interface ImportReport {
  folders_imported: number;
  notes_imported: number;
}

export interface SearchFilter {
  query?: string | null;
  folder_id?: string | null;
  smart_folder_id?: string | null;
  tag?: string | null;
  doc_type?: DocType | null;
  pinned_only?: boolean | null;
  include_trash?: boolean | null;
  sort_by?: SortBy | null;
}

export interface UpdateNoteInput {
  id: string;
  title?: string;
  content?: string;
  folder_id?: string | null;
  doc_type?: DocType;
  paper_style?: PaperStyle;
  is_pinned?: boolean;
  create_snapshot_reason?: string;
}

export interface WorkspaceCounts {
  all_notes: number;
  pinned: number;
  locked: number;
  trash: number;
  attachments: number;
}

export interface AppSettings {
  theme: ThemeId;
  mode: ColorMode;
  hardware: HardwareMode;
  default_doc_type: DocType;
  default_paper_style: PaperStyle;
  mobile_view: ViewMode;
  desktop_view: ViewMode;
  sort_by: SortBy;
  auto_sort_checklists: 'true' | 'false';
  mono_highlights: 'true' | 'false';
  vault_auto_lock_mins: '0' | '1' | '5' | '15' | '30';
  gdrive_client_id: string;
  sync_folder_path: string;
  show_daily_note: 'true' | 'false';
  show_smart_folders: 'true' | 'false';
  show_tags: 'true' | 'false';
  show_attachments: 'true' | 'false';
  show_graph: 'true' | 'false';
  show_vault: 'true' | 'false';
}

export type ActiveNav =
  | { kind: 'all' }
  | { kind: 'pinned' }
  | { kind: 'folder'; id: string }
  | { kind: 'smart'; id: string }
  | { kind: 'tag'; name: string }
  | { kind: 'attachments' }
  | { kind: 'graph' }
  | { kind: 'trash' };
