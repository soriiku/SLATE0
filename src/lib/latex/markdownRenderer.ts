import { marked } from 'marked';
import katex from 'katex';
import { escapeHtml, sanitizeHtml } from '../security/sanitize';

marked.setOptions({
  gfm: true,
  breaks: true,
});

/**
 * Safely renders GFM Markdown with:
 * - Obsidian YAML frontmatter header cards (`---`)
 * - Obsidian Callouts (`> [!NOTE]`, `> [!TIP]`, `> [!WARNING]`, `> [!IMPORTANT]`)
 * - Inline `$...$` and block `$$...$$` KaTeX math
 * - Highlight `==text==` and `[[Wiki-Links]]`
 * ALL final HTML output is strictly passed through `sanitizeHtml()` (DOMPurify).
 */
export function renderMarkdownSafe(raw: string): string {
  let frontmatterHtml = '';
  let body = raw.replace(/\r\n/g, '\n');

  // Parse leading YAML frontmatter cleanly
  const fmMatch = body.match(/^---\n([\s\S]*?)\n---\n?/);
  if (fmMatch) {
    const pairs = fmMatch[1]
      .split('\n')
      .map((l) => l.match(/^([a-zA-Z0-9_-]+):\s*(.*)$/))
      .filter((m): m is RegExpMatchArray => Boolean(m));
    if (pairs.length > 0) {
      frontmatterHtml = `<div class="yaml-card">${pairs
        .map(
          (p) =>
            `<div class="yaml-row"><span class="yaml-key">${escapeHtml(p[1])}</span><span class="yaml-val">${escapeHtml(p[2])}</span></div>`,
        )
        .join('')}</div>`;
      body = body.slice(fmMatch[0].length);
    }
  }

  const mathTokens: string[] = [];
  const stash = (tex: string, displayMode: boolean) => {
    let rendered: string;
    try {
      rendered = katex.renderToString(tex.trim(), {
        displayMode,
        output: 'html',
        throwOnError: false,
        trust: false,
        strict: 'ignore',
      });
    } catch {
      rendered = `<span class="latex-error">Math error</span>`;
    }
    const token = `@@SLATE_MATH_${mathTokens.length}@@`;
    mathTokens.push(rendered);
    return token;
  };

  // Preserve fenced/inline code blocks from math & callout replacement
  const codeTokens: string[] = [];
  const withoutCode = body.replace(/(```[\s\S]*?```|`[^`\n]+`)/g, (m) => {
    const token = `@@SLATE_CODE_${codeTokens.length}@@`;
    codeTokens.push(m);
    return token;
  });

  // Block math $$...$$
  let processed = withoutCode.replace(/\$\$([\s\S]+?)\$\$/g, (_m, tex: string) => stash(tex, true));
  // Inline math $...$
  processed = processed.replace(/(^|[^\\$])\$([^\s$](?:[^$\n]*?[^\s$])?)\$(?!\d)/g, (_m, pre: string, tex: string) => {
    return `${pre}${stash(tex, false)}`;
  });

  // Restore code blocks before Markdown parse
  processed = processed.replace(/@@SLATE_CODE_(\d+)@@/g, (_m, idx: string) => codeTokens[Number(idx)] ?? '');

  // Highlight ==text== safely
  processed = processed.replace(/==([^=\n]+)==/g, '<mark>$1</mark>');

  let html = marked.parse(processed, { async: false }) as string;

  // Upgrade Obsidian callout blockquotes (`> [!NOTE] ...`)
  html = html.replace(
    /<blockquote>\s*<p>\[!(NOTE|TIP|WARNING|IMPORTANT|CAUTION)\](?:[ \t]*([^\n<]*))?(?:<br\s*\/?>|\n)?([\s\S]*?)<\/blockquote>/gi,
    (_m, kind: string, title: string | undefined, rest: string) => {
      const upper = kind.toUpperCase();
      const label = title?.trim() ? escapeHtml(title.trim()) : upper;
      const isAlert = upper === 'WARNING' || upper === 'CAUTION' || upper === 'IMPORTANT';
      return `<div class="callout-box ${isAlert ? 'callout-alert' : ''}"><div class="callout-title">${label}</div><div class="callout-body"><p>${rest}</div></div>`;
    },
  );

  // Replace GFM task-list <input type="checkbox"> with safe monochrome spans before DOMPurify strips <input>
  html = html.replace(
    /<li>\s*<input\s+([^>]*type="checkbox"[^>]*)>\s*/gi,
    (_m, attrs: string) => {
      const checked = /\bchecked\b/i.test(attrs);
      return `<li class="md-task-item"><span class="md-cb${checked ? ' md-cb-checked' : ''}" aria-hidden="true"></span>`;
    },
  );

  // Convert [[Wiki-Links]] cleanly
  html = html.replace(/\[\[([^\[\]|#]{1,120})(?:\|([^\[\]]+))?\]\]/g, (_m, target: string, label?: string) => {
    const safeLabel = escapeHtml(label ?? target);
    return `<span class="wiki-link-chip">[[${safeLabel}]]</span>`;
  });

  // Strictly sanitize all non-math HTML first, then restore trust:false KaTeX layout HTML
  const sanitized = sanitizeHtml(frontmatterHtml + html);
  return sanitized.replace(/@@SLATE_MATH_(\d+)@@/g, (_m, idx: string) => mathTokens[Number(idx)] ?? '');
}
