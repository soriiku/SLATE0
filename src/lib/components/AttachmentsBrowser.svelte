<script lang="ts">
  import { api } from '../api/client';
  import { store } from '../state/app.svelte';
  import type { AttachmentKind, AttachmentRecord } from '../api/types';
  import { Image as ImageIcon, FileText, Mic, PenTool, Paperclip } from '@lucide/svelte';

  let filter = $state<AttachmentKind | null>(null);
  let items = $state<AttachmentRecord[]>([]);

  const FILTERS: Array<{ id: AttachmentKind | null; label: string }> = [
    { id: null, label: 'ALL' },
    { id: 'image', label: 'IMAGES' },
    { id: 'sketch', label: 'SKETCHES' },
    { id: 'audio', label: 'AUDIO' },
    { id: 'pdf', label: 'PDF' },
    { id: 'file', label: 'FILES' },
  ];

  $effect(() => {
    const f = filter;
    void api.listAllAttachments(f).then((res) => {
      items = res;
    });
  });

  function formatBytes(b: number): string {
    if (b < 1024) return `${b}B`;
    if (b < 1024 * 1024) return `${(b / 1024).toFixed(0)}KB`;
    return `${(b / (1024 * 1024)).toFixed(1)}MB`;
  }
</script>

<div class="browser-pane">
  <header class="b-head">
    <h1 class="font-dot title">ATTACHMENTS</h1>
    <div class="filter-pills">
      {#each FILTERS as f}
        <button
          type="button"
          class={['f-pill', 'font-mono', filter === f.id && 'active']}
          onclick={() => (filter = f.id)}
        >{f.label}</button>
      {/each}
    </div>
  </header>

  <div class="b-grid">
    {#if items.length === 0}
      <div class="empty font-mono">No attachments matching filter.</div>
    {:else}
      {#each items as item (item.id)}
        <button type="button" class="att-card" onclick={() => store.selectNote(item.note_id)}>
          <div class="icon-row">
            {#if item.kind === 'image'}<ImageIcon size={16} />
            {:else if item.kind === 'pdf'}<FileText size={16} />
            {:else if item.kind === 'audio'}<Mic size={16} />
            {:else if item.kind === 'sketch'}<PenTool size={16} />
            {:else}<Paperclip size={16} />
            {/if}
            <span class="kind font-mono">{item.kind.toUpperCase()}</span>
          </div>
          <div class="name font-mono">{item.filename}</div>
          <div class="meta font-mono">{item.note_title || 'Untitled'} • {formatBytes(item.byte_size)}</div>
        </button>
      {/each}
    {/if}
  </div>
</div>

<style>
  .browser-pane {
    flex: 1;
    height: 100%;
    display: flex;
    flex-direction: column;
    background: var(--bg-canvas);
    overflow: hidden;
  }

  .b-head {
    padding: 18px 24px 12px;
    border-bottom: 1px solid var(--border-hairline);
    display: flex;
    flex-direction: column;
    gap: 10px;
  }

  .title {
    margin: 0;
    font-size: 20px;
    font-weight: 700;
  }

  .filter-pills {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }

  .f-pill {
    font-size: 10px;
    padding: 4px 10px;
    border-radius: var(--radius-pill);
    border: 1px solid var(--border-hairline);
    background: var(--bg-surface-1);
    color: var(--fg-secondary);
  }

  .f-pill.active {
    background: var(--invert-bg);
    color: var(--invert-fg);
    border-color: var(--invert-bg);
    font-weight: 600;
  }

  .b-grid {
    flex: 1;
    overflow-y: auto;
    padding: 18px 24px;
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(210px, 1fr));
    gap: 10px;
    align-content: start;
  }

  .att-card {
    text-align: left;
    padding: 12px;
    border-radius: var(--radius-md);
    border: 1px solid var(--border-hairline);
    background: var(--bg-surface-1);
    display: flex;
    flex-direction: column;
    gap: 6px;
  }

  .att-card:hover {
    border-color: var(--border-strong);
  }

  .icon-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    color: var(--fg-secondary);
  }

  .kind {
    font-size: 9px;
    color: var(--fg-muted);
  }

  .name {
    font-size: 11.5px;
    font-weight: 600;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .meta {
    font-size: 9.5px;
    color: var(--fg-muted);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .empty {
    font-size: 11px;
    color: var(--fg-muted);
    grid-column: 1 / -1;
    padding: 36px 0;
  }
</style>
