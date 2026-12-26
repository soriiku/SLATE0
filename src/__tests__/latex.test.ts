import { describe, expect, it } from 'vitest';
import { renderLatexSafe } from '../lib/latex/renderer';

describe('Offline LaTeX renderer', () => {
  it('renders titles, numbered sections, equations, and \\ref cross-references', () => {
    const src = String.raw`
\title{Optics Note}
\author{SLATE Lab}
\section{Wave Equation}
See Eq. \ref{eq:wave}.
\begin{equation}\label{eq:wave}
\frac{\partial^2 u}{\partial t^2} = c^2 \nabla^2 u
\end{equation}
\subsection{Summary}
\begin{definition}
Coherent waves keep constant phase.
\end{definition}
`;
    const res = renderLatexSafe(src);
    expect(res.html).toContain('Optics Note');
    expect(res.html).toContain('1. Wave Equation');
    expect(res.html).toContain('1.1 Summary');
    expect(res.html).toContain('(1)');
    expect(res.html).toContain('<strong>1</strong>');
    expect(res.html).toContain('katex');
    expect(res.outline.length).toBe(2);
  });

  it('expands simple \\newcommand macros', () => {
    const src = String.raw`
\newcommand{\RR}{\mathbb{R}}
Let $x \in \RR$.
`;
    const res = renderLatexSafe(src);
    expect(res.html).toContain('katex');
  });

  it('neutralizes XSS payloads embedded inside LaTeX source', () => {
    const src = String.raw`
\section{Test <script>alert(1)</script>}
<img src=x onerror=alert(2)>
`;
    const res = renderLatexSafe(src);
    expect(res.html).not.toContain('<script');
    expect(res.html).not.toContain('<img');
    // Escaped harmless text is safe — parse into DOM and confirm zero executable nodes or on* attributes
    const doc = new DOMParser().parseFromString(res.html, 'text/html');
    expect(doc.querySelectorAll('script, img, iframe, object, embed').length).toBe(0);
    for (const el of Array.from(doc.querySelectorAll('*'))) {
      for (const attr of Array.from(el.attributes)) {
        expect(attr.name.toLowerCase().startsWith('on')).toBe(false);
      }
    }
  });
});
