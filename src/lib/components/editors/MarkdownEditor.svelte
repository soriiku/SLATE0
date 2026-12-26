<script lang="ts">
  import { untrack } from 'svelte';
  import { Compartment, EditorState } from '@codemirror/state';
  import { EditorView, keymap, lineNumbers } from '@codemirror/view';
  import { defaultKeymap, history, historyKeymap } from '@codemirror/commands';
  import { markdown } from '@codemirror/lang-markdown';
  import { syntaxHighlighting, HighlightStyle } from '@codemirror/language';
  import { tags } from '@lezer/highlight';
  import 'katex/dist/katex.min.css';
  import { renderMarkdownSafe } from '../../latex/markdownRenderer';

  interface Props {
    noteId: string;
    initialContent: string;
    readonly?: boolean;
    onChange: (value: string) => void;
  }

  let { noteId, initialContent, readonly = false, onChange }: Props = $props();

  let viewMode = $state<'source' | 'split' | 'preview'>(
    typeof window !== 'undefined' && window.matchMedia('(max-width: 899px)').matches ? 'source' : 'split',
  );
  let cmHost = $state<HTMLDivElement | null>(null);
  let liveSource = $state(untrack(() => initialContent));
  let viewInstance: EditorView | null = null;
  const editableCompartment = new Compartment();

  const slateHighlight = HighlightStyle.define([
    { tag: tags.heading, color: 'var(--fg-primary)', fontWeight: '600' },
    { tag: tags.strong, color: 'var(--fg-primary)', fontWeight: '600' },
    { tag: tags.emphasis, fontStyle: 'italic' },
    { tag: tags.monospace, color: 'var(--fg-secondary)' },
    { tag: tags.link, color: 'var(--fg-primary)', textDecoration: 'underline' },
    { tag: tags.url, color: 'var(--fg-muted)' },
    { tag: tags.quote, color: 'var(--fg-secondary)' },
    { tag: tags.meta, color: 'var(--accent-red)' },
    { tag: tags.processingInstruction, color: 'var(--accent-red)' },
  ]);

  const slateTheme = EditorView.theme({
    '&': {
      backgroundColor: 'transparent',
      color: 'var(--fg-primary)',
      fontFamily: 'var(--font-mono)',
      fontSize: '13px',
      height: '100%',
    },
    '.cm-content': {
      padding: '12px 16px 80px',
      lineHeight: '1.65',
      caretColor: 'var(--accent-red)',
    },
    '.cm-gutters': {
      backgroundColor: 'transparent',
      color: 'var(--fg-muted)',
      border: 'none',
      fontSize: '11px',
    },
    '.cm-activeLine': {
      backgroundColor: 'var(--bg-surface-1)',
    },
    '.cm-selectionBackground, ::selection': {
      backgroundColor: 'var(--bg-surface-3) !important',
    },
    '&.cm-focused': {
      outline: 'none',
    },
  });

  let renderedHtml = $derived(viewMode === 'source' ? '' : renderMarkdownSafe(liveSource));

  $effect(() => {
    const el = cmHost;
    void noteId;
    const showSource = viewMode !== 'preview';
    if (!el || !showSource) return;

    const initialDoc = untrack(() => liveSource);
    const isEditable = untrack(() => !readonly);
    const state = EditorState.create({
      doc: initialDoc,
      extensions: [
        lineNumbers(),
        history(),
        keymap.of([...defaultKeymap, ...historyKeymap]),
        markdown(),
        syntaxHighlighting(slateHighlight),
        slateTheme,
        EditorView.lineWrapping,
        editableCompartment.of(EditorView.editable.of(isEditable)),
        EditorView.updateListener.of((update) => {
          if (update.docChanged) {
            const val = update.state.doc.toString();
            liveSource = val;
            onChange(val);
          }
        }),
      ],
    });

    const view = new EditorView({ state, parent: el });
    viewInstance = view;

    return () => {
      view.destroy();
      viewInstance = null;
    };
  });

  $effect(() => {
    const isEditable = !readonly;
    if (viewInstance) {
      viewInstance.dispatch({
        effects: editableCompartment.reconfigure(EditorView.editable.of(isEditable)),
      });
    }
  });
</script>

<div class="doc-mode-shell">
  <div class="mode-subbar">
    <span class="mode-tag font-mono">MARKDOWN • GFM • CALLOUTS</span>
    <div class="seg-group" role="tablist" aria-label="Markdown view mode">
      <button type="button" class={['seg-btn', 'font-mono', viewMode === 'source' && 'active']} onclick={() => (viewMode = 'source')}>SOURCE</button>
      <button type="button" class={['seg-btn', 'font-mono', viewMode === 'split' && 'active']} onclick={() => (viewMode = 'split')}>SPLIT</button>
      <button type="button" class={['seg-btn', 'font-mono', viewMode === 'preview' && 'active']} onclick={() => (viewMode = 'preview')}>PREVIEW</button>
    </div>
  </div>

  <div class={['split-body', viewMode === 'split' && 'is-split']}>
    {#if viewMode !== 'preview'}
      <div class="pane source-pane" bind:this={cmHost}></div>
    {/if}
    {#if viewMode !== 'source'}
      <div class="pane preview-pane prose-slate">
        <!-- Output strictly sanitized via DOMPurify in renderMarkdownSafe() -->
        {@html renderedHtml}
      </div>
    {/if}
  </div>
</div>

<style>
  .doc-mode-shell {
    display: flex;
    flex-direction: column;
    height: 100%;
    min-height: 0;
  }

  .mode-subbar {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 6px 24px 10px;
    border-bottom: 1px solid var(--border-hairline);
    gap: 12px;
  }

  .mode-tag {
    font-size: 10px;
    letter-spacing: 0.08em;
    color: var(--fg-muted);
  }

  .seg-group {
    display: inline-flex;
    padding: 2px;
    border: 1px solid var(--border-hairline);
    border-radius: var(--radius-pill);
    background: var(--bg-surface-1);
    gap: 2px;
  }

  .seg-btn {
    font-size: 10px;
    letter-spacing: 0.06em;
    padding: 3px 10px;
    border-radius: var(--radius-pill);
    color: var(--fg-secondary);
  }

  .seg-btn.active {
    background: var(--invert-bg);
    color: var(--invert-fg);
    font-weight: 600;
  }

  .split-body {
    flex: 1;
    display: grid;
    grid-template-columns: 1fr;
    min-height: 0;
  }

  .split-body.is-split {
    grid-template-columns: 1fr 1fr;
  }

  .pane {
    overflow-y: auto;
    min-height: 0;
  }

  .source-pane {
    border-right: 1px solid var(--border-hairline);
  }

  .split-body:not(.is-split) .source-pane {
    border-right: none;
  }

  .preview-pane {
    padding: 16px 28px 80px;
  }

  :global(.wiki-link-chip) {
    font-family: var(--font-mono);
    font-size: 0.88em;
    padding: 1px 6px;
    border-radius: 4px;
    border: 1px solid var(--border-hairline);
    background: var(--bg-surface-1);
  }

  @media (max-width: 899px) {
    .split-body.is-split {
      grid-template-columns: 1fr;
      grid-template-rows: 1fr 1fr;
    }
    .split-body.is-split .source-pane {
      border-right: none;
      border-bottom: 1px solid var(--border-hairline);
    }
    .mode-subbar {
      padding: 6px 12px 10px;
    }
    .seg-btn {
      padding: 5px 10px;
    }
    .preview-pane {
      padding: 14px 16px 80px;
    }
  }
</style>
