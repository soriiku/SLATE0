<script lang="ts">
  import { store } from '../state/app.svelte';
  import { api } from '../api/client';
  import { X, ChevronLeft, ChevronRight, ScanText, Trash2 } from '@lucide/svelte';

  let canvasEl = $state<HTMLCanvasElement | null>(null);
  let overlayEl = $state<SVGSVGElement | null>(null);
  let pageNum = $state(1);
  let numPages = $state(1);
  let loading = $state(true);
  let extracting = $state(false);
  let pdfDocRef: unknown = null;
  let annotations = $state<Record<string, Array<{ x: number; y: number }[]>>>({});
  let currentPath = $state<Array<{ x: number; y: number }>>([]);
  let drawing = false;

  async function loadPdf() {
    const att = store.pdfModalAttachment;
    if (!att) return;
    loading = true;
    try {
      annotations = att.annotations_json ? JSON.parse(att.annotations_json) : {};
    } catch {
      annotations = {};
    }
    const b64 = await api.readAttachmentBase64(att.id);
    const bin = atob(b64);
    const bytes = new Uint8Array(bin.length);
    for (let i = 0; i < bin.length; i++) bytes[i] = bin.charCodeAt(i);

    const pdfjs = await import('pdfjs-dist');
    const workerMod = await import('pdfjs-dist/build/pdf.worker.min.mjs?url');
    pdfjs.GlobalWorkerOptions.workerSrc = workerMod.default;

    const task = pdfjs.getDocument({ data: bytes });
    const doc = await task.promise;
    pdfDocRef = doc;
    numPages = doc.numPages;
    pageNum = 1;
    loading = false;
    await renderPage(1);
  }

  async function renderPage(num: number) {
    if (!pdfDocRef || !canvasEl) return;
    const doc = pdfDocRef as { getPage: (n: number) => Promise<{ getViewport: (o: { scale: number }) => { width: number; height: number }; render: (o: { canvasContext: CanvasRenderingContext2D; viewport: unknown }) => { promise: Promise<void> } }> };
    const page = await doc.getPage(num);
    const viewport = page.getViewport({ scale: 1.4 });
    canvasEl.width = viewport.width;
    canvasEl.height = viewport.height;
    const ctx = canvasEl.getContext('2d');
    if (!ctx) return;
    await page.render({ canvasContext: ctx, viewport }).promise;
  }

  async function extractAllTextForSearch() {
    const att = store.pdfModalAttachment;
    if (!att || !pdfDocRef) return;
    extracting = true;
    try {
      const doc = pdfDocRef as { numPages: number; getPage: (n: number) => Promise<{ getTextContent: () => Promise<{ items: Array<{ str?: string }> }> }> };
      let full = '';
      for (let i = 1; i <= Math.min(doc.numPages, 40); i++) {
        const p = await doc.getPage(i);
        const tc = await p.getTextContent();
        full += tc.items.map((it) => it.str ?? '').join(' ') + '\n';
      }
      await api.updateAttachmentMeta({ id: att.id, ocr_text: full.trim() });
      store.showToast('PDF text indexed for search');
    } finally {
      extracting = false;
    }
  }

  function toNorm(e: PointerEvent) {
    const rect = overlayEl!.getBoundingClientRect();
    return {
      x: ((e.clientX - rect.left) / rect.width) * 1000,
      y: ((e.clientY - rect.top) / rect.height) * 1000,
    };
  }

  function onDown(e: PointerEvent) {
    if (!overlayEl) return;
    overlayEl.setPointerCapture(e.pointerId);
    drawing = true;
    currentPath = [toNorm(e)];
  }

  function onMove(e: PointerEvent) {
    if (!drawing || !overlayEl) return;
    currentPath = [...currentPath, toNorm(e)];
  }

  async function onUp() {
    if (!drawing) return;
    drawing = false;
    const key = String(pageNum);
    if (currentPath.length > 1) {
      annotations = {
        ...annotations,
        [key]: [...(annotations[key] ?? []), currentPath],
      };
      if (store.pdfModalAttachment) {
        await api.updateAttachmentMeta({
          id: store.pdfModalAttachment.id,
          annotations_json: JSON.stringify(annotations),
        });
      }
    }
    currentPath = [];
  }

  async function clearPageInk() {
    const key = String(pageNum);
    annotations = { ...annotations, [key]: [] };
    if (store.pdfModalAttachment) {
      await api.updateAttachmentMeta({
        id: store.pdfModalAttachment.id,
        annotations_json: JSON.stringify(annotations),
      });
    }
  }

  function pathToPoints(pts: Array<{ x: number; y: number }>): string {
    return pts.map((p) => `${p.x.toFixed(1)},${p.y.toFixed(1)}`).join(' ');
  }

  $effect(() => {
    if (store.pdfModalAttachment) {
      void loadPdf();
    }
  });
