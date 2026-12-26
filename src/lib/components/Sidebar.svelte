<script lang="ts">
  import { store } from '../state/app.svelte';
  import type { Folder } from '../api/types';
  import {
    FileText,
    Pin,
    Calendar,
    Trash2,
    Folder as FolderIcon,
    FolderPlus,
    Hash,
    Settings,
    X,
    Paperclip,
    Network,
    Lock,
    Unlock,
    Sparkles,
    Plus,
  } from '@lucide/svelte';

  interface Props {
    mobileOverlay?: boolean;
  }

  let { mobileOverlay = false }: Props = $props();
  let creatingFolder = $state(false);
  let newFolderName = $state('');
  let creatingSmart = $state(false);
  let smartName = $state('');
  let smartType = $state<'all' | 'rich' | 'markdown' | 'latex'>('all');
  let smartPinnedOnly = $state(false);

  let rootFolders = $derived(store.folders.filter((f) => !f.parent_id));

  function childFolders(parentId: string): Folder[] {
    return store.folders.filter((f) => f.parent_id === parentId);
  }

  async function submitNewFolder(e: Event) {
    e.preventDefault();
    const trimmed = newFolderName.trim();
    if (!trimmed) return;
    await store.createFolder(trimmed, null);
    newFolderName = '';
    creatingFolder = false;
  }

  async function submitSmartFolder(e: Event) {
    e.preventDefault();
    if (!smartName.trim()) return;
    const rules: Record<string, unknown> = { match_mode: 'all' };
    if (smartType !== 'all') rules.doc_type = smartType;
    if (smartPinnedOnly) rules.is_pinned = true;
    await store.createSmartFolder(smartName.trim(), JSON.stringify(rules));
    smartName = '';
    smartType = 'all';
    smartPinnedOnly = false;
    creatingSmart = false;
  }
</script>

