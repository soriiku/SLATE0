<script lang="ts">
  import { store } from '../state/app.svelte';
  import type { AttachmentKind, DocType, NoteDetail, PaperStyle } from '../api/types';
  import { readingTimeLabel } from '../utils/format';
  import {
    ChevronLeft,
    Pin,
    PanelRight,
    MoreHorizontal,
    RotateCcw,
    Trash2,
    Download,
    Lock,
    Unlock,
    PenTool,
    Mic,
    Paperclip,
    Sigma,
    Printer,
    BookmarkPlus,
  } from '@lucide/svelte';
  import { richJsonToMarkdown } from '../convert/docConvert';

  interface Props {
    note: NoteDetail;
    isMobile?: boolean;
    onToggleRecorder: () => void;
  }

  let { note, isMobile = false, onToggleRecorder }: Props = $props();
  let menuOpen = $state(false);
  let fileInput = $state<HTMLInputElement | null>(null);

  const DOC_TYPES: Array<{ id: DocType; label: string }> = [
    { id: 'rich', label: 'RICH' },
    { id: 'markdown', label: 'MARKDOWN' },
    { id: 'latex', label: 'LATEX' },
  ];

  const PAPERS: Array<{ id: PaperStyle; label: string }> = [
    { id: 'blank', label: 'BLANK' },
    { id: 'dot', label: 'DOT' },
    { id: 'grid', label: 'GRID' },
    { id: 'lined', label: 'LINED' },
  ];

  function exportCurrentNote() {
    let text = note.content;
    let ext = 'txt';
    if (note.doc_type === 'rich') {
      text = richJsonToMarkdown(note.content);
      ext = 'md';
    } else if (note.doc_type === 'markdown') {
      ext = 'md';
    } else if (note.doc_type === 'latex') {
      ext = 'tex';
    }
    const safeName = (note.title || 'untitled').replace(/[^a-zA-Z0-9._-]+/g, '_');
    const blob = new Blob([text], { type: 'text/plain;charset=utf-8' });
    const url = URL.createObjectURL(blob);
    const a = document.createElement('a');
    a.href = url;
    a.download = `${safeName}.${ext}`;
    a.click();
    URL.revokeObjectURL(url);
    menuOpen = false;
    store.showToast(`Exported ${safeName}.${ext}`);
  }

  function handleMove(e: Event) {
    const val = (e.target as HTMLSelectElement).value;
    void store.moveNoteToFolder(note.id, val || null);
  }

  async function onFileSelected(e: Event) {
    const input = e.target as HTMLInputElement;
    const file = input.files?.[0];
    if (!file) return;
    if (file.size > 50 * 1024 * 1024) {
      store.showToast('File exceeds 50 MB limit');
      input.value = '';
      return;
    }
    const buf = await file.arrayBuffer();
    const bytes = new Uint8Array(buf);
    let bin = '';
    for (let i = 0; i < bytes.length; i++) bin += String.fromCharCode(bytes[i]);
    const b64 = btoa(bin);
    let kind: AttachmentKind = 'file';
    if (file.type.startsWith('image/')) kind = 'image';
    else if (file.type === 'application/pdf' || file.name.toLowerCase().endsWith('.pdf')) kind = 'pdf';
    else if (file.type.startsWith('audio/')) kind = 'audio';
    try {
      await store.addAttachment({ filename: file.name, kind, data_base64: b64 });
    } catch (err: unknown) {
      store.showToast((err as { message?: string })?.message ?? 'Rejected unsupported file');
    }
    input.value = '';
  }
</script>

