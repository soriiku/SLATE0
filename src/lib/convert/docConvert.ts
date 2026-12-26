export interface TipTapNode {
  type: string;
  attrs?: Record<string, unknown>;
  content?: TipTapNode[];
  text?: string;
  marks?: Array<{ type: string; attrs?: Record<string, unknown> }>;
}

/**
 * Converts TipTap JSON document string (`rich`) to clean GFM Markdown (`markdown`).
 */
export function richJsonToMarkdown(rawJson: string): string {
  let doc: TipTapNode;
  try {
    doc = JSON.parse(rawJson) as TipTapNode;
  } catch {
    return rawJson;
  }
  if (!doc || !Array.isArray(doc.content)) return '';
  return doc.content.map((node) => blockToMd(node)).join('\n\n').trimEnd();
}

function blockToMd(node: TipTapNode, indent = ''): string {
  switch (node.type) {
    case 'heading': {
      const level = Math.min(Math.max(Number(node.attrs?.level ?? 1), 1), 6);
      return `${'#'.repeat(level)} ${inlineToMd(node.content)}`;
    }
    case 'paragraph':
      return inlineToMd(node.content);
    case 'blockquote':
      return (node.content ?? [])
        .map((child) => blockToMd(child))
        .join('\n')
        .split('\n')
        .map((line) => `> ${line}`)
        .join('\n');
    case 'codeBlock': {
      const lang = typeof node.attrs?.language === 'string' ? node.attrs.language : '';
      return `\`\`\`${lang}\n${inlineToMd(node.content)}\n\`\`\``;
    }
    case 'horizontalRule':
      return '---';
    case 'bulletList':
      return (node.content ?? [])
        .map((item) => listItemToMd(item, indent, '- '))
        .join('\n');
    case 'orderedList':
      return (node.content ?? [])
        .map((item, i) => listItemToMd(item, indent, `${i + 1}. `))
        .join('\n');
    case 'taskList':
      return (node.content ?? [])
        .map((item) => {
          const checked = Boolean(item.attrs?.checked);
          return listItemToMd(item, indent, checked ? '- [x] ' : '- [ ] ');
        })
        .join('\n');
    case 'table': {
      const rows = node.content ?? [];
      if (rows.length === 0) return '';
      const matrix = rows.map((row) =>
        (row.content ?? []).map((cell) =>
          (cell.content ?? [])
            .map((p) => inlineToMd(p.content))
            .join(' ')
            .replaceAll('|', '\\|')
            .trim(),
        ),
      );
      const header = `| ${matrix[0].join(' | ')} |`;
      const sep = `| ${matrix[0].map(() => '---').join(' | ')} |`;
      const body = matrix.slice(1).map((r) => `| ${r.join(' | ')} |`);
      return [header, sep, ...body].join('\n');
    }
    default:
      return inlineToMd(node.content);
  }
}

function listItemToMd(item: TipTapNode, indent: string, marker: string): string {
  const children = item.content ?? [];
  const first = children[0] ? blockToMd(children[0], indent) : '';
  const rest = children
    .slice(1)
    .map((child) => blockToMd(child, `${indent}  `))
    .filter(Boolean)
    .join('\n');
  return rest ? `${indent}${marker}${first}\n${rest}` : `${indent}${marker}${first}`;
}

function inlineToMd(nodes?: TipTapNode[]): string {
  if (!nodes) return '';
  return nodes
    .map((n) => {
      if (n.type === 'hardBreak') return '\n';
      let txt = n.text ?? '';
      for (const mark of n.marks ?? []) {
        if (mark.type === 'bold') txt = `**${txt}**`;
        else if (mark.type === 'italic') txt = `*${txt}*`;
        else if (mark.type === 'strike') txt = `~~${txt}~~`;
        else if (mark.type === 'code') txt = `\`${txt}\``;
        else if (mark.type === 'underline') txt = `<u>${txt}</u>`;
        else if (mark.type === 'link' && typeof mark.attrs?.href === 'string') {
          txt = `[${txt}](${mark.attrs.href})`;
        } else if (mark.type === 'highlight') {
          txt = `==${txt}==`;
        }
      }
      return txt;
    })
    .join('');
}

/**
 * Converts clean GFM Markdown (`markdown`) into TipTap JSON string (`rich`).
 */
