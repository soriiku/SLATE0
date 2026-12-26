import { describe, expect, it } from 'vitest';
import { evaluateExpression, evaluateMathSheet } from '../lib/math/evaluator';
import { trySnapShape, pointHitsStroke } from '../lib/canvas/sketchEngine';
import { renderMarkdownSafe } from '../lib/latex/markdownRenderer';

describe('Math Notes Evaluator (CSP-safe recursive descent)', () => {
  it('evaluates arithmetic, percentages, functions, and cross-line variables', () => {
    expect(evaluateExpression('15% of 480')).toBeCloseTo(72, 6);
    expect(evaluateExpression('2^3 + sqrt(16)')).toBeCloseTo(12, 6);

    const sheet = evaluateMathSheet('rent = 1800\nutil = 240\ntotal = rent + util\nplot(sin(x))');
    expect(sheet[0].formatted).toBe('1,800');
    expect(sheet[2].formatted).toBe('2,040');
    expect(sheet[3].plotPath).toBeTruthy();
  });

  it('rejects code injection strings cleanly', () => {
    const res = evaluateMathSheet('alert(1)\nconstructor.constructor("return 1")()');
    expect(res[0].error).toBeTruthy();
    expect(res[1].error).toBeTruthy();
  });
});

describe('Sketch Engine shape-snap & hit detection', () => {
  it('snaps straight lines and detects eraser hits', () => {
    const pts = Array.from({ length: 12 }, (_, i) => ({ x: i * 10, y: 50, p: 0.5 }));
    const snapped = trySnapShape(pts);
    expect(snapped?.kind).toBe('line');

    expect(
      pointHitsStroke(
        { id: '1', tool: 'fineliner', ink: 'primary', size: 3, points: pts, shape: snapped },
        55,
        52,
      ),
    ).toBe(true);
  });

  it('snaps circles cleanly', () => {
    const pts = Array.from({ length: 24 }, (_, i) => {
      const a = (i / 23) * Math.PI * 2;
      return { x: 100 + Math.cos(a) * 50, y: 100 + Math.sin(a) * 50, p: 0.5 };
    });
    expect(trySnapShape(pts)?.kind).toBe('circle');
  });
});

describe('Markdown YAML frontmatter & Obsidian callouts XSS safety', () => {
  it('renders YAML frontmatter and callouts while stripping scripts', () => {
    const md = [
      '---',
      'author: <script>alert(1)</script>',
      'status: active',
      '---',
      '',
      '> [!WARNING] Watch Out',
      '> Check <img src=x onerror=alert(2)> safely.',
    ].join('\n');
    const html = renderMarkdownSafe(md);
    expect(html).toContain('yaml-card');
    expect(html).toContain('callout-alert');
    expect(html).not.toContain('<script');
    expect(html).not.toContain('onerror');
    const doc = new DOMParser().parseFromString(html, 'text/html');
    expect(doc.querySelectorAll('script, iframe, object, embed').length).toBe(0);
    for (const el of Array.from(doc.querySelectorAll('*'))) {
      for (const attr of Array.from(el.attributes)) {
        expect(attr.name.toLowerCase().startsWith('on')).toBe(false);
      }
    }
  });
});
