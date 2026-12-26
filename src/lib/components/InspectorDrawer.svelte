<script lang="ts">
  import { store } from '../state/app.svelte';
  import { formatRelativeDate } from '../utils/format';
  import { X, Link2, History, ListTree, RotateCcw, Plus } from '@lucide/svelte';

  let tab = $state<'links' | 'outline' | 'history'>('links');

  let outlineItems = $derived.by(() => {
    const note = store.activeNote;
    if (!note) return [];
    const items: Array<{ level: number; text: string }> = [];
    if (note.doc_type === 'rich') {
      try {
        const doc = JSON.parse(note.content);
        for (const node of doc.content ?? []) {
          if (node.type === 'heading') {
            const text = (node.content ?? []).map((c: { text?: string }) => c.text ?? '').join('');
            if (text.trim()) items.push({ level: Number(node.attrs?.level ?? 1), text });
          }
        }
      } catch {
        // ignore
      }
    } else if (note.doc_type === 'markdown') {
      for (const line of note.content.split('\n')) {
        const m = line.match(/^(#{1,3})\s+(.*)$/);
        if (m) items.push({ level: m[1].length, text: m[2].trim() });
      }
    } else if (note.doc_type === 'latex') {
      for (const line of note.content.split('\n')) {
        const m = line.match(/\\(section|subsection|subsubsection)\*?\{([^}]+)\}/);
        if (m) {
          const level = m[1] === 'section' ? 1 : m[1] === 'subsection' ? 2 : 3;
          items.push({ level, text: m[2].trim() });
        }
      }
    }
    return items;
  });
</script>

<aside class="inspector">
  <div class="insp-header">
    <div class="insp-tabs">
      <button type="button" class={['tab-btn', 'font-mono', tab === 'links' && 'active']} onclick={() => (tab = 'links')}>
        <Link2 size={12} /> LINKS
      </button>
      <button type="button" class={['tab-btn', 'font-mono', tab === 'outline' && 'active']} onclick={() => (tab = 'outline')}>
        <ListTree size={12} /> TOC
      </button>
      <button type="button" class={['tab-btn', 'font-mono', tab === 'history' && 'active']} onclick={() => (tab = 'history')}>
        <History size={12} /> LOG
      </button>
    </div>
    <button
      type="button"
      class="close-btn"
      aria-label="Close inspector"
      onclick={() => (store.inspectorOpen = false)}
    ><X size={15} /></button>
  </div>

  <div class="insp-body">
    {#if tab === 'links'}
      <div class="sect-label font-mono">INCOMING ({store.backlinks.incoming.length})</div>
      {#if store.backlinks.incoming.length === 0}
        <div class="empty-msg font-mono">No incoming [[links]] yet.</div>
      {:else}
        {#each store.backlinks.incoming as link}
          <button
            type="button"
            class="link-card"
            onclick={() => link.note_id && store.selectNote(link.note_id)}
          >
            <div class="link-title">{link.title}</div>
            {#if link.preview_text}
              <div class="link-preview">{link.preview_text}</div>
            {/if}
          </button>
        {/each}
      {/if}

      <div class="sect-label font-mono">OUTGOING ({store.backlinks.outgoing.length})</div>
      {#if store.backlinks.outgoing.length === 0}
        <div class="empty-msg font-mono">Use [[Note Title]] to link notes.</div>
      {:else}
        {#each store.backlinks.outgoing as link}
          <button
            type="button"
            class="link-card"
            onclick={() =>
              link.note_id
                ? store.selectNote(link.note_id)
                : store.openOrCreateWikiLink(link.title)}
          >
            <div class="link-title">{link.title}</div>
            <div class="link-preview font-mono">
              {link.note_id ? 'OPEN NOTE' : 'CREATE NOTE'}
            </div>
          </button>
        {/each}
      {/if}
    {:else if tab === 'outline'}
      <div class="sect-label font-mono">DOCUMENT OUTLINE</div>
      {#if outlineItems.length === 0}
        <div class="empty-msg font-mono">No headings detected.</div>
      {:else}
        {#each outlineItems as item}
          <div class="toc-item" style={`padding-left: ${(item.level - 1) * 12 + 8}px`}>
            {item.text}
          </div>
        {/each}
      {/if}
    {:else}
      <div class="hist-head">
        <span class="sect-label font-mono">SNAPSHOTS ({store.snapshots.length})</span>
        <button type="button" class="snap-btn font-mono" onclick={() => store.saveSnapshot('manual')}>
          <Plus size={11} /> SAVE
        </button>
      </div>
      {#if store.snapshots.length === 0}
        <div class="empty-msg font-mono">No saved versions yet.</div>
      {:else}
        {#each store.snapshots as snap (snap.id)}
          <div class="snap-card">
            <div class="snap-meta">
              <span class="font-mono">{snap.doc_type.toUpperCase()} • {snap.reason}</span>
              <span class="font-mono muted">{formatRelativeDate(snap.created_at)}</span>
            </div>
            <div class="snap-title">{snap.title || 'Untitled Note'}</div>
            <button
              type="button"
              class="restore-btn font-mono"
              onclick={() => store.restoreSnapshot(snap.id)}
            ><RotateCcw size={11} /> RESTORE</button>
          </div>
        {/each}
      {/if}
    {/if}
  </div>
</aside>

<style>
  .inspector {
    width: 264px;
    height: 100%;
    border-left: 1px solid var(--border-hairline);
    background: var(--bg-surface-1);
    display: flex;
    flex-direction: column;
    flex-shrink: 0;
  }

  .insp-header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 10px 10px;
    border-bottom: 1px solid var(--border-hairline);
  }

  .insp-tabs {
    display: flex;
    gap: 3px;
  }

  .tab-btn {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    font-size: 9.5px;
    letter-spacing: 0.05em;
    padding: 4px 8px;
    border-radius: var(--radius-pill);
    color: var(--fg-secondary);
  }

  .tab-btn.active {
    background: var(--invert-bg);
    color: var(--invert-fg);
    font-weight: 600;
  }

  .close-btn {
    width: 24px;
    height: 24px;
    border-radius: var(--radius-pill);
    display: inline-flex;
    align-items: center;
    justify-content: center;
    color: var(--fg-muted);
  }

  .close-btn:hover {
    color: var(--fg-primary);
  }

  .insp-body {
    flex: 1;
    overflow-y: auto;
    padding: 12px;
    display: flex;
    flex-direction: column;
    gap: 8px;
  }

  .sect-label {
    font-size: 9.5px;
    letter-spacing: 0.08em;
    color: var(--fg-muted);
    margin-top: 4px;
  }

  .empty-msg {
    font-size: 11px;
    color: var(--fg-muted);
    padding: 6px 0 10px;
  }

  .link-card,
  .snap-card {
    text-align: left;
    padding: 9px 10px;
    border-radius: var(--radius-sm);
    border: 1px solid var(--border-hairline);
    background: var(--bg-canvas);
    display: flex;
    flex-direction: column;
    gap: 4px;
  }

  .link-card:hover {
    border-color: var(--border-strong);
  }

  .link-title,
  .snap-title {
    font-size: 12.5px;
    font-weight: 600;
    color: var(--fg-primary);
  }

  .link-preview {
    font-size: 10.5px;
    color: var(--fg-secondary);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .toc-item {
    font-size: 12px;
    color: var(--fg-secondary);
    padding: 4px 8px;
    border-radius: 4px;
  }

  .hist-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
  }

  .snap-btn,
  .restore-btn {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    font-size: 9.5px;
    padding: 3px 7px;
    border-radius: var(--radius-pill);
    border: 1px solid var(--border-hairline);
    background: var(--bg-surface-2);
    color: var(--fg-primary);
    width: fit-content;
  }

  .snap-meta {
    display: flex;
    justify-content: space-between;
    font-size: 9px;
    color: var(--fg-secondary);
  }

  .muted {
    color: var(--fg-muted);
  }

  @media (max-width: 1120px) {
    .inspector {
      position: fixed;
      top: 0;
      right: 0;
      bottom: 0;
      z-index: 45;
      width: 280px;
      max-width: 88vw;
    }
  }
</style>
