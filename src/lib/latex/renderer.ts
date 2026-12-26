import katex from 'katex';
import { escapeHtml, sanitizeHtml } from '../security/sanitize';

export interface LatexRenderResult {
  html: string;
  outline: Array<{ level: number; text: string; id: string }>;
}

interface MacroDef {
  name: string;
  argCount: number;
  body: string;
}

function extractBraceArg(src: string, startIdx: number): { value: string; nextIdx: number } | null {
  let i = startIdx;
  while (i < src.length && /\s/.test(src[i])) i++;
  if (src[i] !== '{') return null;
  let depth = 0;
  const contentStart = i + 1;
  for (; i < src.length; i++) {
    if (src[i] === '\\' && i + 1 < src.length) {
      i++;
      continue;
    }
    if (src[i] === '{') depth++;
    else if (src[i] === '}') {
      depth--;
      if (depth === 0) {
        return { value: src.slice(contentStart, i), nextIdx: i + 1 };
      }
    }
  }
  return null;
}

function renderKatexSafe(tex: string, displayMode: boolean): string {
  try {
    return katex.renderToString(tex.trim(), {
      displayMode,
      output: 'html',
      throwOnError: false,
      trust: false,
      strict: 'ignore',
    });
  } catch {
    return `<span class="latex-error">${escapeHtml(tex)}</span>`;
  }
}

function stripComments(src: string): string {
  return src
    .split('\n')
    .map((line) => {
      let out = '';
      for (let i = 0; i < line.length; i++) {
        if (line[i] === '\\' && i + 1 < line.length) {
          out += line[i] + line[i + 1];
          i++;
          continue;
        }
        if (line[i] === '%') break;
        out += line[i];
      }
      return out;
    })
    .join('\n');
}

function extractMacros(src: string): { cleaned: string; macros: MacroDef[] } {
  const macros: MacroDef[] = [];
  let cleaned = src;
  const re = /\\newcommand\{\\([a-zA-Z]+)\}(?:\[(\d+)\])?/g;
  let match: RegExpExecArray | null;
  const removals: Array<[number, number]> = [];
  while ((match = re.exec(src)) !== null) {
    const bodyArg = extractBraceArg(src, re.lastIndex);
    if (bodyArg) {
      macros.push({
        name: match[1],
        argCount: match[2] ? Number(match[2]) : 0,
        body: bodyArg.value,
      });
      removals.push([match.index, bodyArg.nextIdx]);
    }
  }
  for (let i = removals.length - 1; i >= 0; i--) {
    const [a, b] = removals[i];
    cleaned = cleaned.slice(0, a) + cleaned.slice(b);
  }
  return { cleaned, macros };
}

function applyMacros(tex: string, macros: MacroDef[]): string {
  let out = tex;
  for (const m of macros) {
    if (m.argCount === 0) {
      const re = new RegExp(`\\\\${m.name}(?![a-zA-Z])`, 'g');
      out = out.replace(re, () => m.body);
    } else if (m.argCount === 1) {
      const re = new RegExp(`\\\\${m.name}\\b`, 'g');
      let result = '';
      let last = 0;
      let match: RegExpExecArray | null;
      while ((match = re.exec(out)) !== null) {
        const arg = extractBraceArg(out, re.lastIndex);
        if (arg) {
          result += out.slice(last, match.index);
          result += m.body.replaceAll('#1', arg.value);
          last = arg.nextIdx;
          re.lastIndex = arg.nextIdx;
        }
      }
      result += out.slice(last);
      out = result;
    }
  }
  return out;
}

/**
 * Lightweight offline LaTeX structural + KaTeX preview renderer.
 * Supports titles, auto-numbered sections/equations, \label/\ref cross-references,
 * theorem/definition/lemma/proof environments, itemize/enumerate, tabular,
 * formatting macros, and simple \newcommand definitions.
 * ALL output is strictly escaped and passed through DOMPurify (`sanitizeHtml`).
 */
