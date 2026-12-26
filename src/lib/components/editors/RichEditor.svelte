<script lang="ts">
  import { onMount, untrack } from 'svelte';
  import { Editor } from '@tiptap/core';
  import StarterKit from '@tiptap/starter-kit';
  import Underline from '@tiptap/extension-underline';
  import TaskList from '@tiptap/extension-task-list';
  import TaskItem from '@tiptap/extension-task-item';
  import { Table } from '@tiptap/extension-table';
  import TableRow from '@tiptap/extension-table-row';
  import TableHeader from '@tiptap/extension-table-header';
  import TableCell from '@tiptap/extension-table-cell';
  import Highlight from '@tiptap/extension-highlight';
  import Link from '@tiptap/extension-link';
  import Placeholder from '@tiptap/extension-placeholder';
  import { CollapsibleHeading } from '../../editor/collapsibleHeading';
  import {
    Bold,
    Italic,
    Underline as UnderlineIcon,
    Strikethrough,
    Highlighter,
    Heading1,
    Heading2,
    List,
    ListOrdered,
    CheckSquare,
    Table as TableIcon,
    Quote,
    Code,
    Minus,
  } from '@lucide/svelte';

  interface Props {
    noteId: string;
    initialContent: string;
    autoSortChecklists: boolean;
    readonly?: boolean;
    onChange: (jsonString: string) => void;
  }

  let { noteId, initialContent, autoSortChecklists, readonly = false, onChange }: Props = $props();

  let editorEl = $state<HTMLDivElement | null>(null);
  let editor = $state.raw<Editor | null>(null);
  let toolbarTick = $state(0);
  let highlightOpen = $state(false);
  let taskStats = $state<{ done: number; total: number }>({ done: 0, total: 0 });

  const HIGHLIGHTS = [
    { id: 'red', label: 'Red', color: 'var(--hl-red)' },
    { id: 'amber', label: 'Amber', color: 'var(--hl-amber)' },
    { id: 'mint', label: 'Mint', color: 'var(--hl-mint)' },
    { id: 'cyan', label: 'Cyan', color: 'var(--hl-cyan)' },
    { id: 'graphite', label: 'Mono', color: 'var(--hl-graphite)' },
  ];

  function parseInitial(raw: string) {
    try {
      const parsed = JSON.parse(raw);
      if (parsed && parsed.type === 'doc') return parsed;
    } catch {
      // fall through
    }
    return {
      type: 'doc',
      content: raw
        ? raw.split('\n').map((line) => ({
            type: 'paragraph',
            content: line ? [{ type: 'text', text: line }] : [],
          }))
        : [{ type: 'paragraph' }],
    };
  }

  function updateTaskStats(ed: Editor) {
    let done = 0;
    let total = 0;
    ed.state.doc.descendants((node) => {
      if (node.type.name === 'taskItem') {
        total++;
        if (node.attrs.checked) done++;
      }
    });
    taskStats = { done, total };
  }

  function sortCompletedTasks(ed: Editor) {
    if (!autoSortChecklists || readonly) return;
    const { doc, schema } = ed.state;
    const taskListType = schema.nodes.taskList;
    if (!taskListType) return;

    let tr = ed.state.tr;
    let changed = false;

    const lists: Array<{ pos: number; node: typeof doc }> = [];
    doc.descendants((node, pos) => {
      if (node.type === taskListType && node.childCount > 1) {
        lists.push({ pos, node });
      }
    });

    for (let i = lists.length - 1; i >= 0; i--) {
      const { pos, node } = lists[i];
      const unchecked = [];
      const checked = [];
      let needsSort = false;
      let seenChecked = false;
      for (let c = 0; c < node.childCount; c++) {
        const child = node.child(c);
        if (child.attrs.checked) {
          seenChecked = true;
          checked.push(child);
        } else {
          if (seenChecked) needsSort = true;
          unchecked.push(child);
        }
      }
      if (needsSort) {
        const sorted = taskListType.create(node.attrs, [...unchecked, ...checked]);
        tr = tr.replaceWith(pos, pos + node.nodeSize, sorted);
        changed = true;
      }
    }

    if (changed) {
      tr = tr.setMeta('slateSorted', true);
      ed.view.dispatch(tr);
    }
  }

  onMount(() => {
    void noteId;
    const el = editorEl;
    if (!el) return;

    const instance = new Editor({
      element: el,
      editable: !readonly,
      content: parseInitial(initialContent),
      extensions: [
        StarterKit.configure({ heading: false }),
        CollapsibleHeading.configure({ levels: [1, 2, 3] }),
        Underline,
        TaskList,
        TaskItem.configure({ nested: true }),
        Table.configure({ resizable: false }),
        TableRow,
        TableHeader,
        TableCell,
        Highlight.configure({ multicolor: true }),
        Link.configure({
          openOnClick: true,
          HTMLAttributes: { rel: 'noopener noreferrer nofollow', target: '_blank' },
          validate: (href) => /^(https?:|mailto:|#)/i.test(href),
        }),
        Placeholder.configure({
          placeholder: 'Start writing… use #tags or [[Wiki-Links]]',
        }),
      ],
      editorProps: {
        attributes: {
          class: 'prose-slate slate-rich-input',
          spellcheck: 'true',
        },
      },
      onSelectionUpdate: () => {
        toolbarTick++;
      },
      onUpdate: ({ editor: ed, transaction }) => {
        toolbarTick++;
        updateTaskStats(ed);
        if (transaction.docChanged) {
          onChange(JSON.stringify(ed.getJSON()));
          const meta = transaction.getMeta('slateSorted');
          if (!meta && autoSortChecklists) {
            queueMicrotask(() => {
              if (!ed.isDestroyed) sortCompletedTasks(ed);
            });
          }
        }
      },
    });

    updateTaskStats(instance);
    editor = instance;

    return () => {
      instance.destroy();
      editor = null;
    };
  });

  $effect(() => {
    const editable = !readonly;
    const ed = untrack(() => editor);
    if (ed && !ed.isDestroyed && ed.isEditable !== editable) {
      ed.setEditable(editable);
    }
  });

  function isFormatActive(name: string, attrs?: Record<string, unknown>): boolean {
    void toolbarTick;
    return editor?.isActive(name, attrs) ?? false;
  }

  function applyHighlight(color: string) {
    if (!editor) return;
    editor.chain().focus().toggleHighlight({ color }).run();
    highlightOpen = false;
  }

  function insertTable() {
    if (!editor) return;
    editor.chain().focus().insertTable({ rows: 3, cols: 3, withHeaderRow: true }).run();
  }
</script>

<div class="rich-wrap">
  {#if taskStats.total > 0}
    <div class="task-telemetry">
      <span class="telemetry-pill font-mono">{taskStats.done}/{taskStats.total} DONE</span>
      <span class="seg-meter" aria-hidden="true">
        {#each Array.from({ length: Math.min(taskStats.total, 12) }) as _s, idx (idx)}
          <span class={['seg-dot', idx < Math.round((taskStats.done / taskStats.total) * Math.min(taskStats.total, 12)) && 'filled']}></span>
        {/each}
      </span>
    </div>
  {/if}

  <div class="rich-scroll">
    <div bind:this={editorEl} class="rich-canvas"></div>
  </div>

  {#if !readonly}
    <div class="pill-toolbar-anchor">
      {#if highlightOpen}
        <div class="hl-popover" role="group" aria-label="Highlight color">
          {#each HIGHLIGHTS as h}
            <button type="button" class="hl-swatch" style={`background: ${h.color}`} title={h.label} aria-label={`Highlight ${h.label}`} onclick={() => applyHighlight(h.id)}></button>
          {/each}
          <button type="button" class="hl-clear font-mono" onclick={() => { editor?.chain().focus().unsetHighlight().run(); highlightOpen = false; }}>CLR</button>
        </div>
      {/if}
      <div class="pill-toolbar" role="toolbar" aria-label="Formatting toolbar">
        <button type="button" class={['tb-btn', isFormatActive('heading', { level: 1 }) && 'active']} onclick={() => editor?.chain().focus().toggleHeading({ level: 1 }).run()} title="Heading 1"><Heading1 size={15} /></button>
        <button type="button" class={['tb-btn', isFormatActive('heading', { level: 2 }) && 'active']} onclick={() => editor?.chain().focus().toggleHeading({ level: 2 }).run()} title="Heading 2"><Heading2 size={15} /></button>
        <span class="tb-sep"></span>
        <button type="button" class={['tb-btn', isFormatActive('bold') && 'active']} onclick={() => editor?.chain().focus().toggleBold().run()} title="Bold"><Bold size={15} /></button>
        <button type="button" class={['tb-btn', isFormatActive('italic') && 'active']} onclick={() => editor?.chain().focus().toggleItalic().run()} title="Italic"><Italic size={15} /></button>
        <button type="button" class={['tb-btn', isFormatActive('underline') && 'active']} onclick={() => editor?.chain().focus().toggleUnderline().run()} title="Underline"><UnderlineIcon size={15} /></button>
        <button type="button" class={['tb-btn', isFormatActive('strike') && 'active']} onclick={() => editor?.chain().focus().toggleStrike().run()} title="Strikethrough"><Strikethrough size={15} /></button>
        <button type="button" class={['tb-btn', isFormatActive('highlight') && 'active']} onclick={() => (highlightOpen = !highlightOpen)} title="Highlight"><Highlighter size={15} /></button>
        <span class="tb-sep"></span>
        <button type="button" class={['tb-btn', isFormatActive('taskList') && 'active']} onclick={() => editor?.chain().focus().toggleTaskList().run()} title="Checklist"><CheckSquare size={15} /></button>
        <button type="button" class={['tb-btn', isFormatActive('bulletList') && 'active']} onclick={() => editor?.chain().focus().toggleBulletList().run()} title="Bullet list"><List size={15} /></button>
        <button type="button" class={['tb-btn', isFormatActive('orderedList') && 'active']} onclick={() => editor?.chain().focus().toggleOrderedList().run()} title="Numbered list"><ListOrdered size={15} /></button>
        <span class="tb-sep"></span>
        <button type="button" class="tb-btn" onclick={insertTable} title="Insert table"><TableIcon size={15} /></button>
        <button type="button" class={['tb-btn', isFormatActive('blockquote') && 'active']} onclick={() => editor?.chain().focus().toggleBlockquote().run()} title="Quote"><Quote size={15} /></button>
        <button type="button" class={['tb-btn', isFormatActive('codeBlock') && 'active']} onclick={() => editor?.chain().focus().toggleCodeBlock().run()} title="Code block"><Code size={15} /></button>
        <button type="button" class="tb-btn" onclick={() => editor?.chain().focus().setHorizontalRule().run()} title="Divider"><Minus size={15} /></button>
      </div>
    </div>
  {/if}
</div>

<style>
  .rich-wrap {
    display: flex;
    flex-direction: column;
    height: 100%;
    min-height: 0;
    position: relative;
  }

  .task-telemetry {
    padding: 0 36px 8px;
    display: flex;
    align-items: center;
    gap: 8px;
  }

  .seg-meter {
    display: inline-flex;
    align-items: center;
    gap: 3px;
  }

  .seg-dot {
    width: 6px;
    height: 6px;
    border-radius: 1px;
    background: var(--border-hairline);
  }

  .seg-dot.filled {
    background: var(--fg-primary);
  }

  .telemetry-pill {
    display: inline-flex;
    align-items: center;
    font-size: 10px;
    font-weight: 600;
    letter-spacing: 0.06em;
    padding: 2px 8px;
    border-radius: var(--radius-pill);
    border: 1px solid var(--border-hairline);
    background: var(--bg-surface-1);
    color: var(--fg-secondary);
  }

  .rich-scroll {
    flex: 1;
    overflow-y: auto;
    padding: 4px 36px 88px;
  }

  .rich-canvas {
    max-width: 780px;
    min-height: 360px;
  }

  :global(.slate-rich-input) {
    outline: none;
    min-height: 340px;
  }

  :global(.slate-rich-input p.is-editor-empty:first-child::before) {
    content: attr(data-placeholder);
    float: left;
    color: var(--fg-muted);
    pointer-events: none;
    height: 0;
  }

  .pill-toolbar-anchor {
    position: absolute;
    left: 0;
    right: 0;
    bottom: 16px;
    display: flex;
    justify-content: center;
    pointer-events: none;
    padding: 0 12px;
  }

  .pill-toolbar {
    pointer-events: auto;
    display: flex;
    align-items: center;
    gap: 2px;
    padding: 5px 8px;
    border-radius: var(--radius-pill);
    background: var(--bg-surface-1);
    border: 1px solid var(--border-hairline);
    box-shadow: 0 6px 20px rgba(0, 0, 0, 0.28), inset 0 1px 0 var(--bevel-highlight);
    overflow-x: auto;
    scrollbar-width: none;
    max-width: 100%;
  }

  .pill-toolbar::-webkit-scrollbar {
    display: none;
  }

  .tb-btn {
    width: 30px;
    height: 28px;
    border-radius: var(--radius-pill);
    display: inline-flex;
    align-items: center;
    justify-content: center;
    color: var(--fg-secondary);
    flex-shrink: 0;
  }

  .tb-btn:hover {
    color: var(--fg-primary);
    background: var(--bg-surface-2);
  }

  .tb-btn.active {
    background: var(--invert-bg);
    color: var(--invert-fg);
  }

  .tb-sep {
    width: 1px;
    height: 16px;
    background: var(--border-hairline);
    margin: 0 4px;
    flex-shrink: 0;
  }

  .hl-popover {
    pointer-events: auto;
    position: absolute;
    bottom: 46px;
    left: 50%;
    transform: translateX(-50%);
    display: flex;
    align-items: center;
    gap: 6px;
    padding: 6px 10px;
    border-radius: var(--radius-pill);
    background: var(--bg-surface-2);
    border: 1px solid var(--border-strong);
    box-shadow: inset 0 1px 0 var(--bevel-highlight);
    z-index: 25;
  }

  .hl-swatch {
    width: 18px;
    height: 18px;
    border-radius: 9999px;
    border: 1px solid var(--border-strong);
  }

  .hl-clear {
    font-size: 9px;
    padding: 2px 5px;
    border-radius: 4px;
    color: var(--fg-secondary);
  }

  @media (max-width: 899px) {
    .rich-scroll {
      padding: 4px 16px 76px;
    }
    .task-telemetry {
      padding: 0 16px 8px;
    }
    .pill-toolbar-anchor {
      bottom: 10px;
      padding: 0 8px;
    }
    .tb-btn {
      width: 34px;
      height: 32px;
    }
  }
</style>
