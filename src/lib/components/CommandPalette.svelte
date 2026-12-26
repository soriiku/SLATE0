<script lang="ts">
  import { store } from '../state/app.svelte';
  import { api } from '../api/client';
  import type { NoteSummary } from '../api/types';
  import { Search, Plus, Calendar, Sun, Moon, Settings, PenTool, Sigma, Network, Lock, RefreshCw } from '@lucide/svelte';

  let query = $state('');
  let results = $state<NoteSummary[]>([]);

  $effect(() => {
    if (!store.commandOpen) return;
    const q = query.trim();
    void api.searchNotes({ query: q || null, include_trash: false }).then((r) => {
      results = r.slice(0, 8);
    });
  });

  function close() {
    store.commandOpen = false;
    query = '';
  }
</script>

{#if store.commandOpen}
  <!-- svelte-ignore a11y_click_events_have_key_events -->
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div class="overlay" onclick={close}>
    <div class="palette" role="dialog" aria-label="Command palette" tabindex="-1" onclick={(e) => e.stopPropagation()}>
      <div class="input-row">
        <Search size={15} />
        <input type="text" class="cmd-input" placeholder="Search notes or run command…" bind:value={query} />
        <span class="kbd font-mono">ESC</span>
      </div>

      <div class="results">
        <div class="group font-mono">QUICK ACTIONS</div>
        <button type="button" class="cmd-item" onclick={() => { close(); void store.createNote({ doc_type: 'rich' }); }}>
          <Plus size={14} /><span>New Rich Note</span>
        </button>
        <button type="button" class="cmd-item" onclick={() => { close(); void store.createNote({ doc_type: 'markdown' }); }}>
          <Plus size={14} /><span>New Markdown Note</span>
        </button>
        <button type="button" class="cmd-item" onclick={() => { close(); void store.createNote({ doc_type: 'latex' }); }}>
          <Plus size={14} /><span>New LaTeX Note</span>
        </button>
        <button type="button" class="cmd-item" onclick={() => { close(); void store.openDailyNote(); }}>
          <Calendar size={14} /><span>Open Today's Daily Note</span>
        </button>
        <button type="button" class="cmd-item" onclick={() => { close(); store.mathOpen = !store.mathOpen; }}>
          <Sigma size={14} /><span>Toggle Math Notes Evaluator</span>
        </button>
        <button type="button" class="cmd-item" onclick={() => { close(); store.editingSketchId = null; store.sketchModalOpen = true; }}>
          <PenTool size={14} /><span>New Vector Sketch</span>
        </button>
        <button type="button" class="cmd-item" onclick={() => { close(); void store.setNav({ kind: 'graph' }); }}>
          <Network size={14} /><span>Open Knowledge Graph</span>
        </button>
        <button type="button" class="cmd-item" onclick={() => { close(); void store.triggerSync(); }}>
          <RefreshCw size={14} /><span>Sync Now (CRDT / Google Drive)</span>
        </button>
        <button type="button" class="cmd-item" onclick={() => { close(); if (store.vaultStatus.unlocked) void store.lockVault(false); else store.vaultModalOpen = true; }}>
          <Lock size={14} /><span>{store.vaultStatus.unlocked ? 'Lock Vault (Cmd+Shift+L)' : 'Unlock / Setup Vault'}</span>
        </button>
        <button type="button" class="cmd-item" onclick={() => { void store.setSetting('mode', store.settings.mode === 'dark' ? 'light' : 'dark'); close(); }}>
          {#if store.settings.mode === 'dark'}<Sun size={14} />{:else}<Moon size={14} />{/if}
          <span>Switch to {store.settings.mode === 'dark' ? 'Light' : 'Dark'} Mode</span>
        </button>
        <button type="button" class="cmd-item" onclick={() => { close(); store.settingsTab = 'themes'; store.settingsOpen = true; }}>
          <Settings size={14} /><span>Open Themes & Settings</span>
        </button>

        {#if results.length > 0}
          <div class="group font-mono">NOTES</div>
          {#each results as n (n.id)}
            <button type="button" class="cmd-item" onclick={() => { close(); void store.selectNote(n.id); }}>
              <span class="cmd-title">{n.title || 'Untitled Note'}</span>
              <span class="badge font-mono">{n.doc_type.toUpperCase()}</span>
            </button>
          {/each}
        {/if}
      </div>
    </div>
  </div>
{/if}

<style>
  .overlay {
    position: fixed;
    inset: 0;
    background: rgba(0, 0, 0, 0.58);
    display: flex;
    align-items: flex-start;
    justify-content: center;
    padding: 10dvh 12px 16px;
    z-index: 60;
  }

  .palette {
    width: 100%;
    max-width: 540px;
    border-radius: var(--radius-md);
    background: var(--bg-surface-1);
    border: 1px solid var(--border-strong);
    overflow: hidden;
    box-shadow: inset 0 1px 0 var(--bevel-highlight);
  }

  .input-row {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 12px 14px;
    border-bottom: 1px solid var(--border-hairline);
    color: var(--fg-secondary);
  }

  .cmd-input {
    flex: 1;
    border: none;
    background: transparent;
    color: var(--fg-primary);
    font-size: 14px;
    outline: none;
  }

  .kbd {
    font-size: 9px;
    padding: 2px 5px;
    border-radius: 4px;
    border: 1px solid var(--border-hairline);
    color: var(--fg-muted);
  }

  .results {
    max-height: 380px;
    overflow-y: auto;
    padding: 6px;
  }

  .group {
    font-size: 9.5px;
    letter-spacing: 0.08em;
    color: var(--fg-muted);
    padding: 8px 10px 4px;
  }

  .cmd-item {
    width: 100%;
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 8px 10px;
    border-radius: var(--radius-sm);
    font-size: 13px;
    color: var(--fg-primary);
    text-align: left;
  }

  .cmd-item:hover {
    background: var(--invert-bg);
    color: var(--invert-fg);
  }

  .cmd-title {
    flex: 1;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .badge {
    font-size: 9px;
    opacity: 0.7;
  }
</style>
