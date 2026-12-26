<script lang="ts">
  import { store } from '../state/app.svelte';
  import { api } from '../api/client';
  import {
    type InkToken,
    type SketchDocument,
    type SketchStroke,
    type SketchTool,
    type StrokePoint,
    pointHitsStroke,
    resolveInkCss,
    strokeToPathData,
    trySnapShape,
  } from '../canvas/sketchEngine';
  import { Pen, Feather, Highlighter, Grip, Eraser, Undo2, Redo2, Shapes, X, Check } from '@lucide/svelte';

  const WIDTH = 960;
  const HEIGHT = 560;

  let strokes = $state<SketchStroke[]>([]);
  let redoStack = $state<SketchStroke[]>([]);
  let activePoints = $state<StrokePoint[]>([]);
  let tool = $state<SketchTool>('fineliner');
  let ink = $state<InkToken>('primary');
  let size = $state(3.5);
  let shapeSnap = $state(true);
  let drawing = false;
  let svgEl = $state<SVGSVGElement | null>(null);

  $effect(() => {
    const id = store.editingSketchId;
    if (!store.sketchModalOpen) return;
    if (!id) {
      strokes = [];
      redoStack = [];
      return;
    }
    void api.readAttachmentBase64(id).then((b64) => {
      try {
        const doc = JSON.parse(atob(b64)) as SketchDocument;
        strokes = Array.isArray(doc.strokes) ? doc.strokes : [];
        redoStack = [];
      } catch {
        strokes = [];
      }
    });
  });

  function toSvgPoint(e: PointerEvent): StrokePoint {
    const rect = svgEl!.getBoundingClientRect();
    const x = ((e.clientX - rect.left) / rect.width) * WIDTH;
    const y = ((e.clientY - rect.top) / rect.height) * HEIGHT;
    const p = e.pressure > 0 ? e.pressure : 0.5;
    return { x, y, p };
  }

  function onPointerDown(e: PointerEvent) {
    if (!svgEl) return;
    svgEl.setPointerCapture(e.pointerId);
    drawing = true;
    const pt = toSvgPoint(e);
    if (tool === 'eraser') {
      strokes = strokes.filter((s) => !pointHitsStroke(s, pt.x, pt.y));
      return;
    }
    activePoints = [pt];
  }

  function onPointerMove(e: PointerEvent) {
    if (!drawing || !svgEl) return;
    const pt = toSvgPoint(e);
    if (tool === 'eraser') {
      strokes = strokes.filter((s) => !pointHitsStroke(s, pt.x, pt.y));
      return;
    }
    activePoints = [...activePoints, pt];
  }

  function onPointerUp() {
    if (!drawing) return;
    drawing = false;
    if (tool === 'eraser' || tool === 'lasso' || activePoints.length === 0) {
      activePoints = [];
      return;
    }
    const shape = shapeSnap && tool !== 'stipple' && tool !== 'highlighter'
      ? trySnapShape(activePoints)
      : undefined;
    const stroke: SketchStroke = {
      id: `${Date.now()}-${Math.random().toString(36).slice(2, 7)}`,
      tool,
      ink,
      size,
      points: activePoints,
      shape,
    };
    strokes = [...strokes, stroke];
    redoStack = [];
    activePoints = [];
  }

  function undo() {
    if (!strokes.length) return;
    const last = strokes[strokes.length - 1];
    strokes = strokes.slice(0, -1);
    redoStack = [...redoStack, last];
  }

  function redo() {
    if (!redoStack.length) return;
    const last = redoStack[redoStack.length - 1];
    redoStack = redoStack.slice(0, -1);
    strokes = [...strokes, last];
  }

  async function saveSketch() {
    if (!store.activeNote) return;
    const doc: SketchDocument = { version: 1, width: WIDTH, height: HEIGHT, strokes };
    const b64 = btoa(JSON.stringify(doc));
    await store.addAttachment({
      filename: `sketch-${new Date().toISOString().slice(11, 19).replace(/:/g, '')}.slate0sketch`,
      kind: 'sketch',
      data_base64: b64,
    });
    store.sketchModalOpen = false;
    store.editingSketchId = null;
  }

  function close() {
    store.sketchModalOpen = false;
    store.editingSketchId = null;
  }
</script>