<header class="note-header">
  <input type="file" bind:this={fileInput} class="sr-only" onchange={onFileSelected} />

  <div class={['header-bar', isMobile && 'mobile']}>
    <div class="bar-left">
      {#if isMobile}
        <button
          type="button"
          class="icon-btn back-btn"
          aria-label="Back to notes"
          onclick={() => {
            void store.flushPendingSave();
            store.mobileShowEditor = false;
          }}
        ><ChevronLeft size={22} /></button>
      {/if}
      <span class="doc-pill font-mono">{note.doc_type.toUpperCase()}</span>
      <span class="status-text font-mono">
        {#if store.saveStatus === 'saving'}
          SAVING…
        {:else if store.saveStatus === 'error'}
          SAVE ERR
        {:else}
          {note.word_count}W{isMobile ? '' : ` • ${readingTimeLabel(note.word_count)}`}
        {/if}
      </span>
    </div>

    <div class="bar-right">
      {#if note.deleted_at}
        <button type="button" class="action-pill font-mono" onclick={() => store.restoreNote(note.id)}>
          <RotateCcw size={13} /> RESTORE
        </button>
        <button type="button" class="action-pill danger font-mono" onclick={() => store.deletePermanently(note.id)}>
          <Trash2 size={13} /> DELETE
        </button>
      {:else}
        {#if !isMobile}
          <button
            type="button"
            class={['icon-btn', store.mathOpen && 'active']}
            title="Math Notes evaluator"
            onclick={() => (store.mathOpen = !store.mathOpen)}
          ><Sigma size={15} /></button>
        {/if}

        <button
          type="button"
          class={['icon-btn', isMobile && 'mobile-icon']}
          title="Vector Sketch canvas"
          onclick={() => {
            store.editingSketchId = null;
            store.sketchModalOpen = true;
          }}
        ><PenTool size={isMobile ? 17 : 15} /></button>

        {#if !isMobile}
          <button type="button" class="icon-btn" title="Record voice memo" onclick={onToggleRecorder}>
            <Mic size={15} />
          </button>

          <button type="button" class="icon-btn" title="Attach image, PDF, audio, or file" onclick={() => fileInput?.click()}>
            <Paperclip size={15} />
          </button>

          <button
            type="button"
            class={['icon-btn', note.is_locked && 'pinned']}
            title={note.is_locked ? 'Decrypt & unlock note' : 'Lock note in Vault'}
            onclick={() => store.toggleLockCurrentNote()}
          >
            {#if note.is_locked}<Lock size={15} />{:else}<Unlock size={15} />{/if}
          </button>
        {/if}

        <button
          type="button"
          class={['icon-btn', isMobile && 'mobile-icon', note.is_pinned && 'pinned']}
          aria-label={note.is_pinned ? 'Unpin note' : 'Pin note'}
          title={note.is_pinned ? 'Unpin' : 'Pin'}
          onclick={() => store.togglePin(note.id)}
        ><Pin size={isMobile ? 17 : 15} /></button>

        {#if !isMobile}
          <button
            type="button"
            class={['icon-btn', store.inspectorOpen && 'active']}
            aria-label="Toggle inspector"
            title="Backlinks, Outline & History"
            onclick={() => (store.inspectorOpen = !store.inspectorOpen)}
          ><PanelRight size={16} /></button>
        {/if}

        <div class="settings-wrap">
          <button
            type="button"
            class={['icon-btn', isMobile && 'mobile-icon', menuOpen && 'active']}
            aria-label="Note settings"
            title="Note settings & document mode"
            onclick={() => (menuOpen = !menuOpen)}
          ><MoreHorizontal size={isMobile ? 20 : 18} /></button>

          {#if menuOpen}
            <!-- svelte-ignore a11y_click_events_have_key_events -->
            <!-- svelte-ignore a11y_no_static_element_interactions -->
            <div class="menu-backdrop" onclick={() => (menuOpen = false)}></div>
            <div class="settings-popover" role="dialog" aria-label="Note settings">
              <div class="pop-label font-mono">DOCUMENT TYPE</div>
              <div class="pop-seg">
                {#each DOC_TYPES as dt}
                  <button
                    type="button"
                    class={['pop-seg-btn', 'font-mono', note.doc_type === dt.id && 'active']}
                    onclick={() => {
                      void store.switchDocType(dt.id);
                      menuOpen = false;
                    }}
                  >{dt.label}</button>
                {/each}
              </div>

              <div class="pop-label font-mono">PAPER STYLE</div>
              <div class="pop-seg">
                {#each PAPERS as p}
                  <button
                    type="button"
                    class={['pop-seg-btn', 'font-mono', note.paper_style === p.id && 'active']}
                    onclick={() => void store.setPaperStyle(p.id)}
                  >{p.label}</button>
                {/each}
              </div>

              <div class="pop-label font-mono">FOLDER</div>
              <select class="pop-select font-mono" value={note.folder_id ?? ''} onchange={handleMove}>
                <option value="">Unfiled</option>
                {#each store.folders as f (f.id)}
                  <option value={f.id}>{f.name}</option>
                {/each}
              </select>

              {#if isMobile}
                <div class="pop-divider"></div>
                <div class="pop-label font-mono">TOOLS</div>
                <button
                  type="button"
                  class="pop-row"
                  onclick={() => {
                    menuOpen = false;
                    store.mathOpen = !store.mathOpen;
                  }}
                >
                  <Sigma size={14} /><span>Math Notes scratchpad</span>
                </button>
                <button
                  type="button"
                  class="pop-row"
                  onclick={() => {
                    menuOpen = false;
                    onToggleRecorder();
                  }}
                >
                  <Mic size={14} /><span>Voice memo recorder</span>
                </button>
                <button
                  type="button"
                  class="pop-row"
                  onclick={() => {
                    menuOpen = false;
                    fileInput?.click();
                  }}
                >
                  <Paperclip size={14} /><span>Attach image, PDF, or file</span>
                </button>
                <button
                  type="button"
                  class="pop-row"
                  onclick={() => {
                    menuOpen = false;
                    void store.toggleLockCurrentNote();
                  }}
                >
                  {#if note.is_locked}<Lock size={14} /><span>Unlock note</span>{:else}<Unlock size={14} /><span>Lock note in Vault</span>{/if}
                </button>
                <button
                  type="button"
                  class="pop-row"
                  onclick={() => {
                    menuOpen = false;
                    store.inspectorOpen = !store.inspectorOpen;
                  }}
                >
                  <PanelRight size={14} /><span>Links, Outline & History</span>
                </button>
              {/if}

              <div class="pop-divider"></div>

              <button
                type="button"
                class="pop-row"
                onclick={() => {
                  menuOpen = false;
                  void store.saveActiveAsTemplate(note.title || 'Untitled Template');
                }}
              >
                <BookmarkPlus size={14} /><span>Save as template</span>
              </button>
              <button type="button" class="pop-row" onclick={() => { menuOpen = false; window.print(); }}>
                <Printer size={14} /><span>Print / Save PDF</span>
              </button>
              <button type="button" class="pop-row" onclick={exportCurrentNote}>
                <Download size={14} /><span>Export file</span>
              </button>
              <button
                type="button"
                class="pop-row danger"
                onclick={() => {
                  menuOpen = false;
                  void store.deleteActiveOrNote(note.id);
                }}
              >
                <Trash2 size={14} /><span>Move to Trash</span>
              </button>
            </div>
          {/if}
        </div>
      {/if}
    </div>
  </div>

  <div class={['title-area', isMobile && 'mobile']}>
    <input
      type="text"
      class="title-input"
      placeholder="Untitled Note"
      value={note.title}
      readonly={Boolean(note.deleted_at)}
      maxlength="300"
      oninput={(e) => store.scheduleSave({ title: (e.target as HTMLInputElement).value })}
    />
    {#if note.tags.length > 0}
      <div class="note-tags">
        {#each note.tags as t (t)}
          <button
            type="button"
            class="tag-chip font-mono"
            onclick={() => store.setNav({ kind: 'tag', name: t })}
          >#{t}</button>
        {/each}
      </div>
    {/if}
  </div>
</header>

<style>
  .note-header {
    padding: 10px 20px 6px;
    flex-shrink: 0;
    position: relative;
  }

  .header-bar {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    min-height: 32px;
    flex-wrap: wrap;
  }

  .bar-left,
  .bar-right {
    display: flex;
    align-items: center;
    gap: 4px;
  }

  .doc-pill {
    font-size: 9.5px;
    font-weight: 600;
    letter-spacing: 0.08em;
    padding: 2px 7px;
    border-radius: var(--radius-pill);
    background: var(--bg-surface-1);
    border: 1px solid var(--border-hairline);
    color: var(--fg-secondary);
  }

  .status-text {
    font-size: 10px;
    letter-spacing: 0.05em;
    color: var(--fg-muted);
    margin-left: 4px;
  }

  .icon-btn {
    width: 28px;
    height: 28px;
    border-radius: var(--radius-pill);
    display: inline-flex;
    align-items: center;
    justify-content: center;
    color: var(--fg-secondary);
  }

  .icon-btn:hover {
    background: var(--bg-surface-2);
    color: var(--fg-primary);
  }

  .icon-btn.active {
    background: var(--invert-bg);
    color: var(--invert-fg);
  }

  .icon-btn.pinned {
    color: var(--accent-red);
  }

  .action-pill {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    font-size: 10px;
    font-weight: 600;
    padding: 4px 10px;
    border-radius: var(--radius-pill);
    border: 1px solid var(--border-hairline);
    background: var(--bg-surface-1);
    color: var(--fg-primary);
  }

  .action-pill.danger {
    color: var(--accent-red);
    border-color: var(--accent-red);
  }

  .settings-wrap {
    position: relative;
  }

  .header-bar.mobile {
    flex-wrap: nowrap;
    min-height: 40px;
  }

  .back-btn {
    width: 40px;
    height: 40px;
    margin-left: -6px;
    color: var(--fg-primary);
  }

  .mobile-icon {
    width: 36px;
    height: 36px;
  }

  .menu-backdrop {
    position: fixed;
    inset: 0;
    z-index: 39;
    background: transparent;
  }

  .settings-popover {
    position: absolute;
    right: 0;
    top: 40px;
    width: min(280px, calc(100vw - 24px));
    max-height: 75dvh;
    overflow-y: auto;
    padding: 12px;
    border-radius: var(--radius-md);
    background: var(--bg-surface-1);
    border: 1px solid var(--border-strong);
    box-shadow: inset 0 1px 0 var(--bevel-highlight);
    z-index: 40;
    display: flex;
    flex-direction: column;
    gap: 8px;
  }

  .pop-label {
    font-size: 9.5px;
    letter-spacing: 0.08em;
    color: var(--fg-muted);
    margin-top: 2px;
  }

  .pop-seg {
    display: flex;
    padding: 2px;
    border-radius: var(--radius-pill);
    border: 1px solid var(--border-hairline);
    background: var(--bg-canvas);
    gap: 2px;
  }

  .pop-seg-btn {
    flex: 1;
    font-size: 9.5px;
    letter-spacing: 0.05em;
    padding: 5px 4px;
    border-radius: var(--radius-pill);
    color: var(--fg-secondary);
  }

  .pop-seg-btn.active {
    background: var(--invert-bg);
    color: var(--invert-fg);
    font-weight: 600;
  }

  .pop-select {
    font-size: 11px;
    padding: 6px 8px;
    border-radius: var(--radius-xs);
    border: 1px solid var(--border-hairline);
    background: var(--bg-canvas);
  }

  .pop-divider {
    height: 1px;
    background: var(--border-hairline);
    margin: 2px 0;
  }

  .pop-row {
    display: flex;
    align-items: center;
    gap: 8px;
    font-size: 12.5px;
    padding: 6px 8px;
    border-radius: var(--radius-xs);
    color: var(--fg-primary);
    text-align: left;
  }

  .pop-row:hover {
    background: var(--bg-surface-2);
  }

  .pop-row.danger {
    color: var(--accent-red);
  }

  .title-area {
    padding: 12px 16px 2px;
    max-width: 820px;
  }

  .title-area.mobile {
    padding: 6px 4px 2px;
  }

  .title-input {
    width: 100%;
    border: none;
    background: transparent;
    font-size: 25px;
    font-weight: 600;
    letter-spacing: -0.025em;
    color: var(--fg-primary);
    outline: none;
    padding: 0;
  }

  @media (max-width: 899px) {
    .note-header {
      padding: 8px 12px 4px;
    }
    .title-input {
      font-size: 22px;
    }
  }

  .title-input::placeholder {
    color: var(--fg-muted);
  }

  .note-tags {
    display: flex;
    flex-wrap: wrap;
    gap: 5px;
    margin-top: 6px;
  }

  .tag-chip {
    font-size: 10px;
    padding: 2px 7px;
    border-radius: var(--radius-pill);
    border: 1px solid var(--border-hairline);
    background: var(--bg-surface-1);
    color: var(--fg-secondary);
  }
</style>