export function renderLatexSafe(rawSource: string): LatexRenderResult {
  const noComments = stripComments(rawSource.replace(/\r\n/g, '\n'));
  const { cleaned: withoutMacros, macros } = extractMacros(noComments);

  // Strip optional \documentclass / \usepackage / \begin{document} wrappers cleanly
  let body = withoutMacros
    .replace(/\\documentclass(\[[^\]]*\])?\{[^}]*\}/g, '')
    .replace(/\\usepackage(\[[^\]]*\])?\{[^}]*\}/g, '')
    .replace(/\\begin\{document\}/g, '')
    .replace(/\\end\{document\}/g, '')
    .replace(/\\maketitle/g, '');

  // Metadata
  let title = '';
  let author = '';
  let date = '';
  const extractMeta = (cmd: string, setter: (v: string) => void) => {
    const idx = body.indexOf(`\\${cmd}`);
    if (idx >= 0) {
      const arg = extractBraceArg(body, idx + cmd.length + 1);
      if (arg) {
        setter(arg.value.trim());
        body = body.slice(0, idx) + body.slice(arg.nextIdx);
      }
    }
  };
  extractMeta('title', (v) => (title = v));
  extractMeta('author', (v) => (author = v));
  extractMeta('date', (v) => (date = v));

  // First pass: register equation labels & numbers for \ref{}
  const labelMap = new Map<string, number>();
  let preEqNum = 0;
  body.replace(
    /\\begin\{(equation|align|gather)\}([\s\S]*?)\\end\{\1\}/g,
    (_m, _env: string, inner: string) => {
      preEqNum++;
      const lbl = inner.match(/\\label\{([^}]+)\}/);
      if (lbl) labelMap.set(lbl[1].trim(), preEqNum);
      return _m;
    },
  );

  // Expand user macros once
  body = applyMacros(body, macros);

  const outline: Array<{ level: number; text: string; id: string }> = [];
  const katexTokens: string[] = [];
  const stashKatex = (tex: string, displayMode: boolean) => {
    const token = `@@SLATE_KATEX_${katexTokens.length}@@`;
    katexTokens.push(renderKatexSafe(tex, displayMode));
    return token;
  };
  let htmlParts: string[] = [];

  if (title || author || date) {
    htmlParts.push('<div class="latex-doc-header">');
    if (title) htmlParts.push(`<h1 class="latex-doc-title">${formatInlineLatex(title, labelMap, stashKatex)}</h1>`);
    const meta = [author, date].filter(Boolean).map((x) => escapeHtml(x)).join(' &bull; ');
    if (meta) htmlParts.push(`<div class="latex-doc-meta">${meta}</div>`);
    htmlParts.push('</div>');
  }

  let sec = 0;
  let subsec = 0;
  let subsubsec = 0;
  let eqNum = 0;

  // Tokenize block environments, display math, and section commands
  const blockRe =
    /(\\begin\{(equation\*?|align\*?|gather\*?|theorem|lemma|definition|proof|itemize|enumerate|tabular)\}(?:\{[^}]*\})?[\s\S]*?\\end\{\2\}|\$\$[\s\S]*?\$\$|\\\[[\s\S]*?\\\]|\\(section|subsection|subsubsection)\*?\{[^}]*\})/g;

  const emitParagraphs = (chunk: string) => {
    const paras = chunk.split(/\n{2,}/).map((p) => p.trim()).filter(Boolean);
    for (const p of paras) {
      htmlParts.push(`<p>${formatInlineLatex(p, labelMap, stashKatex)}</p>`);
    }
  };

  let cursor = 0;
  let m: RegExpExecArray | null;
  while ((m = blockRe.exec(body)) !== null) {
    if (m.index > cursor) {
      emitParagraphs(body.slice(cursor, m.index));
    }
    const token = m[0];
    if (token.startsWith('\\section') || token.startsWith('\\subsection') || token.startsWith('\\subsubsection')) {
      const sm = token.match(/^\\(section|subsection|subsubsection)(\*)?\{([^}]*)\}$/);
      if (sm) {
        const kind = sm[1];
        const starred = Boolean(sm[2]);
        const headingText = sm[3].trim();
        let prefix = '';
        let level = 1;
        if (kind === 'section') {
          level = 1;
          if (!starred) {
            sec++;
            subsec = 0;
            subsubsec = 0;
            prefix = `${sec}. `;
          }
        } else if (kind === 'subsection') {
          level = 2;
          if (!starred) {
            subsec++;
            subsubsec = 0;
            prefix = `${sec}.${subsec} `;
          }
        } else {
          level = 3;
          if (!starred) {
            subsubsec++;
            prefix = `${sec}.${subsec}.${subsubsec} `;
          }
        }
        const id = `sec-${outline.length + 1}`;
        outline.push({ level, text: `${prefix}${headingText}`, id });
        const tag = level === 1 ? 'h2' : level === 2 ? 'h3' : 'h4';
        htmlParts.push(`<${tag} id="${id}">${escapeHtml(prefix)}${formatInlineLatex(headingText, labelMap, stashKatex)}</${tag}>`);
      }
    } else if (token.startsWith('$$') || token.startsWith('\\[')) {
      const inner = token.startsWith('$$') ? token.slice(2, -2) : token.slice(2, -2);
      htmlParts.push(`<div class="latex-eq-row"><div>${stashKatex(inner, true)}</div><span></span></div>`);
    } else {
      const envMatch = token.match(/^\\begin\{([a-z*]+)\}(?:\{([^}]*)\})?([\s\S]*?)\\end\{\1\}$/);
      if (envMatch) {
        const env = envMatch[1];
        const inner = envMatch[3].trim();
        if (env === 'equation' || env === 'equation*' || env === 'align' || env === 'align*' || env === 'gather' || env === 'gather*') {
          const numbered = !env.endsWith('*');
          const cleanTex = inner.replace(/\\label\{[^}]+\}/g, '').trim();
          const wrapped = env.startsWith('align')
            ? `\\begin{aligned}${cleanTex}\\end{aligned}`
            : env.startsWith('gather')
              ? `\\begin{gathered}${cleanTex}\\end{gathered}`
              : cleanTex;
          if (numbered) eqNum++;
          htmlParts.push(
            `<div class="latex-eq-row"><div>${stashKatex(wrapped, true)}</div><span class="latex-eq-num">${numbered ? `(${eqNum})` : ''}</span></div>`,
          );
        } else if (env === 'theorem' || env === 'lemma' || env === 'definition' || env === 'proof') {
          htmlParts.push(
            `<div class="latex-env-box"><div class="latex-env-label">${escapeHtml(env)}</div><div>${formatInlineLatex(inner, labelMap, stashKatex)}</div></div>`,
          );
        } else if (env === 'itemize' || env === 'enumerate') {
          const tag = env === 'itemize' ? 'ul' : 'ol';
          const items = inner
            .split(/\\item\b/)
            .map((x) => x.trim())
            .filter(Boolean);
          htmlParts.push(
            `<${tag}>${items.map((it) => `<li>${formatInlineLatex(it, labelMap, stashKatex)}</li>`).join('')}</${tag}>`,
          );
        } else if (env === 'tabular') {
          const rows = inner
            .replace(/\\hline/g, '')
            .split(/\\\\/)
            .map((r) => r.trim())
            .filter(Boolean);
          const tableHtml = rows
            .map((r, ri) => {
              const cells = r.split('&').map((c) => c.trim());
              const cellTag = ri === 0 ? 'th' : 'td';
              return `<tr>${cells.map((c) => `<${cellTag}>${formatInlineLatex(c, labelMap, stashKatex)}</${cellTag}>`).join('')}</tr>`;
            })
            .join('');
          htmlParts.push(`<table>${tableHtml}</table>`);
        }
      }
    }
    cursor = blockRe.lastIndex;
  }

  if (cursor < body.length) {
    emitParagraphs(body.slice(cursor));
  }

  // Strictly sanitize all non-math HTML first, then restore trust:false KaTeX layout HTML
  const sanitized = sanitizeHtml(htmlParts.join('\n')).replace(
    /@@SLATE_KATEX_(\d+)@@/g,
    (_m, idx: string) => katexTokens[Number(idx)] ?? '',
  );
  return { html: sanitized, outline };
}