export function markdownToRichJson(md: string): string {
  const lines = md.replace(/\r\n/g, '\n').split('\n');
  const content: TipTapNode[] = [];
  let i = 0;

  while (i < lines.length) {
    const line = lines[i];

    // Fenced code block
    const fence = line.match(/^```(\w*)\s*$/);
    if (fence) {
      const codeLines: string[] = [];
      i++;
      while (i < lines.length && !lines[i].startsWith('```')) {
        codeLines.push(lines[i]);
        i++;
      }
      i++; // skip closing fence
      content.push({
        type: 'codeBlock',
        attrs: { language: fence[1] || null },
        content: codeLines.length ? [{ type: 'text', text: codeLines.join('\n') }] : [],
      });
      continue;
    }

    // Blank line
    if (!line.trim()) {
      i++;
      continue;
    }

    // Horizontal rule
    if (/^(\s*[-*_]\s*){3,}$/.test(line)) {
      content.push({ type: 'horizontalRule' });
      i++;
      continue;
    }

    // Heading
    const h = line.match(/^(#{1,3})\s+(.*)$/);
    if (h) {
      content.push({
        type: 'heading',
        attrs: { level: h[1].length, collapsed: false },
        content: parseInlineMd(h[2]),
      });
      i++;
      continue;
    }

    // Blockquote
    if (line.startsWith('>')) {
      const quoteLines: string[] = [];
      while (i < lines.length && lines[i].startsWith('>')) {
        quoteLines.push(lines[i].replace(/^>\s?/, ''));
        i++;
      }
      content.push({
        type: 'blockquote',
        content: [{ type: 'paragraph', content: parseInlineMd(quoteLines.join(' ')) }],
      });
      continue;
    }

    // Task list
    if (/^-\s+\[( |x|X)\]\s+/.test(line)) {
      const items: TipTapNode[] = [];
      while (i < lines.length && /^-\s+\[( |x|X)\]\s+/.test(lines[i])) {
        const tm = lines[i].match(/^-\s+\[( |x|X)\]\s+(.*)$/)!;
        items.push({
          type: 'taskItem',
          attrs: { checked: tm[1].toLowerCase() === 'x' },
          content: [{ type: 'paragraph', content: parseInlineMd(tm[2]) }],
        });
        i++;
      }
      content.push({ type: 'taskList', content: items });
      continue;
    }

    // Bullet list
    if (/^[-*+]\s+/.test(line)) {
      const items: TipTapNode[] = [];
      while (i < lines.length && /^[-*+]\s+/.test(lines[i]) && !/^-\s+\[( |x|X)\]/.test(lines[i])) {
        items.push({
          type: 'listItem',
          content: [{ type: 'paragraph', content: parseInlineMd(lines[i].replace(/^[-*+]\s+/, '')) }],
        });
        i++;
      }
      content.push({ type: 'bulletList', content: items });
      continue;
    }

    // Ordered list
    if (/^\d+\.\s+/.test(line)) {
      const items: TipTapNode[] = [];
      while (i < lines.length && /^\d+\.\s+/.test(lines[i])) {
        items.push({
          type: 'listItem',
          content: [{ type: 'paragraph', content: parseInlineMd(lines[i].replace(/^\d+\.\s+/, '')) }],
        });
        i++;
      }
      content.push({ type: 'orderedList', content: items });
      continue;
    }

    // Table
    if (line.trim().startsWith('|') && i + 1 < lines.length && /^\|[\s:-]+\|/.test(lines[i + 1].trim())) {
      const splitRow = (r: string) =>
        r
          .trim()
          .replace(/^\|/, '')
          .replace(/\|$/, '')
          .split('|')
          .map((c) => c.trim());
      const headerCells = splitRow(line);
      i += 2; // skip header & separator
      const rows: TipTapNode[] = [
        {
          type: 'tableRow',
          content: headerCells.map((c) => ({
            type: 'tableHeader',
            content: [{ type: 'paragraph', content: parseInlineMd(c) }],
          })),
        },
      ];
      while (i < lines.length && lines[i].trim().startsWith('|')) {
        const cells = splitRow(lines[i]);
        rows.push({
          type: 'tableRow',
          content: cells.map((c) => ({
            type: 'tableCell',
            content: [{ type: 'paragraph', content: parseInlineMd(c) }],
          })),
        });
        i++;
      }
      content.push({ type: 'table', content: rows });
      continue;
    }

    // Default paragraph
    content.push({
      type: 'paragraph',
      content: parseInlineMd(line),
    });
    i++;
  }

  if (content.length === 0) {
    content.push({ type: 'paragraph' });
  }
  return JSON.stringify({ type: 'doc', content });
}

function parseInlineMd(text: string): TipTapNode[] {
  if (!text) return [];
  const nodes: TipTapNode[] = [];
  const re = /(\*\*[^*]+\*\*|\*[^*]+\*|`[^`]+`|~~[^~]+~~|==[^=]+==|\[[^\]]+\]\([^)]+\))/g;
  let last = 0;
  let m: RegExpExecArray | null;
  while ((m = re.exec(text)) !== null) {
    if (m.index > last) {
      nodes.push({ type: 'text', text: text.slice(last, m.index) });
    }
    const token = m[0];
    if (token.startsWith('**')) {
      nodes.push({ type: 'text', text: token.slice(2, -2), marks: [{ type: 'bold' }] });
    } else if (token.startsWith('~~')) {
      nodes.push({ type: 'text', text: token.slice(2, -2), marks: [{ type: 'strike' }] });
    } else if (token.startsWith('==')) {
      nodes.push({ type: 'text', text: token.slice(2, -2), marks: [{ type: 'highlight', attrs: { color: 'graphite' } }] });
    } else if (token.startsWith('*')) {
      nodes.push({ type: 'text', text: token.slice(1, -1), marks: [{ type: 'italic' }] });
    } else if (token.startsWith('`')) {
      nodes.push({ type: 'text', text: token.slice(1, -1), marks: [{ type: 'code' }] });
    } else if (token.startsWith('[')) {
      const lm = token.match(/^\[([^\]]+)\]\(([^)]+)\)$/);
      if (lm && /^(https?:|mailto:|#)/i.test(lm[2])) {
        nodes.push({ type: 'text', text: lm[1], marks: [{ type: 'link', attrs: { href: lm[2] } }] });
      } else {
        nodes.push({ type: 'text', text: token });
      }
    }
    last = re.lastIndex;
  }
  if (last < text.length) {
    nodes.push({ type: 'text', text: text.slice(last) });
  }
  return nodes;
}
