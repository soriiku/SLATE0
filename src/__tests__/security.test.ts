import { describe, expect, it } from 'vitest';
import { sanitizeHtml } from '../lib/security/sanitize';
import { renderMarkdownSafe } from '../lib/latex/markdownRenderer';

describe('XSS Sanitization', () => {
  it('strips script tags and inline event handlers', () => {
    const dirty = '<p>Safe</p><script>alert(1)</script><img src="x" onerror="alert(2)">';
    const clean = sanitizeHtml(dirty);
    expect(clean).toContain('<p>Safe</p>');
    expect(clean).not.toContain('<script');
    expect(clean).not.toContain('onerror');
    expect(clean).not.toContain('alert(');
  });

  it('strips javascript: URLs and iframes', () => {
    const dirty = '<a href="javascript:alert(1)">Click</a><iframe src="https://evil.example"></iframe>';
    const clean = sanitizeHtml(dirty);
    expect(clean).not.toContain('javascript:');
    expect(clean).not.toContain('<iframe');
  });

  it('sanitizes XSS inside Markdown output while keeping KaTeX math', () => {
    const md = '# Title\n\n<script>alert("xss")</script>\n\nInline $a^2 + b^2 = c^2$ math.';
    const html = renderMarkdownSafe(md);
    expect(html).not.toContain('<script');
    expect(html).toContain('katex');
    expect(html).toContain('Title');
  });
});
