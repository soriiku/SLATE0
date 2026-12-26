<script lang="ts">
  import { store } from '../state/app.svelte';
  import { api } from '../api/client';
  import type { AttachmentRecord } from '../api/types';
  import { resolveInkCss, strokeToPathData, type SketchDocument } from '../canvas/sketchEngine';
  import { Paperclip, PenTool, FileText, Mic, Image as ImageIcon, Trash2, Eye, EyeOff } from '@lucide/svelte';

  let blobUrls = $state<Record<string, string>>({});
  let sketchDocs = $state<Record<string, SketchDocument>>({});
  let playbackRate = $state(1);

  async function ensurePreview(att: AttachmentRecord) {
    if (att.kind === 'sketch' && !sketchDocs[att.id]) {
      const b64 = await api.readAttachmentBase64(att.id);
      try {
        sketchDocs = { ...sketchDocs, [att.id]: JSON.parse(atob(b64)) as SketchDocument };
      } catch {
        // ignore corrupted sketch
      }
      return;
    }
    if ((att.kind === 'image' || att.kind === 'audio') && !blobUrls[att.id]) {
      const b64 = await api.readAttachmentBase64(att.id);
      const bin = atob(b64);
      const bytes = new Uint8Array(bin.length);
      for (let i = 0; i < bin.length; i++) bytes[i] = bin.charCodeAt(i);
      const url = URL.createObjectURL(new Blob([bytes], { type: att.mime_type }));
      blobUrls = { ...blobUrls, [att.id]: url };
    }
  }

  $effect(() => {
    for (const att of store.noteAttachments) {
      if (att.display_mode === 'inline') {
        void ensurePreview(att);
      }
    }
  });

  async function toggleDisplay(att: AttachmentRecord) {
    const next = att.display_mode === 'inline' ? 'pill' : 'inline';
    await api.updateAttachmentMeta({ id: att.id, display_mode: next });
    if (store.activeNote) await store.refreshInspectorAndAttachments(store.activeNote.id);
  }

  async function removeAtt(att: AttachmentRecord) {
    await api.deleteAttachment(att.id);
    if (blobUrls[att.id]) {
      URL.revokeObjectURL(blobUrls[att.id]);
      const next = { ...blobUrls };
      delete next[att.id];
      blobUrls = next;
    }
    if (store.activeNote) {
      await Promise.all([store.refreshInspectorAndAttachments(store.activeNote.id), store.refreshSidebar()]);
    }
  }

  function formatBytes(b: number): string {
    if (b < 1024) return `${b}B`;
    if (b < 1024 * 1024) return `${(b / 1024).toFixed(0)}KB`;
    return `${(b / (1024 * 1024)).toFixed(1)}MB`;
  }

  function openAttachment(att: AttachmentRecord) {
    if (att.kind === 'pdf') {
      store.pdfModalAttachment = att;
    } else if (att.kind === 'sketch') {
      store.editingSketchId = att.id;
      store.sketchModalOpen = true;
    } else {
      void toggleDisplay(att);
    }
  }

  function applySpeed(e: Event) {
    const audio = e.currentTarget as HTMLAudioElement;
    audio.playbackRate = playbackRate;
  }
</script>

