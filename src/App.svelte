<script lang="ts">
  import { onMount } from 'svelte';
  import { store } from './lib/state/app.svelte';
  import TopBar from './lib/components/TopBar.svelte';
  import Sidebar from './lib/components/Sidebar.svelte';
  import NoteList from './lib/components/NoteList.svelte';
  import NoteHeader from './lib/components/NoteHeader.svelte';
  import NoteAttachmentsBar from './lib/components/NoteAttachmentsBar.svelte';
  import MathScratchpad from './lib/components/MathScratchpad.svelte';
  import AudioRecorderCard from './lib/components/AudioRecorderCard.svelte';
  import InspectorDrawer from './lib/components/InspectorDrawer.svelte';
  import AttachmentsBrowser from './lib/components/AttachmentsBrowser.svelte';
  import GraphView from './lib/components/GraphView.svelte';
  import CommandPalette from './lib/components/CommandPalette.svelte';
  import SettingsModal from './lib/components/SettingsModal.svelte';
  import VaultModal from './lib/components/VaultModal.svelte';
  import SketchModal from './lib/components/SketchModal.svelte';
  import PdfViewerModal from './lib/components/PdfViewerModal.svelte';
  import RichEditor from './lib/components/editors/RichEditor.svelte';
  import { Search, Plus, Calendar, Lock } from '@lucide/svelte';

  let isMobile = $state(false);
  let recorderOpen = $state(false);

  // Lazy-loaded heavy editors (CodeMirror 6 + KaTeX) — zero startup cost for Rich Notes
  let MarkdownEditorComp = $state<typeof import('./lib/components/editors/MarkdownEditor.svelte').default | null>(null);
  let LatexEditorComp = $state<typeof import('./lib/components/editors/LatexEditor.svelte').default | null>(null);

  $effect(() => {
    const dt = store.activeNote?.doc_type;
    if (dt === 'markdown' && !MarkdownEditorComp) {
      void import('./lib/components/editors/MarkdownEditor.svelte').then((m) => {
        MarkdownEditorComp = m.default;
      });
    } else if (dt === 'latex' && !LatexEditorComp) {
      void import('./lib/components/editors/LatexEditor.svelte').then((m) => {
        LatexEditorComp = m.default;
      });
    }
  });

  $effect(() => {
    if (store.inspectorOpen && store.activeNote) {
      void store.refreshInspectorAndAttachments(store.activeNote.id);
    }
  });

  onMount(() => {
    const mq = window.matchMedia('(max-width: 899px)');
    isMobile = mq.matches;
    const onMq = (e: MediaQueryListEvent) => (isMobile = e.matches);
    mq.addEventListener('change', onMq);

    const onKey = (e: KeyboardEvent) => {
      if ((e.metaKey || e.ctrlKey) && e.key.toLowerCase() === 'k') {
        e.preventDefault();
        store.commandOpen = !store.commandOpen;
      } else if ((e.metaKey || e.ctrlKey) && e.shiftKey && e.key.toLowerCase() === 'l') {
        e.preventDefault();
        if (store.vaultStatus.unlocked) void store.lockVault(false);
        else store.vaultModalOpen = true;
      } else if (e.key === 'Escape') {
        store.commandOpen = false;
        store.settingsOpen = false;
        store.vaultModalOpen = false;
        store.mobileDrawerOpen = false;
      }
    };
    window.addEventListener('keydown', onKey);

    const onActivity = () => store.bumpIdleTimer();
    window.addEventListener('pointerdown', onActivity, { passive: true });

    const onBeforeUnload = () => {
      void store.flushPendingSave();
    };
    window.addEventListener('beforeunload', onBeforeUnload);

    const w = window as unknown as { __slateHandleBack?: () => boolean };
    w.__slateHandleBack = () => {
      if (store.pdfModalAttachment) {
        store.pdfModalAttachment = null;
        return true;
      }
      if (store.sketchModalOpen) {
        store.sketchModalOpen = false;
        return true;
      }
      if (store.vaultModalOpen) {
        store.vaultModalOpen = false;
        return true;
      }
      if (store.settingsOpen) {
        store.settingsOpen = false;
        return true;
      }
      if (store.commandOpen) {
        store.commandOpen = false;
        return true;
      }
      if (store.inspectorOpen) {
        store.inspectorOpen = false;
        return true;
      }
      if (store.mobileDrawerOpen) {
        store.mobileDrawerOpen = false;
        return true;
      }
      if (recorderOpen) {
        recorderOpen = false;
        return true;
      }
      if (store.mathOpen) {
        store.mathOpen = false;
        return true;
      }
      if (isMobile && store.mobileShowEditor) {
        void store.flushPendingSave();
        store.mobileShowEditor = false;
        return true;
      }
      if (store.activeNav.kind !== 'all') {
        void store.setNav({ kind: 'all' });
        return true;
      }
      return false;
    };

    void store.init();

    return () => {
      mq.removeEventListener('change', onMq);
      window.removeEventListener('keydown', onKey);
      window.removeEventListener('pointerdown', onActivity);
      window.removeEventListener('beforeunload', onBeforeUnload);
      delete w.__slateHandleBack;
    };
  });