<aside class={['sidebar', 'chassis-frame', mobileOverlay && 'mobile-overlay']}>
  <div class="sidebar-top">
    {#if mobileOverlay}
      <div class="brand-row">
        <div class="brand font-dot">SLATE(0)</div>
        <button
          type="button"
          class="icon-btn"
          aria-label="Close menu"
          onclick={() => (store.mobileDrawerOpen = false)}
        ><X size={16} /></button>
      </div>
    {/if}

    <nav class="nav-section" aria-label="Workspace">
      <button
        type="button"
        class={['nav-item', store.activeNav.kind === 'all' && 'active']}
        onclick={() => store.setNav({ kind: 'all' })}
      >
        <span class="nav-left"><FileText size={15} /><span>All Notes</span></span>
        <span class="nav-count font-mono">{store.counts.all_notes}</span>
      </button>

      <button
        type="button"
        class={['nav-item', store.activeNav.kind === 'pinned' && 'active']}
        onclick={() => store.setNav({ kind: 'pinned' })}
      >
        <span class="nav-left">
          <Pin size={15} />
          <span>Pinned</span>
          {#if store.counts.pinned > 0}
            <span class="signal-dot" aria-hidden="true"></span>
          {/if}
        </span>
        <span class="nav-count font-mono">{store.counts.pinned}</span>
      </button>

      {#if store.settings.show_daily_note === 'true'}
        <button type="button" class="nav-item" onclick={() => store.openDailyNote()}>
          <span class="nav-left"><Calendar size={15} /><span>Daily Note</span></span>
          <span class="nav-count font-mono">TODAY</span>
        </button>
      {/if}

      {#if store.settings.show_attachments === 'true'}
        <button
          type="button"
          class={['nav-item', store.activeNav.kind === 'attachments' && 'active']}
          onclick={() => store.setNav({ kind: 'attachments' })}
        >
          <span class="nav-left"><Paperclip size={15} /><span>Attachments</span></span>
          <span class="nav-count font-mono">{store.counts.attachments}</span>
        </button>
      {/if}

      {#if store.settings.show_graph === 'true'}
        <button
          type="button"
          class={['nav-item', store.activeNav.kind === 'graph' && 'active']}
          onclick={() => store.setNav({ kind: 'graph' })}
        >
          <span class="nav-left"><Network size={15} /><span>Graph</span></span>
          <span class="nav-count font-mono">LINKS</span>
        </button>
      {/if}

      {#if store.settings.show_vault === 'true'}
        <button
          type="button"
          class="nav-item"
          onclick={() => {
            if (store.vaultStatus.unlocked) void store.lockVault(false);
            else store.vaultModalOpen = true;
          }}
        >
          <span class="nav-left">
            {#if store.vaultStatus.unlocked}<Unlock size={15} />{:else}<Lock size={15} />{/if}
            <span>Vault</span>
          </span>
          <span class={['nav-count', 'font-mono', store.vaultStatus.unlocked && 'accent']}>
            {!store.vaultStatus.configured ? 'SETUP' : store.vaultStatus.unlocked ? 'OPEN' : 'LOCKED'}
          </span>
        </button>
      {/if}

      <button
        type="button"
        class={['nav-item', store.activeNav.kind === 'trash' && 'active']}
        onclick={() => store.setNav({ kind: 'trash' })}
      >
        <span class="nav-left"><Trash2 size={15} /><span>Trash</span></span>
        <span class="nav-count font-mono">{store.counts.trash}</span>
      </button>
    </nav>

    {#if store.settings.show_smart_folders === 'true'}
      <div class="section-header">
        <span class="font-mono">SMART FOLDERS</span>
        <button type="button" class="mini-action" title="New smart folder" onclick={() => (creatingSmart = !creatingSmart)}>
          <Plus size={13} />
        </button>
      </div>

      {#if creatingSmart}
        <form class="smart-form" onsubmit={submitSmartFolder}>
          <input type="text" class="folder-input font-mono" placeholder="Rule name…" bind:value={smartName} maxlength="60" />
          <select class="folder-input font-mono" bind:value={smartType}>
            <option value="all">Any mode</option>
            <option value="rich">Rich</option>
            <option value="markdown">Markdown</option>
            <option value="latex">LaTeX</option>
          </select>
          <label class="sf-check font-mono">
            <input type="checkbox" bind:checked={smartPinnedOnly} /> Pinned only
          </label>
          <button type="submit" class="folder-add font-mono">SAVE RULE</button>
        </form>
      {/if}

      <div class="folder-list">
        {#each store.smartFolders as sf (sf.id)}
          <button
            type="button"
            class={['nav-item', 'compact', store.activeNav.kind === 'smart' && store.activeNav.id === sf.id && 'active']}
            onclick={() => store.setNav({ kind: 'smart', id: sf.id })}
          >
            <span class="nav-left"><Sparkles size={13} /><span class="truncate">{sf.name}</span></span>
          </button>
        {/each}
      </div>
    {/if}

    <div class="section-header">
      <span class="font-mono">FOLDERS</span>
      <button
        type="button"
        class="mini-action"
        title="New folder"
        onclick={() => (creatingFolder = !creatingFolder)}
      ><FolderPlus size={13} /></button>
    </div>

    {#if creatingFolder}
      <form class="new-folder-form" onsubmit={submitNewFolder}>
        <input
          type="text"
          class="folder-input font-mono"
          placeholder="Folder name..."
          bind:value={newFolderName}
          maxlength="120"
        />
        <button type="submit" class="folder-add font-mono">ADD</button>
      </form>
    {/if}

    <div class="folder-list">
      {#each rootFolders as folder (folder.id)}
        <div class="folder-group">
          <button
            type="button"
            class={['nav-item', 'compact', store.activeNav.kind === 'folder' && store.activeNav.id === folder.id && 'active']}
            onclick={() => store.setNav({ kind: 'folder', id: folder.id })}
          >
            <span class="nav-left"><FolderIcon size={14} /><span class="truncate">{folder.name}</span></span>
            <span class="nav-count font-mono">{folder.note_count}</span>
          </button>
          {#each childFolders(folder.id) as sub (sub.id)}
            <button
              type="button"
              class={['nav-item', 'compact', 'sub', store.activeNav.kind === 'folder' && store.activeNav.id === sub.id && 'active']}
              onclick={() => store.setNav({ kind: 'folder', id: sub.id })}
            >
              <span class="nav-left"><FolderIcon size={13} /><span class="truncate">{sub.name}</span></span>
              <span class="nav-count font-mono">{sub.note_count}</span>
            </button>
          {/each}
        </div>
      {/each}
    </div>

    {#if store.settings.show_tags === 'true' && store.tags.length > 0}
      <div class="section-header">
        <span class="font-mono">TAGS</span>
      </div>
      <div class="tag-list">
        {#each store.tags as tag (tag.name)}
          <button
            type="button"
            class={['tag-pill', 'font-mono', store.activeNav.kind === 'tag' && store.activeNav.name === tag.name && 'active']}
            onclick={() => store.setNav({ kind: 'tag', name: tag.name })}
          >
            <Hash size={10} /><span>{tag.name}</span>
            <span class="tag-num">{tag.count}</span>
          </button>
        {/each}
      </div>
    {/if}
  </div>

  <div class="sidebar-footer">
    <!-- Phone (3a) Pro backglass PCB trace & subtle camera ring etching (visible in Exposed mode) -->
    <svg class="trace-bg" viewBox="0 0 220 76" fill="none" aria-hidden="true">
      <path d="M0 58 H54 L72 40 H142 L162 20 H220" stroke="currentColor" stroke-width="1" />
      <path d="M0 66 H88 L106 48 H220" stroke="currentColor" stroke-width="1" stroke-dasharray="3 4" />
      <circle cx="176" cy="54" r="18" stroke="currentColor" stroke-width="1" stroke-dasharray="2 3" />
      <circle cx="176" cy="54" r="10" stroke="currentColor" stroke-width="1" />
      <circle cx="142" cy="40" r="2.5" stroke="currentColor" stroke-width="1" />
    </svg>

    <button type="button" class="sync-dial-row" onclick={() => store.triggerSync()} title="Sync now or configure Sync">
      <svg class="periscope-ring" viewBox="0 0 28 28" aria-hidden="true">
        <circle cx="14" cy="14" r="11.5" stroke="var(--border-hairline)" stroke-width="1.5" fill="none" />
        <circle cx="14" cy="14" r="7.5" stroke="var(--border-strong)" stroke-width="1" fill="none" stroke-dasharray="2 2" />
        <path
          d="M14 2.5 A11.5 11.5 0 0 1 25.5 14"
          stroke={store.syncing ? 'var(--accent-red)' : 'var(--fg-primary)'}
          stroke-width="1.8"
          fill="none"
        />
        <circle cx="14" cy="14" r="2.2" fill={store.syncStatus.gdrive_connected ? 'var(--accent-red)' : 'var(--fg-primary)'} />
      </svg>
      <div class="sync-meta">
        <div class="sync-title font-mono">{store.syncing ? 'SYNCING…' : store.syncStatus.last_result}</div>
        <div class="sync-sub font-mono">
          {store.syncStatus.gdrive_connected
            ? 'G-DRIVE • APPDATA'
            : store.syncStatus.sync_folder_path
              ? 'FOLDER SYNC • CRDT'
              : 'CONFIGURE SYNC'}
        </div>
      </div>
    </button>

    <button
      type="button"
      class="customize-btn font-mono"
      onclick={() => {
        store.settingsTab = mobileOverlay ? 'themes' : 'sidebar';
        store.settingsOpen = true;
        store.mobileDrawerOpen = false;
      }}
    >
      <Settings size={12} />
      <span>{mobileOverlay ? 'SETTINGS & THEMES' : 'CUSTOMIZE SIDEBAR'}</span>
    </button>
  </div>
</aside>

<style>
  .sidebar {
    width: 224px;
    height: 100%;
    display: flex;
    flex-direction: column;
    justify-content: space-between;
    background: var(--bg-surface-1);
    border-right: 1px solid var(--border-hairline);
    box-shadow: inset 0 1px 0 var(--bevel-highlight);
    border-radius: var(--pane-radius);
    overflow: hidden;
    flex-shrink: 0;
  }

  :global([data-theme="chassis-3a"]) .sidebar,
  :global([data-theme="recorder-x"]) .sidebar {
    border: 1px solid var(--border-hairline);
  }

  .sidebar.mobile-overlay {
    width: min(290px, 82vw);
    height: 100%;
    border-radius: 0;
    border: none;
    border-right: 1px solid var(--border-hairline);
  }

  .sidebar.mobile-overlay .nav-item {
    min-height: 40px;
  }

  .sidebar-top {
    flex: 1;
    overflow-y: auto;
    padding: 14px 10px 10px;
  }

  .brand-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 2px 6px 14px;
  }

  .brand {
    font-size: 20px;
    font-weight: 700;
    letter-spacing: 0.06em;
    color: var(--fg-primary);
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

  .nav-section,
  .folder-list {
    display: flex;
    flex-direction: column;
    gap: 2px;
  }

  .nav-item {
    width: 100%;
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 7px 10px;
    border-radius: var(--radius-sm);
    color: var(--fg-secondary);
    font-size: 13px;
    text-align: left;
  }

  :global([data-theme="oled-pure"]) .nav-item {
    border-radius: var(--radius-pill);
  }

  .nav-item.compact {
    padding: 6px 10px;
  }

  .nav-item.sub {
    padding-left: 24px;
  }

  .nav-item:hover {
    background: var(--bg-surface-2);
    color: var(--fg-primary);
  }

  .nav-item.active {
    background: var(--invert-bg);
    color: var(--invert-fg);
    font-weight: 500;
  }

  .nav-left {
    display: inline-flex;
    align-items: center;
    gap: 8px;
    min-width: 0;
  }

  .truncate {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .nav-count {
    font-size: 9.5px;
    opacity: 0.7;
    flex-shrink: 0;
  }

  .nav-count.accent {
    color: var(--accent-red);
    opacity: 1;
    font-weight: 600;
  }

  .section-header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 16px 10px 6px;
    margin-top: 8px;
    border-top: var(--section-rule);
    font-size: 9.5px;
    letter-spacing: 0.09em;
    color: var(--fg-muted);
  }

  .mini-action {
    color: var(--fg-muted);
    display: inline-flex;
    align-items: center;
    padding: 2px;
    border-radius: 4px;
  }

  .mini-action:hover {
    color: var(--fg-primary);
    background: var(--bg-surface-2);
  }

  .new-folder-form {
    display: flex;
    gap: 4px;
    padding: 0 4px 8px;
  }

  .smart-form {
    display: flex;
    flex-direction: column;
    gap: 5px;
    padding: 6px;
    margin-bottom: 6px;
    border: 1px solid var(--border-hairline);
    border-radius: var(--radius-sm);
    background: var(--bg-canvas);
  }

  .sf-check {
    font-size: 10px;
    color: var(--fg-secondary);
    display: inline-flex;
    align-items: center;
    gap: 6px;
  }

  .folder-input {
    flex: 1;
    min-width: 0;
    font-size: 11px;
    padding: 5px 8px;
    border-radius: var(--radius-xs);
    border: 1px solid var(--border-strong);
    background: var(--bg-canvas);
  }

  .folder-add {
    font-size: 9.5px;
    font-weight: 600;
    padding: 5px 8px;
    border-radius: var(--radius-xs);
    background: var(--invert-bg);
    color: var(--invert-fg);
  }

  .tag-list {
    display: flex;
    flex-wrap: wrap;
    gap: 5px;
    padding: 2px 6px;
  }

  .tag-pill {
    display: inline-flex;
    align-items: center;
    gap: 3px;
    font-size: 10px;
    padding: 3px 7px;
    border-radius: var(--radius-pill);
    border: 1px solid var(--border-hairline);
    color: var(--fg-secondary);
    background: var(--bg-canvas);
  }

  .tag-pill:hover {
    border-color: var(--border-strong);
    color: var(--fg-primary);
  }

  .tag-pill.active {
    background: var(--invert-bg);
    color: var(--invert-fg);
    border-color: var(--invert-bg);
  }

  .tag-num {
    opacity: 0.65;
    margin-left: 2px;
  }

  .sidebar-footer {
    position: relative;
    border-top: var(--section-rule);
    padding: 12px 10px;
    display: flex;
    flex-direction: column;
    gap: 8px;
    overflow: hidden;
  }

  .trace-bg {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    color: var(--fg-primary);
    opacity: var(--trace-opacity);
    pointer-events: none;
  }

  .sync-dial-row {
    position: relative;
    display: flex;
    align-items: center;
    gap: 9px;
    text-align: left;
    width: 100%;
    padding: 3px 4px;
    border-radius: var(--radius-sm);
  }

  .sync-dial-row:hover {
    background: var(--bg-surface-2);
  }

  .periscope-ring {
    width: 28px;
    height: 28px;
    flex-shrink: 0;
  }

  .sync-meta {
    min-width: 0;
  }

  .sync-title {
    font-size: 9px;
    font-weight: 600;
    letter-spacing: 0.06em;
    color: var(--fg-primary);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .sync-sub {
    font-size: 8.5px;
    letter-spacing: 0.05em;
    color: var(--fg-muted);
  }

  .customize-btn {
    position: relative;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    gap: 6px;
    font-size: 9px;
    letter-spacing: 0.07em;
    color: var(--fg-muted);
    padding: 5px 8px;
    border-radius: var(--radius-sm);
    border: 1px dashed var(--border-hairline);
  }

  .customize-btn:hover {
    color: var(--fg-primary);
    border-color: var(--border-strong);
    border-style: solid;
  }
</style>