{#if store.noteAttachments.length > 0}
  <div class="attachments-bar">
    {#each store.noteAttachments as att (att.id)}
      <div class={['att-item', att.display_mode === 'inline' && 'is-inline']}>
        <div class="att-head">
          <button type="button" class="att-main" onclick={() => openAttachment(att)}>
            {#if att.kind === 'image'}<ImageIcon size={12} />
            {:else if att.kind === 'pdf'}<FileText size={12} />
            {:else if att.kind === 'audio'}<Mic size={12} />
            {:else if att.kind === 'sketch'}<PenTool size={12} />
            {:else}<Paperclip size={12} />
            {/if}
            <span class="att-name font-mono">{att.filename}</span>
            <span class="att-size font-mono">{formatBytes(att.byte_size)}</span>
          </button>
          <div class="att-actions">
            {#if att.kind !== 'pdf' && att.kind !== 'file'}
              <button type="button" class="mini-btn" title="Toggle pill / inline preview" onclick={() => toggleDisplay(att)}>
                {#if att.display_mode === 'inline'}<EyeOff size={12} />{:else}<Eye size={12} />{/if}
              </button>
            {/if}
            <button type="button" class="mini-btn danger" title="Delete attachment" onclick={() => removeAtt(att)}>
              <Trash2 size={12} />
            </button>
          </div>
        </div>

        {#if att.display_mode === 'inline' && att.kind === 'image' && blobUrls[att.id]}
          <img class="inline-img" src={blobUrls[att.id]} alt={att.filename} />
        {:else if att.display_mode === 'inline' && att.kind === 'sketch' && sketchDocs[att.id]}
          <svg viewBox={`0 0 ${sketchDocs[att.id].width} ${sketchDocs[att.id].height}`} class={`inline-sketch paper-${store.activeNote?.paper_style ?? 'dot'}`}>
            {#each sketchDocs[att.id].strokes as s (s.id)}
              {#if s.shape?.kind === 'line'}
                <line x1={s.shape.x1} y1={s.shape.y1} x2={s.shape.x2} y2={s.shape.y2} stroke={resolveInkCss(s.ink)} stroke-width={s.size} stroke-linecap="round" />
              {:else if s.shape?.kind === 'rect'}
                <rect x={Math.min(s.shape.x1, s.shape.x2)} y={Math.min(s.shape.y1, s.shape.y2)} width={Math.abs(s.shape.x2 - s.shape.x1)} height={Math.abs(s.shape.y2 - s.shape.y1)} fill="none" stroke={resolveInkCss(s.ink)} stroke-width={s.size} rx="4" />
              {:else if s.shape?.kind === 'circle'}
                <ellipse cx={(s.shape.x1 + s.shape.x2) / 2} cy={(s.shape.y1 + s.shape.y2) / 2} rx={Math.abs(s.shape.x2 - s.shape.x1) / 2} ry={Math.abs(s.shape.y2 - s.shape.y1) / 2} fill="none" stroke={resolveInkCss(s.ink)} stroke-width={s.size} />
              {:else if s.tool === 'stipple'}
                {#each s.points.filter((_p, i) => i % 2 === 0) as pt, idx (idx)}
                  <circle cx={pt.x} cy={pt.y} r={Math.max(1.2, s.size * 0.55 * pt.p)} fill={resolveInkCss(s.ink)} />
                {/each}
              {:else}
                <path d={strokeToPathData(s)} fill={resolveInkCss(s.ink)} opacity={s.tool === 'highlighter' ? 0.28 : 1} />
              {/if}
            {/each}
          </svg>
        {:else if att.display_mode === 'inline' && att.kind === 'audio' && blobUrls[att.id]}
          <div class="inline-audio">
            <audio controls src={blobUrls[att.id]} onplay={applySpeed} onratechange={() => {}}></audio>
            <button
              type="button"
              class="speed-pill font-mono"
              onclick={() => (playbackRate = playbackRate === 1 ? 1.5 : playbackRate === 1.5 ? 2 : 1)}
            >{playbackRate}×</button>
          </div>
        {/if}
      </div>
    {/each}
  </div>
{/if}

<style>
  .attachments-bar {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
    padding: 4px 20px 10px;
    flex-shrink: 0;
  }

  .att-item {
    border: 1px solid var(--border-hairline);
    background: var(--bg-surface-1);
    border-radius: var(--radius-sm);
    padding: 5px 8px;
    display: flex;
    flex-direction: column;
    gap: 6px;
    max-width: 100%;
  }

  .att-item.is-inline {
    width: min(100%, 420px);
  }

  .att-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
  }

  .att-main {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    color: var(--fg-primary);
    min-width: 0;
  }

  .att-name {
    font-size: 10.5px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    max-width: 220px;
  }

  .att-size {
    font-size: 9px;
    color: var(--fg-muted);
  }

  .att-actions {
    display: inline-flex;
    gap: 4px;
  }

  .mini-btn {
    color: var(--fg-muted);
    padding: 2px;
    border-radius: 4px;
  }

  .mini-btn:hover {
    color: var(--fg-primary);
    background: var(--bg-surface-2);
  }

  .mini-btn.danger:hover {
    color: var(--accent-red);
  }

  .inline-img {
    max-width: 100%;
    max-height: 220px;
    object-fit: contain;
    border-radius: var(--radius-xs);
    border: 1px solid var(--border-hairline);
  }

  .inline-sketch {
    width: 100%;
    height: 150px;
    border: 1px solid var(--border-hairline);
    border-radius: var(--radius-xs);
  }

  .inline-audio {
    display: flex;
    align-items: center;
    gap: 6px;
  }

  .inline-audio audio {
    height: 32px;
    flex: 1;
    min-width: 0;
  }

  .speed-pill {
    font-size: 9.5px;
    font-weight: 600;
    padding: 3px 7px;
    border-radius: var(--radius-pill);
    border: 1px solid var(--border-hairline);
    background: var(--bg-surface-2);
  }
</style>
