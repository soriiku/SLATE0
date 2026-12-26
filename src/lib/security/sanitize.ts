import DOMPurify from 'dompurify';

const ALLOWED_URI_RE = /^(?:(?:https?|mailto):|#|\/)/i;

/**
 * Single sanctioned HTML sanitizer for ALL `{@html ...}` usage in SLATE(0).
 * Enforces strict XSS sanitization: strips scripts, iframes, objects,
 * inline event handlers, styles, and dangerous URI schemes (`javascript:`, `data:`).
 */
export function sanitizeHtml(dirty: string): string {
  return DOMPurify.sanitize(dirty, {
    ALLOWED_URI_REGEXP: ALLOWED_URI_RE,
    ALLOW_DATA_ATTR: false,
    FORBID_TAGS: ['script', 'iframe', 'object', 'embed', 'form', 'input', 'button', 'textarea', 'select', 'style', 'meta', 'link', 'base'],
    FORBID_ATTR: ['style', 'onerror', 'onload', 'onclick', 'onmouseover', 'onfocus', 'onblur', 'srcdoc'],
    ADD_ATTR: ['target', 'rel', 'aria-hidden'],
  });
}

/**
 * Escapes plain text for safe inclusion inside generated HTML strings before sanitization.
 */
export function escapeHtml(raw: string): string {
  return raw
    .replaceAll('&', '&amp;')
    .replaceAll('<', '&lt;')
    .replaceAll('>', '&gt;')
    .replaceAll('"', '&quot;')
    .replaceAll("'", '&#39;');
}
