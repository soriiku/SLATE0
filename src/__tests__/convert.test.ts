import { describe, expect, it } from 'vitest';
import { markdownToRichJson, richJsonToMarkdown } from '../lib/convert/docConvert';

describe('Document conversion (Rich <-> Markdown)', () => {
  it('round-trips headings, checklists, bold text, and tables', () => {
    const md = [
      '# Spec Title',
      '',
      'Some **bold** and *italic* text.',
      '',
      '- [x] Done task',
      '- [ ] Open task',
      '',
      '| KEY | VAL |',
      '| --- | --- |',
      '| A | 1 |',
    ].join('\n');

    const richJson = markdownToRichJson(md);
    const parsed = JSON.parse(richJson);
    expect(parsed.type).toBe('doc');
    expect(parsed.content.length).toBeGreaterThanOrEqual(4);

    const backToMd = richJsonToMarkdown(richJson);
    expect(backToMd).toContain('# Spec Title');
    expect(backToMd).toContain('**bold**');
    expect(backToMd).toContain('- [x] Done task');
    expect(backToMd).toContain('- [ ] Open task');
    expect(backToMd).toContain('| KEY | VAL |');
  });

  it('drops unsafe javascript: links during markdown conversion', () => {
    const rich = JSON.parse(markdownToRichJson('[bad](javascript:alert(1))'));
    const textNode = rich.content[0].content[0];
    expect(textNode.marks).toBeUndefined();
  });
});
