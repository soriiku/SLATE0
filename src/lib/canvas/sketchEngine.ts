import { getStroke } from 'perfect-freehand';

export type SketchTool = 'fineliner' | 'fountain' | 'highlighter' | 'stipple' | 'eraser' | 'lasso';
export type InkToken = 'primary' | 'muted' | 'red';

export interface StrokePoint {
  x: number;
  y: number;
  p: number; // pressure 0..1
}

export interface SketchStroke {
  id: string;
  tool: Exclude<SketchTool, 'eraser' | 'lasso'>;
  ink: InkToken;
  size: number;
  points: StrokePoint[];
  shape?: {
    kind: 'line' | 'rect' | 'circle';
    x1: number;
    y1: number;
    x2: number;
    y2: number;
  };
}

export interface SketchDocument {
  version: 1;
  width: number;
  height: number;
  strokes: SketchStroke[];
}

export function resolveInkCss(token: InkToken): string {
  if (token === 'red') return 'var(--accent-red)';
  if (token === 'muted') return 'var(--fg-secondary)';
  return 'var(--fg-primary)'; // Automatically inverts between Dark (#FFF) and Light (#0B0B0C)!
}

export function getSvgPathFromStroke(points: number[][]): string {
  if (!points.length) return '';
  const d = points.reduce<Array<string | number>>(
    (acc, [x0, y0], i, arr) => {
      const [x1, y1] = arr[(i + 1) % arr.length];
      acc.push(x0, y0, (x0 + x1) / 2, (y0 + y1) / 2);
      return acc;
    },
    ['M', ...points[0], 'Q'],
  );
  d.push('Z');
  return d.join(' ');
}

export function strokeToPathData(stroke: SketchStroke): string {
  const input = stroke.points.map((pt) => [pt.x, pt.y, pt.p]);
  const outline = getStroke(input, {
    size: stroke.tool === 'highlighter' ? stroke.size * 3.5 : stroke.size,
    thinning: stroke.tool === 'fountain' ? 0.72 : stroke.tool === 'fineliner' ? 0.1 : 0,
    smoothing: 0.55,
    streamline: 0.5,
  });
  return getSvgPathFromStroke(outline);
}

/**
 * Simple deterministic auto-shape recognizer for GoodNotes-style shape snapping.
 * Detects straight lines, closed circles/ellipses, and closed rectangles.
 */
export function trySnapShape(points: StrokePoint[]): SketchStroke['shape'] | undefined {
  if (points.length < 6) return undefined;
  const first = points[0];
  const last = points[points.length - 1];
  const xs = points.map((p) => p.x);
  const ys = points.map((p) => p.y);
  const minX = Math.min(...xs);
  const maxX = Math.max(...xs);
  const minY = Math.min(...ys);
  const maxY = Math.max(...ys);
  const w = maxX - minX;
  const h = maxY - minY;
  const diag = Math.hypot(w, h);
  if (diag < 28) return undefined;

  const endGap = Math.hypot(last.x - first.x, last.y - first.y);

  // Straight line check
  const lineLen = endGap;
  if (lineLen > 32) {
    let maxDist = 0;
    for (const p of points) {
      const dist =
        Math.abs((last.y - first.y) * p.x - (last.x - first.x) * p.y + last.x * first.y - last.y * first.x) /
        lineLen;
      if (dist > maxDist) maxDist = dist;
    }
    if (maxDist / lineLen < 0.065) {
      return { kind: 'line', x1: first.x, y1: first.y, x2: last.x, y2: last.y };
    }
  }

  // Closed shape check (circle vs rectangle)
  if (endGap / diag < 0.28 && w > 24 && h > 24) {
    const cx = (minX + maxX) / 2;
    const cy = (minY + maxY) / 2;
    const rx = w / 2;
    const ry = h / 2;
    const ellipseErrors = points.map((p) => Math.abs(Math.hypot((p.x - cx) / rx, (p.y - cy) / ry) - 1));
    const avgEllipseErr = ellipseErrors.reduce((a, b) => a + b, 0) / ellipseErrors.length;
    if (avgEllipseErr < 0.14) {
      return { kind: 'circle', x1: minX, y1: minY, x2: maxX, y2: maxY };
    }
    // Check if points hug bounding box edges
    const boxErrors = points.map((p) =>
      Math.min(Math.abs(p.x - minX), Math.abs(p.x - maxX), Math.abs(p.y - minY), Math.abs(p.y - maxY)),
    );
    const avgBoxErr = boxErrors.reduce((a, b) => a + b, 0) / boxErrors.length;
    if (avgBoxErr / diag < 0.08) {
      return { kind: 'rect', x1: minX, y1: minY, x2: maxX, y2: maxY };
    }
  }

  return undefined;
}

export function pointHitsStroke(stroke: SketchStroke, px: number, py: number, radius = 14): boolean {
  if (stroke.shape) {
    const { x1, y1, x2, y2, kind } = stroke.shape;
    if (kind === 'line') {
      const len = Math.hypot(x2 - x1, y2 - y1) || 1;
      const d = Math.abs((y2 - y1) * px - (x2 - x1) * py + x2 * y1 - y2 * x1) / len;
      return d <= radius;
    }
    return px >= Math.min(x1, x2) - radius && px <= Math.max(x1, x2) + radius &&
           py >= Math.min(y1, y2) - radius && py <= Math.max(y1, y2) + radius;
  }
  return stroke.points.some((pt) => Math.hypot(pt.x - px, pt.y - py) <= radius + stroke.size);
}
