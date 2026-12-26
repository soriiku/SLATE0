/**
 * Safe Offline Math Notes Evaluator (Recursive Descent — ZERO eval / new Function).
 * 100% compatible with strict `script-src 'self'` CSP.
 * Supports arithmetic, variables, `15% of 480`, functions, constants, and 2D SVG plot paths.
 */

export interface MathLineResult {
  line: string;
  variable?: string;
  value?: number;
  formatted?: string;
  plotExpr?: string;
  plotPath?: string;
  error?: string;
}

const CONSTANTS: Record<string, number> = {
  pi: Math.PI,
  e: Math.E,
  tau: Math.PI * 2,
};

const FUNCTIONS: Record<string, (...args: number[]) => number> = {
  sqrt: (x) => Math.sqrt(x),
  abs: (x) => Math.abs(x),
  sin: (x) => Math.sin(x),
  cos: (x) => Math.cos(x),
  tan: (x) => Math.tan(x),
  asin: (x) => Math.asin(x),
  acos: (x) => Math.acos(x),
  atan: (x) => Math.atan(x),
  ln: (x) => Math.log(x),
  log: (x) => Math.log10(x),
  exp: (x) => Math.exp(x),
  floor: (x) => Math.floor(x),
  ceil: (x) => Math.ceil(x),
  round: (x) => Math.round(x),
  min: (...a) => Math.min(...a),
  max: (...a) => Math.max(...a),
  pow: (a, b) => Math.pow(a, b),
};

class Parser {
  private pos = 0;
  private src: string;
  private vars: Map<string, number>;

  constructor(src: string, vars: Map<string, number>) {
    this.src = src;
    this.vars = vars;
  }

  parse(): number {
    const val = this.parseAddSub();
    this.skipWs();
    if (this.pos < this.src.length) {
      throw new Error('Unexpected syntax');
    }
    return val;
  }

  private skipWs() {
    while (this.pos < this.src.length && /\s/.test(this.src[this.pos])) this.pos++;
  }

  private peek(): string {
    this.skipWs();
    return this.src[this.pos] ?? '';
  }

  private parseAddSub(): number {
    let left = this.parseMulDiv();
    while (true) {
      const ch = this.peek();
      if (ch === '+') {
        this.pos++;
        left += this.parseMulDiv();
      } else if (ch === '-') {
        this.pos++;
        left -= this.parseMulDiv();
      } else {
        break;
      }
    }
    return left;
  }

  private parseMulDiv(): number {
    let left = this.parsePow();
    while (true) {
      const ch = this.peek();
      if (ch === '*') {
        this.pos++;
        left *= this.parsePow();
      } else if (ch === '/') {
        this.pos++;
        const rhs = this.parsePow();
        if (rhs === 0) throw new Error('Divide by zero');
        left /= rhs;
      } else if (ch === '%') {
        this.pos++;
        left %= this.parsePow();
      } else if (ch === '(' || /[a-zA-Z]/.test(ch)) {
        // Implicit multiplication (e.g., 2x, 3(4+1))
        left *= this.parsePow();
      } else {
        break;
      }
    }
    return left;
  }

  private parsePow(): number {
    const base = this.parseUnary();
    if (this.peek() === '^') {
      this.pos++;
      const exp = this.parsePow(); // right-associative
      return Math.pow(base, exp);
    }
    return base;
  }

  private parseUnary(): number {
    const ch = this.peek();
    if (ch === '-') {
      this.pos++;
      return -this.parseUnary();
    }
    if (ch === '+') {
      this.pos++;
      return this.parseUnary();
    }
    return this.parsePrimary();
  }

  private parsePrimary(): number {
    const ch = this.peek();
    if (ch === '(') {
      this.pos++;
      const val = this.parseAddSub();
      if (this.peek() !== ')') throw new Error('Missing )');
      this.pos++;
      return val;
    }

    if (/[0-9.]/.test(ch)) {
      const start = this.pos;
      while (this.pos < this.src.length && /[0-9.]/.test(this.src[this.pos])) this.pos++;
      const num = Number(this.src.slice(start, this.pos));
      if (!Number.isFinite(num)) throw new Error('Invalid number');
      return num;
    }

    if (/[a-zA-Z_]/.test(ch)) {
      const start = this.pos;
      while (this.pos < this.src.length && /[a-zA-Z0-9_]/.test(this.src[this.pos])) this.pos++;
      const ident = this.src.slice(start, this.pos);
      const lower = ident.toLowerCase();

      if (this.peek() === '(') {
        const fn = FUNCTIONS[lower];
        if (!fn) throw new Error(`Unknown function: ${ident}`);
        this.pos++;
        const args: number[] = [];
        if (this.peek() !== ')') {
          args.push(this.parseAddSub());
          while (this.peek() === ',') {
            this.pos++;
            args.push(this.parseAddSub());
          }
        }
        if (this.peek() !== ')') throw new Error('Missing )');
        this.pos++;
        return fn(...args);
      }

      if (this.vars.has(ident)) return this.vars.get(ident)!;
      if (CONSTANTS[lower] !== undefined) return CONSTANTS[lower];
      throw new Error(`Unknown symbol: ${ident}`);
    }

    throw new Error('Expected expression');
  }
}