</script>

<div class="window-frame">
  {#if !isMobile}
    <TopBar />
  {/if}

  <div class="app-shell">
    {#if !isMobile}
      <Sidebar />
    {/if}

    {#if store.activeNav.kind === 'attachments'}
      <AttachmentsBrowser />
    {:else if store.activeNav.kind === 'graph'}
      <GraphView />
    {:else}
      {#if !isMobile}
        <NoteList isMobile={false} />
      {:else if !store.mobileShowEditor}
        <NoteList isMobile={true} />
        <div class="mobile-pill-wrap">
          <div class="mobile-pill">
            <button type="button" class="mp-btn" aria-label="Command palette" onclick={() => (store.commandOpen = true)}>
              <Search size={18} />
            </button>
            <button type="button" class="mp-btn mp-create" aria-label="New note" onclick={() => store.createNote()}>
              <Plus size={22} />
            </button>
            <button type="button" class="mp-btn" aria-label="Daily note" onclick={() => store.openDailyNote()}>
              <Calendar size={18} />
            </button>
          </div>
        </div>
      {/if}

      {#if !isMobile || store.mobileShowEditor}
        <main class={`editor-pane chassis-frame paper-${store.activeNote?.paper_style ?? 'dot'}`}>
          {#if store.activeNote}
            <NoteHeader
              note={store.activeNote}
              {isMobile}
              onToggleRecorder={() => (recorderOpen = !recorderOpen)}
            />
            {#if store.mathOpen}
              <MathScratchpad onClose={() => (store.mathOpen = false)} />
            {/if}
            {#if recorderOpen}
              <AudioRecorderCard onClose={() => (recorderOpen = false)} />
            {/if}
            <NoteAttachmentsBar />
            <div class="editor-body">
              {#if store.activeNote.doc_type === 'rich'}
                {#key `${store.activeNote.id}-rich-${store.editorRevision}`}
                  <RichEditor
                    noteId={store.activeNote.id}
                    initialContent={store.activeNote.content}
                    autoSortChecklists={store.settings.auto_sort_checklists === 'true'}
                    readonly={Boolean(store.activeNote.deleted_at)}
                    onChange={(content) => store.scheduleSave({ content })}
                  />
                {/key}
              {:else if store.activeNote.doc_type === 'markdown'}
                {#if MarkdownEditorComp}
                  {#key `${store.activeNote.id}-md-${store.editorRevision}`}
                    <MarkdownEditorComp
                      noteId={store.activeNote.id}
                      initialContent={store.activeNote.content}
                      readonly={Boolean(store.activeNote.deleted_at)}
                      onChange={(content) => store.scheduleSave({ content })}
                    />
                  {/key}
                {:else}
                  <div class="loading-mode font-mono">LOADING MARKDOWN ENGINE…</div>
                {/if}
              {:else if store.activeNote.doc_type === 'latex'}
                {#if LatexEditorComp}
                  {#key `${store.activeNote.id}-tex-${store.editorRevision}`}
                    <LatexEditorComp
                      noteId={store.activeNote.id}
                      initialContent={store.activeNote.content}
                      readonly={Boolean(store.activeNote.deleted_at)}
                      onChange={(content) => store.scheduleSave({ content })}
                    />
                  {/key}
                {:else}
                  <div class="loading-mode font-mono">LOADING LATEX ENGINE…</div>
                {/if}
              {/if}
            </div>
          {:else if store.lockedNoteId}
            <div class="empty-editor">
              <Lock size={28} />
              <div class="empty-mark font-dot">VAULT LOCKED</div>
              <button type="button" class="unlock-btn font-mono" onclick={() => (store.vaultModalOpen = true)}>
                UNLOCK TO VIEW NOTE
              </button>
            </div>
          {:else}
            <div class="empty-editor">
              <!-- Subtle Nothing Phone (3a) Pro periscope camera island & ribbon etching -->
              <svg class="empty-schematic" viewBox="0 0 240 240" fill="none" aria-hidden="true">
                <circle cx="120" cy="120" r="88" stroke="currentColor" stroke-width="1" stroke-dasharray="3 4" />
                <circle cx="120" cy="120" r="64" stroke="currentColor" stroke-width="1.2" />
                <circle cx="96" cy="108" r="18" stroke="currentColor" stroke-width="1" />
                <circle cx="144" cy="108" r="18" stroke="currentColor" stroke-width="1" />
                <rect x="100" y="138" width="40" height="22" rx="6" stroke="currentColor" stroke-width="1" />
                <path d="M120 0 V32 M120 208 V240 M0 120 H32 M208 120 H240" stroke="currentColor" stroke-width="1" />
              </svg>
              <div class="empty-mark font-dot">SLATE(0)</div>
              <div class="empty-hint font-mono">Select a note or press Cmd/Ctrl + K</div>
            </div>
          {/if}
        </main>
      {/if}

      {#if store.inspectorOpen && store.activeNote}
        <!-- svelte-ignore a11y_click_events_have_key_events -->
        <!-- svelte-ignore a11y_no_static_element_interactions -->
        <div class="inspector-backdrop" onclick={() => (store.inspectorOpen = false)}></div>
        <InspectorDrawer />
      {/if}
    {/if}
  </div>
</div>

{#if isMobile && store.mobileDrawerOpen}
  <!-- svelte-ignore a11y_click_events_have_key_events -->
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div class="drawer-backdrop" onclick={() => (store.mobileDrawerOpen = false)}>
    <div onclick={(e) => e.stopPropagation()}>
      <Sidebar mobileOverlay={true} />
    </div>
  </div>
{/if}

<CommandPalette />
<SettingsModal />
<VaultModal />
<SketchModal />
<PdfViewerModal />

{#if store.toastMessage}
  <div class="toast font-mono" role="status">{store.toastMessage}</div>
{/if}

<style>
  .window-frame {
    display: flex;
    flex-direction: column;
    width: 100%;
    height: 100%;
    overflow: hidden;
    background: var(--chassis-bay);
  }

  .app-shell {
    flex: 1;
    display: flex;
    width: 100%;
    min-height: 0;
    overflow: hidden;
    position: relative;
    padding: 0 var(--shell-pad) var(--shell-pad);
    gap: var(--pane-gap);
    background: var(--chassis-bay);
  }

  .editor-pane {
    flex: 1;
    height: 100%;
    min-width: 0;
    min-height: 0;
    display: flex;
    flex-direction: column;
    position: relative;
    border-radius: var(--pane-radius);
    overflow: hidden;
    box-shadow: inset 0 1px 0 var(--bevel-highlight);
  }

  :global([data-theme="chassis-3a"]) .editor-pane,
  :global([data-theme="recorder-x"]) .editor-pane {
    border: 1px solid var(--border-hairline);
  }

  .editor-body {
    flex: 1;
    min-height: 0;
    display: flex;
    flex-direction: column;
  }

  .loading-mode {
    padding: 36px;
    font-size: 11px;
    letter-spacing: 0.08em;
    color: var(--fg-muted);
  }

  .empty-editor {
    flex: 1;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 10px;
    color: var(--fg-muted);
    position: relative;
  }

  .empty-schematic {
    width: 210px;
    height: 210px;
    position: absolute;
    color: var(--fg-primary);
    opacity: var(--trace-opacity);
    pointer-events: none;
  }

  .empty-mark {
    font-size: 28px;
    letter-spacing: 0.08em;
    position: relative;
  }

  .empty-hint {
    font-size: 11px;
    position: relative;
  }

  .unlock-btn {
    padding: 8px 16px;
    border-radius: var(--radius-pill);
    background: var(--invert-bg);
    color: var(--invert-fg);
    font-size: 10px;
    font-weight: 600;
    letter-spacing: 0.06em;
  }

  .mobile-pill-wrap {
    position: fixed;
    left: 0;
    right: 0;
    bottom: max(18px, env(safe-area-inset-bottom));
    display: flex;
    justify-content: center;
    pointer-events: none;
    z-index: 30;
  }

  .mobile-pill {
    pointer-events: auto;
    display: inline-flex;
    align-items: center;
    gap: 10px;
    padding: 6px 8px;
    border-radius: var(--radius-pill);
    background: var(--bg-surface-1);
    border: 1px solid var(--border-strong);
    box-shadow: inset 0 1px 0 var(--bevel-highlight);
  }

  .mp-btn {
    width: 42px;
    height: 42px;
    border-radius: var(--radius-pill);
    display: inline-flex;
    align-items: center;
    justify-content: center;
    color: var(--fg-primary);
  }

  .mp-create {
    width: 48px;
    height: 48px;
    background: var(--invert-bg);
    color: var(--invert-fg);
  }

  .drawer-backdrop {
    position: fixed;
    inset: 0;
    background: rgba(0, 0, 0, 0.62);
    z-index: 55;
    display: flex;
  }

  .toast {
    position: fixed;
    bottom: 20px;
    right: 20px;
    padding: 8px 14px;
    border-radius: var(--radius-pill);
    background: var(--invert-bg);
    color: var(--invert-fg);
    font-size: 10.5px;
    letter-spacing: 0.05em;
    font-weight: 600;
    z-index: 80;
  }

  .inspector-backdrop {
    display: none;
  }

  @media (max-width: 1120px) {
    .inspector-backdrop {
      display: block;
      position: fixed;
      inset: 0;
      background: rgba(0, 0, 0, 0.45);
      z-index: 44;
    }
  }

  @media (max-width: 899px) {
    .app-shell {
      padding: 0;
      gap: 0;
    }
    .editor-pane {
      border-radius: 0;
      border: none !important;
      box-shadow: none;
    }
    .mobile-pill-wrap {
      bottom: 14px;
    }
    .drawer-backdrop > div {
      height: 100%;
    }
    .toast {
      bottom: 84px;
      left: 50%;
      right: auto;
      transform: translateX(-50%);
      max-width: calc(100vw - 24px);
      text-align: center;
    }
  }
</style>
