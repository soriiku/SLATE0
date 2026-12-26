<script lang="ts">
  import { store } from '../state/app.svelte';
  import type { NoteSummary } from '../api/types';
  import { formatRelativeDate, isSameDay, docTypeBadge } from '../utils/format';
  import { Search, Plus, List, LayoutGrid, Menu, Trash2, Lock, FilePlus2, Sun, Moon, Settings } from '@lucide/svelte';

  interface Props {
    isMobile?: boolean;
  }

  let { isMobile = false }: Props = $props();
  let viewMode = $derived(isMobile ? store.settings.mobile_view : store.settings.desktop_view);
  let tplOpen = $state(false);

  function setViewMode(mode: 'list' | 'grid') {
    void store.setSetting(isMobile ? 'mobile_view' : 'desktop_view', mode);
  }

  let headerTitle = $derived.by(() => {
    const nav = store.activeNav;
    if (nav.kind === 'all') return 'NOTES';
    if (nav.kind === 'pinned') return 'PINNED';
    if (nav.kind === 'trash') return 'TRASH';
    if (nav.kind === 'tag') return `#${nav.name.toUpperCase()}`;
    if (nav.kind === 'smart') {
      const sf = store.smartFolders.find((s) => s.id === nav.id);
      return (sf?.name ?? 'SMART').toUpperCase();
    }
    if (nav.kind === 'folder') {
      const folder = store.folders.find((f) => f.id === nav.id);
      return (folder?.name ?? 'FOLDER').toUpperCase();
    }
    return 'NOTES';
  });

  let groupedNotes = $derived.by(() => {
    if (store.activeNav.kind === 'trash') {
      return [{ label: 'RECENTLY DELETED', items: store.notes }];
    }
    const now = new Date();
    const weekAgo = now.getTime() - 7 * 24 * 60 * 60 * 1000;
    const pinned: NoteSummary[] = [];
    const today: NoteSummary[] = [];
    const recent: NoteSummary[] = [];
    const older: NoteSummary[] = [];

    for (const n of store.notes) {
      if (n.is_pinned) {
        pinned.push(n);
        continue;
      }
      const d = new Date(n.updated_at);
      if (isSameDay(d, now)) today.push(n);
      else if (d.getTime() >= weekAgo) recent.push(n);
      else older.push(n);
    }

    const groups: Array<{ label: string; items: NoteSummary[] }> = [];
    if (pinned.length) groups.push({ label: 'PINNED', items: pinned });
    if (today.length) groups.push({ label: 'TODAY', items: today });
    if (recent.length) groups.push({ label: 'PREVIOUS 7 DAYS', items: recent });
    if (older.length) groups.push({ label: 'OLDER', items: older });
    return groups;
  });

  function handleSearch(e: Event) {
    const target = e.target as HTMLInputElement;
    void store.setSearchQuery(target.value);
  }
</script>

