<script lang="ts">
  import { evaluateMathSheet } from '../math/evaluator';
  import { X } from '@lucide/svelte';

  interface Props {
    onClose: () => void;
  }

  let { onClose }: Props = $props();
  let source = $state(
    `// Offline Math Notes (no eval, CSP safe)\nrent = 1800\nutilities = 240\ntotal = rent + utilities\ntax = 15% of 480\nplot(sin(x) * 0.8 + x * 0.1)`,
  );

  let results = $derived(evaluateMathSheet(source));
</script>

<section class="math-drawer" aria-label="Math Notes evaluator">
  <div class="math-head">
    <span class="font-mono math-title">Σ MATH NOTES</span>
    <span class="font-mono math-sub">LIVE VARIABLES • PLOT</span>
    <button type="button" class="close-btn" aria-label="Close Math Notes" onclick={onClose}>
      <X size={14} />
    </button>
  </div>

  <div class="math-grid">
    <textarea
      class="math-input font-mono"
      spellcheck="false"
      bind:value={source}
      placeholder="x = 12&#10;y = x * 1.15&#10;plot(x^2 - 4)"
    ></textarea>
    <div class="math-output">
      {#each results as r, i (i)}
        {#if r.plotPath}
          <div class="plot-box">
            <div class="plot-label font-mono">y = {r.plotExpr}</div>
            <svg viewBox="0 0 280 120" class="plot-svg" aria-label={`Plot of ${r.plotExpr}`}>
              <line x1="8" y1="60" x2="272" y2="60" stroke="var(--border-hairline)" stroke-width="1" stroke-dasharray="3 3" />
              <line x1="140" y1="8" x2="140" y2="112" stroke="var(--border-hairline)" stroke-width="1" stroke-dasharray="3 3" />
              <path d={r.plotPath} fill="none" stroke="var(--fg-primary)" stroke-width="1.8" />
            </svg>
          </div>
        {:else if r.error}
          <div class="out-row font-mono err">{r.error}</div>
        {:else if r.formatted !== undefined}
          <div class="out-row font-mono">
            <span class="eq-prefix">{r.variable ? `${r.variable} =` : '='}</span>
            <span class="eq-val">{r.formatted}</span>
          </div>
        {:else}
          <div class="out-row out-empty">&nbsp;</div>
        {/if}
      {/each}
    </div>
  </div>
</section>

<style>
  .math-drawer {
    border-bottom: 1px solid var(--border-hairline);
    background: var(--bg-surface-1);
    padding: 10px 20px 12px;
    flex-shrink: 0;
  }

  .math-head {
    display: flex;
    align-items: center;
    gap: 10px;
    margin-bottom: 8px;
  }

  .math-title {
    font-size: 10px;
    font-weight: 600;
    letter-spacing: 0.08em;
  }

  .math-sub {
    font-size: 9px;
    color: var(--fg-muted);
    letter-spacing: 0.06em;
    flex: 1;
  }

  .close-btn {
    color: var(--fg-muted);
    width: 24px;
    height: 24px;
    border-radius: 9999px;
    display: inline-flex;
    align-items: center;
    justify-content: center;
  }

  .close-btn:hover {
    color: var(--fg-primary);
    background: var(--bg-surface-2);
  }

  .math-grid {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 10px;
    align-items: stretch;
  }

  .math-input {
    min-height: 118px;
    resize: vertical;
    border: 1px solid var(--border-hairline);
    border-radius: var(--radius-sm);
    background: var(--bg-canvas);
    padding: 8px 10px;
    font-size: 12px;
    line-height: 1.7;
    color: var(--fg-primary);
    outline: none;
  }

  .math-output {
    border: 1px solid var(--border-hairline);
    border-radius: var(--radius-sm);
    background: var(--bg-canvas);
    padding: 8px 12px;
    overflow-y: auto;
    max-height: 220px;
  }

  .out-row {
    font-size: 12px;
    line-height: 1.7;
    display: flex;
    justify-content: flex-end;
    gap: 6px;
  }

  .out-row.err {
    color: var(--accent-red);
    font-size: 10.5px;
  }

  .out-empty {
    line-height: 1.7;
    font-size: 12px;
  }

  .eq-prefix {
    color: var(--fg-muted);
  }

  .eq-val {
    color: var(--fg-primary);
    font-weight: 600;
  }

  .plot-box {
    margin-top: 6px;
    border: 1px solid var(--border-hairline);
    border-radius: var(--radius-xs);
    padding: 6px;
    background: var(--bg-surface-1);
  }

  .plot-label {
    font-size: 9px;
    color: var(--fg-muted);
    margin-bottom: 4px;
  }

  .plot-svg {
    width: 100%;
    height: 100px;
    display: block;
  }

  @media (max-width: 720px) {
    .math-grid {
      grid-template-columns: 1fr;
    }
  }
</style>
