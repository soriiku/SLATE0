<script lang="ts">
  import { onMount } from 'svelte';
  import { api } from '../api/client';
  import { store } from '../state/app.svelte';
  import type { GraphEdge, GraphNode } from '../api/types';

  interface SimNode extends GraphNode {
    x: number;
    y: number;
    vx: number;
    vy: number;
  }

  let nodes = $state<SimNode[]>([]);
  let edges = $state<GraphEdge[]>([]);
  const W = 800;
  const H = 560;

  onMount(() => {
    let raf = 0;
    let alive = true;

    void api.getGraphData().then((data) => {
      if (!alive) return;
      const count = Math.max(1, data.nodes.length);
      nodes = data.nodes.map((n, i) => {
        const angle = (i / count) * Math.PI * 2;
        const r = Math.min(180, 60 + count * 12);
        return {
          ...n,
          x: W / 2 + Math.cos(angle) * r,
          y: H / 2 + Math.sin(angle) * r,
          vx: 0,
          vy: 0,
        };
      });
      edges = data.edges;

      // Finite energy-efficient force simulation (stops completely after 120 ticks -> 0.0% idle CPU)
      let ticks = 0;
      const step = () => {
        if (!alive || ticks >= 120) return;
        ticks++;
        const byId = new Map(nodes.map((n) => [n.id, n]));
        for (let i = 0; i < nodes.length; i++) {
          for (let j = i + 1; j < nodes.length; j++) {
            const a = nodes[i];
            const b = nodes[j];
            const dx = b.x - a.x || 0.5;
            const dy = b.y - a.y || 0.5;
            const dist = Math.hypot(dx, dy) || 1;
            const rep = 1400 / (dist * dist);
            a.vx -= (dx / dist) * rep;
            a.vy -= (dy / dist) * rep;
            b.vx += (dx / dist) * rep;
            b.vy += (dy / dist) * rep;
          }
        }
        for (const e of edges) {
          const a = byId.get(e.source);
          const b = byId.get(e.target);
          if (!a || !b) continue;
          const dx = b.x - a.x;
          const dy = b.y - a.y;
          const dist = Math.hypot(dx, dy) || 1;
          const pull = (dist - 120) * 0.025;
          a.vx += (dx / dist) * pull;
          a.vy += (dy / dist) * pull;
          b.vx -= (dx / dist) * pull;
          b.vy -= (dy / dist) * pull;
        }
        for (const n of nodes) {
          n.vx += (W / 2 - n.x) * 0.006;
          n.vy += (H / 2 - n.y) * 0.006;
          n.vx *= 0.82;
          n.vy *= 0.82;
          n.x = Math.max(60, Math.min(W - 60, n.x + n.vx));
          n.y = Math.max(40, Math.min(H - 40, n.y + n.vy));
        }
        nodes = [...nodes];
        raf = requestAnimationFrame(step);
      };
      raf = requestAnimationFrame(step);
    });

    return () => {
      alive = false;
      if (raf) cancelAnimationFrame(raf);
    };
  });

  function nodePos(id: string) {
    return nodes.find((n) => n.id === id);
  }
</script>

<div class="graph-pane paper-dot">
  <header class="g-head">
    <h1 class="font-dot title">GRAPH(0)</h1>
    <span class="font-mono meta">{nodes.length} NODES • {edges.length} LINKS • CLICK NODE TO OPEN</span>
  </header>

  <svg class="graph-svg" viewBox={`0 0 ${W} ${H}`}>
    {#each edges as e, idx (idx)}
      {#if nodePos(e.source) && nodePos(e.target)}
        <line
          x1={nodePos(e.source)!.x}
          y1={nodePos(e.source)!.y}
          x2={nodePos(e.target)!.x}
          y2={nodePos(e.target)!.y}
          stroke="var(--border-strong)"
          stroke-width="1.2"
          opacity="0.7"
        />
      {/if}
    {/each}

    {#each nodes as n (n.id)}
      <!-- svelte-ignore a11y_click_events_have_key_events -->
      <!-- svelte-ignore a11y_no_static_element_interactions -->
      <g class="g-node" onclick={() => store.selectNote(n.id)}>
        <circle
          cx={n.x}
          cy={n.y}
          r={Math.min(18, 8 + n.link_count * 2.5)}
          fill={n.is_pinned ? 'var(--accent-red)' : 'var(--invert-bg)'}
          stroke="var(--bg-canvas)"
          stroke-width="2"
        />
        <text x={n.x} y={n.y + 24} text-anchor="middle" class="g-label">
          {(n.title || 'Untitled').slice(0, 22)}
        </text>
      </g>
    {/each}
  </svg>
</div>

<style>
  .graph-pane {
    flex: 1;
    height: 100%;
    display: flex;
    flex-direction: column;
    overflow: hidden;
  }

  .g-head {
    padding: 18px 24px 10px;
    border-bottom: 1px solid var(--border-hairline);
    display: flex;
    align-items: baseline;
    justify-content: space-between;
    gap: 12px;
    background: var(--bg-surface-1);
    flex-wrap: wrap;
  }

  .title {
    margin: 0;
    font-size: 20px;
    font-weight: 700;
  }

  .meta {
    font-size: 10px;
    color: var(--fg-muted);
    letter-spacing: 0.06em;
  }

  .graph-svg {
    flex: 1;
    width: 100%;
    height: 100%;
  }

  .g-node {
    cursor: pointer;
  }

  .g-label {
    font-family: var(--font-mono);
    font-size: 10px;
    fill: var(--fg-secondary);
  }
</style>