export function evaluateExpression(expr: string, vars: Map<string, number> = new Map()): number {
  // Rewrite "X% of Y" safely
  const rewritten = expr.replace(
    /(\d+(?:\.\d+)?)\s*%\s+of\s+([^\n]+)/gi,
    (_m, pct: string, rhs: string) => `(${pct} / 100) * (${rhs})`,
  );
  return new Parser(rewritten, vars).parse();
}

export function formatMathNumber(n: number): string {
  if (!Number.isFinite(n)) return 'NaN';
  if (Math.abs(n) < 1e-12) return '0';
  if (Number.isInteger(n) && Math.abs(n) < 1e12) return n.toLocaleString('en-US');
  return Number(n.toPrecision(8)).toString();
}

export function buildSvgPlotPath(
  expr: string,
  baseVars: Map<string, number>,
  xMin = -10,
  xMax = 10,
  width = 280,
  height = 120,
): string {
  const samples = 140;
  const pts: Array<{ x: number; y: number }> = [];
  for (let i = 0; i <= samples; i++) {
    const x = xMin + (i / samples) * (xMax - xMin);
    const localVars = new Map(baseVars);
    localVars.set('x', x);
    try {
      const y = evaluateExpression(expr, localVars);
      if (Number.isFinite(y) && Math.abs(y) < 1e6) {
        pts.push({ x, y });
      }
    } catch {
      // skip invalid sample
    }
  }
  if (pts.length < 2) return '';
  let yMin = Math.min(...pts.map((p) => p.y));
  let yMax = Math.max(...pts.map((p) => p.y));
  if (Math.abs(yMax - yMin) < 1e-6) {
    yMin -= 1;
    yMax += 1;
  }
  const pad = 8;
  return pts
    .map((p, idx) => {
      const sx = pad + ((p.x - xMin) / (xMax - xMin)) * (width - pad * 2);
      const sy = height - pad - ((p.y - yMin) / (yMax - yMin)) * (height - pad * 2);
      return `${idx === 0 ? 'M' : 'L'}${sx.toFixed(1)},${sy.toFixed(1)}`;
    })
    .join(' ');
}

export function evaluateMathSheet(source: string): MathLineResult[] {
  const vars = new Map<string, number>();
  const lines = source.replace(/\r\n/g, '\n').split('\n');
  const results: MathLineResult[] = [];

  for (const rawLine of lines) {
    const line = rawLine.trim();
    if (!line || line.startsWith('//') || line.startsWith('#')) {
      results.push({ line: rawLine });
      continue;
    }

    // Plot statement: plot(expr) or y = expr
    const plotMatch = line.match(/^plot\((.+)\)$/i) ?? line.match(/^y\s*=\s*(.+)$/i);
    if (plotMatch && /\bx\b/.test(plotMatch[1])) {
      const expr = plotMatch[1].trim();
      const path = buildSvgPlotPath(expr, vars);
      results.push({
        line: rawLine,
        plotExpr: expr,
        plotPath: path || undefined,
        error: path ? undefined : 'Cannot plot expression',
      });
      continue;
    }

    // Variable assignment: name = expr
    const assignMatch = line.match(/^([a-zA-Z_][a-zA-Z0-9_]*)\s*=\s*(.+?)\s*=?$/);
    if (assignMatch) {
      const [, name, rhs] = assignMatch;
      try {
        const val = evaluateExpression(rhs, vars);
        vars.set(name, val);
        results.push({ line: rawLine, variable: name, value: val, formatted: formatMathNumber(val) });
      } catch (e) {
        results.push({ line: rawLine, error: e instanceof Error ? e.message : 'Error' });
      }
      continue;
    }

    // Plain expression (with optional trailing `=`)
    const expr = line.replace(/=\s*$/, '').trim();
    try {
      const val = evaluateExpression(expr, vars);
      results.push({ line: rawLine, value: val, formatted: formatMathNumber(val) });
    } catch (e) {
      results.push({ line: rawLine, error: e instanceof Error ? e.message : 'Error' });
    }
  }

  return results;
}