function formatInlineLatex(
  raw: string,
  labelMap: Map<string, number>,
  stashKatex: (tex: string, displayMode: boolean) => string,
): string {
  // Extract inline math `$...$` and `\(...\)`
  let s = raw.replace(/\\\(([\s\S]*?)\\\)/g, (_m, tex: string) => stashKatex(tex, false));
  s = s.replace(/\$([^\n$]+?)\$/g, (_m, tex: string) => stashKatex(tex, false));

  // Escape everything else strictly BEFORE applying known safe tags
  s = escapeHtml(s);

  // Safe inline commands
  s = s.replace(/\\textbf\{([^}]*)\}/g, '<strong>$1</strong>');
  s = s.replace(/\\(?:textit|emph)\{([^}]*)\}/g, '<em>$1</em>');
  s = s.replace(/\\texttt\{([^}]*)\}/g, '<code>$1</code>');
  s = s.replace(/\\underline\{([^}]*)\}/g, '<u>$1</u>');
  s = s.replace(/\\ref\{([^}]+)\}/g, (_m, key: string) => {
    const num = labelMap.get(key.trim());
    return num !== undefined ? `<strong>${num}</strong>` : `[?]`;
  });
  s = s.replace(/\\eqref\{([^}]+)\}/g, (_m, key: string) => {
    const num = labelMap.get(key.trim());
    return num !== undefined ? `<strong>(${num})</strong>` : `(?)`;
  });
  s = s.replace(/\\\\/g, '<br />');
  s = s.replace(/\[\[([^\[\]|#]{1,120})\]\]/g, '<span class="wiki-link-chip">[[$1]]</span>');

  return s;
}