{#if store.sketchModalOpen}
  <div class="overlay" role="dialog" aria-label="Vector Sketch Canvas">
    <div class="sketch-shell paper-{store.activeNote?.paper_style ?? 'dot'} chassis-frame">
      <div class="sketch-head">
        <span class="font-dot title">SKETCH(0)</span>
        <span class="font-mono hint">AUTO-INVERTS INK IN DARK/LIGHT MODE</span>
        <div class="head-actions">
          <button type="button" class="pill-btn" onclick={undo} title="Undo"><Undo2 size={14} /></button>
          <button type="button" class="pill-btn" onclick={redo} title="Redo"><Redo2 size={14} /></button>
          <button type="button" class="pill-btn save-btn font-mono" onclick={saveSketch}>
            <Check size={14} /> SAVE
          </button>
          <button type="button" class="pill-btn" onclick={close} aria-label="Close"><X size={16} /></button>
        </div>
      </div>

      <div class="canvas-wrap">
        <svg
          bind:this={svgEl}
          viewBox={`0 0 ${WIDTH} ${HEIGHT}`}
          class="sketch-svg"
          role="img"
          aria-label="Vector sketching canvas"
          onpointerdown={onPointerDown}
          onpointermove={onPointerMove}
          onpointerup={onPointerUp}
          onpointercancel={onPointerUp}
        >
          {#each strokes as s (s.id)}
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
              <path
                d={strokeToPathData(s)}
                fill={resolveInkCss(s.ink)}
                opacity={s.tool === 'highlighter' ? 0.28 : 1}
              />
            {/if}
          {/each}

          {#if activePoints.length > 0 && tool !== 'eraser' && tool !== 'lasso'}
            {#if tool === 'stipple'}
              {#each activePoints.filter((_p, i) => i % 2 === 0) as pt, idx (idx)}
                <circle cx={pt.x} cy={pt.y} r={Math.max(1.2, size * 0.55 * pt.p)} fill={resolveInkCss(ink)} />
              {/each}
            {:else}
              <path
                d={strokeToPathData({ id: 'live', tool, ink, size, points: activePoints })}
                fill={resolveInkCss(ink)}
                opacity={tool === 'highlighter' ? 0.28 : 1}
              />
            {/if}
          {/if}
        </svg>
      </div>

      <div class="tool-anchor">
        <div class="tool-pill">
          <button type="button" class={['t-btn', tool === 'fineliner' && 'active']} onclick={() => (tool = 'fineliner')} title="Fineliner"><Pen size={15} /></button>
          <button type="button" class={['t-btn', tool === 'fountain' && 'active']} onclick={() => (tool = 'fountain')} title="Fountain Pen"><Feather size={15} /></button>
          <button type="button" class={['t-btn', tool === 'highlighter' && 'active']} onclick={() => (tool = 'highlighter')} title="Highlighter"><Highlighter size={15} /></button>
          <button type="button" class={['t-btn', tool === 'stipple' && 'active']} onclick={() => (tool = 'stipple')} title="Nothing Dot-Stipple Brush"><Grip size={15} /></button>
          <button type="button" class={['t-btn', tool === 'eraser' && 'active']} onclick={() => (tool = 'eraser')} title="Stroke Eraser"><Eraser size={15} /></button>
          <span class="sep"></span>
          <button type="button" class={['t-btn', shapeSnap && 'active']} onclick={() => (shapeSnap = !shapeSnap)} title="Auto-shape snap"><Shapes size={15} /></button>
          <span class="sep"></span>
          <button type="button" class={['ink-dot', ink === 'primary' && 'ring']} style="background: var(--fg-primary)" aria-label="Primary ink" onclick={() => (ink = 'primary')}></button>
          <button type="button" class={['ink-dot', ink === 'muted' && 'ring']} style="background: var(--fg-secondary)" aria-label="Muted ink" onclick={() => (ink = 'muted')}></button>
          <button type="button" class={['ink-dot', ink === 'red' && 'ring']} style="background: var(--accent-red)" aria-label="Nothing red ink" onclick={() => (ink = 'red')}></button>
        </div>
      </div>
    </div>
  </div>
{/if}

<style>
  .overlay {
    position: fixed;
    inset: 0;
    background: rgba(0, 0, 0, 0.72);
    display: flex;
    align-items: center;
    justify-content: center;
    padding: 16px;
    z-index: 70;
  }

  .sketch-shell {
    width: 100%;
    max-width: 980px;
    height: min(82vh, 660px);
    border-radius: var(--radius-lg);
    border: 1px solid var(--border-strong);
    display: flex;
    flex-direction: column;
    overflow: hidden;
    position: relative;
  }

  .sketch-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 12px 16px;
    border-bottom: 1px solid var(--border-hairline);
    background: var(--bg-surface-1);
    gap: 10px;
  }

  .title {
    font-size: 16px;
    font-weight: 700;
  }

  .hint {
    font-size: 9px;
    letter-spacing: 0.06em;
    color: var(--fg-muted);
    flex: 1;
  }

  .head-actions {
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
    display: inline-flex;
    align-items: center;
    gap: 5px;
    font-size: 10px;
  }

  .save-btn {
    background: var(--invert-bg);
    color: var(--invert-fg);
    border-color: var(--invert-bg);
    font-weight: 600;
  }

  .canvas-wrap {
    flex: 1;
    min-height: 0;
    touch-action: none;
  }

  .sketch-svg {
    width: 100%;
    height: 100%;
    display: block;
    cursor: crosshair;
  }

  .tool-anchor {
    position: absolute;
    left: 0;
    right: 0;
    bottom: 16px;
    display: flex;
    justify-content: center;
    pointer-events: none;
  }

  .tool-pill {
    pointer-events: auto;
    display: flex;
    align-items: center;
    gap: 4px;
    padding: 6px 10px;
    border-radius: var(--radius-pill);
    background: var(--bg-surface-1);
    border: 1px solid var(--border-strong);
    overflow-x: auto;
    max-width: calc(100% - 16px);
  }

  @media (max-width: 600px) {
    .sketch-shell {
      height: 90dvh;
    }
    .hint {
      display: none;
    }
    .sketch-head {
      padding: 10px 12px;
    }
  }

  .t-btn {
    width: 30px;
    height: 28px;
    border-radius: var(--radius-pill);
    display: inline-flex;
    align-items: center;
    justify-content: center;
    color: var(--fg-secondary);
  }

  .t-btn.active {
    background: var(--invert-bg);
    color: var(--invert-fg);
  }

  .sep {
    width: 1px;
    height: 16px;
    background: var(--border-hairline);
    margin: 0 3px;
  }

  .ink-dot {
    width: 18px;
    height: 18px;
    border-radius: 9999px;
    border: 1px solid var(--border-hairline);
  }

  .ink-dot.ring {
    outline: 2px solid var(--invert-bg);
    outline-offset: 2px;
  }
</style>