</script>

{#if store.pdfModalAttachment}
  <div class="overlay" role="dialog" aria-label="PDF Viewer and Markup">
    <div class="pdf-modal">
      <div class="pdf-head">
        <span class="font-mono filename">{store.pdfModalAttachment.filename}</span>
        <div class="controls">
          <button type="button" class="pill-btn" disabled={pageNum <= 1} onclick={() => { pageNum--; void renderPage(pageNum); }}><ChevronLeft size={14} /></button>
          <span class="font-mono page-ind">{pageNum} / {numPages}</span>
          <button type="button" class="pill-btn" disabled={pageNum >= numPages} onclick={() => { pageNum++; void renderPage(pageNum); }}><ChevronRight size={14} /></button>
          <button type="button" class="pill-btn font-mono" disabled={extracting} onclick={extractAllTextForSearch}>
            <ScanText size={13} /> {extracting ? 'INDEXING…' : 'INDEX TEXT'}
          </button>
          <button type="button" class="pill-btn" onclick={clearPageInk} title="Clear markup on page"><Trash2 size={13} /></button>
          <button type="button" class="pill-btn" onclick={() => (store.pdfModalAttachment = null)} aria-label="Close"><X size={16} /></button>
        </div>
      </div>

      <div class="pdf-stage">
        {#if loading}
          <div class="loading font-mono">LOADING PDF…</div>
        {/if}
        <div class="page-stack">
          <canvas bind:this={canvasEl}></canvas>
          <svg
            bind:this={overlayEl}
            class="ink-layer"
            viewBox="0 0 1000 1000"
            preserveAspectRatio="none"
            role="img"
            aria-label="PDF markup annotation layer"
            onpointerdown={onDown}
            onpointermove={onMove}
            onpointerup={onUp}
            onpointercancel={onUp}
          >
            {#each annotations[String(pageNum)] ?? [] as stroke, i (i)}
              <polyline points={pathToPoints(stroke)} fill="none" stroke="#d71921" stroke-width="3" stroke-linecap="round" opacity="0.85" />
            {/each}
            {#if currentPath.length > 1}
              <polyline points={pathToPoints(currentPath)} fill="none" stroke="#d71921" stroke-width="3" stroke-linecap="round" opacity="0.85" />
            {/if}
          </svg>
        </div>
      </div>
    </div>
  </div>
{/if}

<style>
  .overlay {
    position: fixed;
    inset: 0;
    background: rgba(0, 0, 0, 0.78);
    display: flex;
    align-items: center;
    justify-content: center;
    padding: 16px;
    z-index: 72;
  }

  .pdf-modal {
    width: 100%;
    max-width: 960px;
    height: 88vh;
    border-radius: var(--radius-lg);
    border: 1px solid var(--border-strong);
    background: var(--bg-surface-1);
    display: flex;
    flex-direction: column;
    overflow: hidden;
  }

  .pdf-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 10px 14px;
    border-bottom: 1px solid var(--border-hairline);
    gap: 10px;
    flex-wrap: wrap;
  }

  .filename {
    font-size: 11px;
    color: var(--fg-primary);
  }

  .controls {
    display: flex;
    align-items: center;
    gap: 6px;
  }

  .pill-btn {
    height: 28px;
    padding: 0 9px;
    border-radius: var(--radius-pill);
    border: 1px solid var(--border-hairline);
    background: var(--bg-surface-2);
    color: var(--fg-primary);
    font-size: 10px;
    display: inline-flex;
    align-items: center;
    gap: 5px;
  }

  .page-ind {
    font-size: 10px;
    color: var(--fg-secondary);
    min-width: 48px;
    text-align: center;
  }

  .pdf-stage {
    flex: 1;
    overflow: auto;
    display: flex;
    flex-direction: column;
    align-items: center;
    padding: 18px;
    background: var(--bg-canvas);
  }

  .loading {
    font-size: 11px;
    color: var(--fg-muted);
    margin: 24px;
  }

  .page-stack {
    position: relative;
    border: 1px solid var(--border-hairline);
    background: #fff;
  }

  .page-stack canvas {
    display: block;
    max-width: 100%;
    height: auto;
  }

  .ink-layer {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    cursor: crosshair;
    touch-action: none;
  }
</style>