<section class={['note-list-pane', isMobile && 'mobile']}>
  <header class="list-header">
    <div class="title-row">
      <div class="left-head">
        {#if isMobile}
          <button
            type="button"
            class="icon-btn mobile-menu-btn"
            aria-label="Open folders"
            onclick={() => (store.mobileDrawerOpen = true)}
          ><Menu size={20} /></button>
        {/if}
        <h1 class="pane-title font-dot">{headerTitle}</h1>
        <span class="count-pill font-mono">{store.notes.length}</span>
      </div>

      <div class="right-head">
        <div class="view-toggle" role="group" aria-label="View mode">
          <button
            type="button"
            class={['vt-btn', viewMode === 'list' && 'active']}
            aria-label="List view"
            onclick={() => setViewMode('list')}
          ><List size={14} /></button>
          <button
            type="button"
            class={['vt-btn', viewMode === 'grid' && 'active']}
            aria-label="Grid view"
            onclick={() => setViewMode('grid')}
          ><LayoutGrid size={14} /></button>
        </div>
        {#if isMobile}
          <button
            type="button"
            class="icon-btn mobile-top-btn"
            aria-label="Toggle dark/light mode"
            onclick={() => void store.setSetting('mode', store.settings.mode === 'dark' ? 'light' : 'dark')}
          >
            {#if store.settings.mode === 'dark'}<Sun size={17} />{:else}<Moon size={17} />{/if}
          </button>
          <button
            type="button"
            class="icon-btn mobile-top-btn"
            aria-label="Settings and themes"
            onclick={() => {
              store.settingsTab = 'themes';
              store.settingsOpen = true;
            }}
          ><Settings size={17} /></button>
        {:else if store.activeNav.kind !== 'trash'}
          <div class="tpl-wrap">
            <button
              type="button"
              class="icon-btn"
              title="New from template"
              onclick={() => (tplOpen = !tplOpen)}
            ><FilePlus2 size={15} /></button>
            {#if tplOpen}
              <div class="tpl-pop">
                <div class="tpl-label font-mono">TEMPLATES</div>
                {#each store.templates as tpl (tpl.id)}
                  <button
                    type="button"
                    class="tpl-item"
                    onclick={() => {
                      tplOpen = false;
                      void store.createNoteFromTemplate(tpl);
                    }}
                  >
                    <span>{tpl.name}</span>
                    <span class="mode-badge font-mono">{docTypeBadge(tpl.doc_type)}</span>
                  </button>
                {/each}
              </div>
            {/if}
          </div>
          <button
            type="button"
            class="new-btn"
            aria-label="New note"
            title="New note"
            onclick={() => store.createNote()}
          ><Plus size={16} /></button>
        {/if}
      </div>
    </div>

    <div class="search-row">
      <Search size={14} />
      <input
        type="search"
        class="search-input"
        placeholder="Search notes, #tag, type:latex…"
        value={store.searchQuery}
        oninput={handleSearch}
      />
      {#if store.activeNav.kind === 'trash' && store.notes.length > 0}
        <button
          type="button"
          class="empty-trash-btn font-mono"
          onclick={() => store.emptyTrash()}
        ><Trash2 size={12} /> EMPTY</button>
      {/if}
    </div>
  </header>

  <div class="list-scroll">
    {#if store.notes.length === 0}
      <div class="empty-state">
        <div class="empty-title font-dot">NO NOTES</div>
        <div class="empty-sub font-mono">
          {store.searchQuery ? 'Try a different query' : 'Tap + to capture a thought'}
        </div>
      </div>
    {:else if viewMode === 'list'}
      {#each groupedNotes as group (group.label)}
        <div class="group-header font-mono">{group.label}</div>
        {#each group.items as note (note.id)}
          <button
            type="button"
            class={['list-row', store.activeNote?.id === note.id && 'active']}
            onclick={() => store.selectNote(note.id, true)}
          >
            <div class="row-top">
              <span class="row-title-wrap">
                {#if note.is_pinned}
                  <span class="signal-dot" aria-label="Pinned"></span>
                {/if}
                {#if note.is_locked}
                  <Lock size={11} />
                {/if}
                <span class="row-title">{note.title || 'Untitled Note'}</span>
              </span>
              <span class="row-meta font-mono">{formatRelativeDate(note.updated_at)}</span>
            </div>
            <div class="row-bottom">
              <span class="row-preview">{note.is_locked ? 'Encrypted Vault note' : note.preview_text || 'Empty note'}</span>
              {#if note.doc_type !== 'rich'}
                <span class="mode-badge font-mono">{docTypeBadge(note.doc_type)}</span>
              {/if}
            </div>
          </button>
        {/each}
      {/each}
    {:else}
      {#each groupedNotes as group (group.label)}
        <div class="group-header font-mono">{group.label}</div>
        <div class="bento-grid">
          {#each group.items as note (note.id)}
            <button
              type="button"
              class={['bento-card', 'chassis-frame', store.activeNote?.id === note.id && 'active']}
              onclick={() => store.selectNote(note.id, true)}
            >
              <div class="card-top">
                {#if note.is_pinned}
                  <span class="signal-dot"></span>
                {:else if note.is_locked}
                  <Lock size={11} />
                {:else}
                  <span class="card-date font-mono">{formatRelativeDate(note.updated_at)}</span>
                {/if}
                <span class="mode-badge font-mono">{docTypeBadge(note.doc_type)}</span>
              </div>
              <div class="card-title">{note.title || 'Untitled Note'}</div>
              <div class="card-preview">{note.is_locked ? 'Encrypted Vault note' : note.preview_text || 'Empty note'}</div>
              {#if note.tags.length > 0}
                <div class="card-tags font-mono">#{note.tags[0]}</div>
              {/if}
            </button>
          {/each}
        </div>
      {/each}
    {/if}
  </div>
</section>

<style>
  .note-list-pane {
    width: 296px;
    height: 100%;
    display: flex;
    flex-direction: column;
    background: var(--bg-canvas);
    border-right: 1px solid var(--border-hairline);
    border-radius: var(--pane-radius);
    box-shadow: inset 0 1px 0 var(--bevel-highlight);
    overflow: hidden;
    flex-shrink: 0;
    min-height: 0;
  }

  :global([data-theme="chassis-3a"]) .note-list-pane,
  :global([data-theme="recorder-x"]) .note-list-pane {
    border: 1px solid var(--border-hairline);
  }

  .note-list-pane.mobile {
    width: 100%;
    max-width: 100%;
    border-right: none;
    border-left: none;
    border-top: none;
    border-bottom: none;
    border-radius: 0;
  }

  .mobile-menu-btn {
    width: 38px;
    height: 38px;
    margin-left: -4px;
    color: var(--fg-primary);
  }

  .mobile-top-btn {
    width: 36px;
    height: 36px;
  }

  .list-header {
    padding: 14px 14px 10px;
    border-bottom: 1px solid var(--border-hairline);
    display: flex;
    flex-direction: column;
    gap: 10px;
  }

  .note-list-pane.mobile .list-header {
    padding: 10px 12px 10px;
  }

  .note-list-pane.mobile .search-input {
    font-size: 15px;
  }

  .note-list-pane.mobile .list-row {
    padding: 13px 14px;
  }

  .title-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
  }

  .left-head,
  .right-head {
    display: flex;
    align-items: center;
    gap: 6px;
    min-width: 0;
  }

  .pane-title {
    margin: 0;
    font-size: 18px;
    font-weight: 700;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .count-pill {
    font-size: 10px;
    padding: 1px 6px;
    border-radius: var(--radius-pill);
    border: 1px solid var(--border-hairline);
    color: var(--fg-secondary);
    background: var(--bg-surface-1);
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

  .tpl-wrap {
    position: relative;
  }

  .tpl-pop {
    position: absolute;
    right: 0;
    top: 34px;
    width: 210px;
    padding: 6px;
    border-radius: var(--radius-md);
    border: 1px solid var(--border-strong);
    background: var(--bg-surface-1);
    z-index: 40;
    display: flex;
    flex-direction: column;
    gap: 2px;
  }

  .tpl-label {
    font-size: 9px;
    color: var(--fg-muted);
    padding: 4px 6px;
    letter-spacing: 0.08em;
  }

  .tpl-item {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 6px 8px;
    border-radius: var(--radius-xs);
    font-size: 12px;
    color: var(--fg-primary);
    text-align: left;
  }

  .tpl-item:hover {
    background: var(--bg-surface-2);
  }

  .view-toggle {
    display: inline-flex;
    padding: 2px;
    border: 1px solid var(--border-hairline);
    border-radius: var(--radius-pill);
    background: var(--bg-surface-1);
    gap: 2px;
  }

  .vt-btn {
    width: 25px;
    height: 23px;
    border-radius: var(--radius-pill);
    display: inline-flex;
    align-items: center;
    justify-content: center;
    color: var(--fg-secondary);
  }

  .vt-btn.active {
    background: var(--invert-bg);
    color: var(--invert-fg);
  }

  .new-btn {
    width: 28px;
    height: 28px;
    border-radius: var(--radius-pill);
    background: var(--invert-bg);
    color: var(--invert-fg);
    display: inline-flex;
    align-items: center;
    justify-content: center;
  }

  .search-row {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 7px 10px;
    border-radius: var(--radius-sm);
    background: var(--bg-surface-1);
    border: 1px solid var(--border-hairline);
    color: var(--fg-muted);
  }

  .search-input {
    flex: 1;
    min-width: 0;
    border: none;
    background: transparent;
    font-size: 12px;
    color: var(--fg-primary);
    outline: none;
  }

  .empty-trash-btn {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    font-size: 10px;
    color: var(--accent-red);
    font-weight: 600;
  }

  .list-scroll {
    flex: 1;
    overflow-y: auto;
    overflow-x: hidden;
    padding-bottom: 96px;
  }

  .group-header {
    padding: 12px 14px 4px;
    font-size: 10px;
    letter-spacing: 0.08em;
    color: var(--fg-muted);
  }

  .list-row {
    width: 100%;
    min-width: 0;
    overflow: hidden;
    text-align: left;
    padding: 11px 14px;
    border-bottom: 1px solid var(--border-hairline);
    display: flex;
    flex-direction: column;
    gap: 3px;
  }

  .list-row:hover {
    background: var(--bg-surface-1);
  }

  .list-row.active {
    background: var(--bg-surface-2);
    border-left: 2px solid var(--invert-bg);
    padding-left: 12px;
  }

  .row-top,
  .row-bottom {
    width: 100%;
    min-width: 0;
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
  }

  .row-title-wrap {
    flex: 1;
    display: inline-flex;
    align-items: center;
    gap: 6px;
    min-width: 0;
  }

  .row-title {
    font-size: 13.5px;
    font-weight: 600;
    color: var(--fg-primary);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .row-meta {
    font-size: 10px;
    color: var(--fg-muted);
    flex-shrink: 0;
  }

  .row-preview {
    flex: 1;
    min-width: 0;
    font-size: 12px;
    color: var(--fg-secondary);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .mode-badge {
    font-size: 9px;
    letter-spacing: 0.06em;
    padding: 1px 5px;
    border-radius: var(--radius-xs);
    border: 1px solid var(--border-hairline);
    color: var(--fg-secondary);
    background: var(--bg-surface-1);
    flex-shrink: 0;
  }

  .bento-grid {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 8px;
    padding: 4px 12px 8px;
  }

  .bento-card {
    text-align: left;
    padding: 11px;
    border-radius: var(--radius-md);
    border: 1px solid var(--border-hairline);
    background: var(--bg-surface-1);
    box-shadow: inset 0 1px 0 var(--bevel-highlight);
    display: flex;
    flex-direction: column;
    gap: 6px;
    min-height: 116px;
  }

  .bento-card:hover {
    border-color: var(--border-strong);
  }

  .bento-card.active {
    border-color: var(--invert-bg);
    background: var(--bg-surface-2);
  }

  .card-top {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 6px;
  }

  .card-date {
    font-size: 9px;
    color: var(--fg-muted);
  }

  .card-title {
    font-size: 13px;
    font-weight: 600;
    color: var(--fg-primary);
    display: -webkit-box;
    -webkit-line-clamp: 2;
    line-clamp: 2;
    -webkit-box-orient: vertical;
    overflow: hidden;
  }

  .card-preview {
    font-size: 11px;
    color: var(--fg-secondary);
    display: -webkit-box;
    -webkit-line-clamp: 3;
    line-clamp: 3;
    -webkit-box-orient: vertical;
    overflow: hidden;
    flex: 1;
  }

  .card-tags {
    font-size: 9px;
    color: var(--fg-muted);
  }

  .empty-state {
    padding: 56px 20px;
    text-align: center;
  }

  .empty-title {
    font-size: 18px;
    color: var(--fg-secondary);
    margin-bottom: 6px;
  }

  .empty-sub {
    font-size: 11px;
    color: var(--fg-muted);
  }
</style>
