# Security Policy

## Architecture

SLATE(0) is local-first by default. Notes, attachments, and metadata live on your device unless you explicitly enable Folder Sync or Google Drive sync.

- **Local Storage:** SQLite database (`rusqlite` bundled) with FTS5 indexing. Locked notes are scrubbed from search indexes.
- **Vault Encryption:** Passphrase-protected vault encryption uses `Argon2id` key derivation and `XChaCha20-Poly1305` authenticated encryption, with `zeroize` memory clearing and persistent failed-attempt backoff.
- **Content Sanitization & CSP:** All rendered HTML passes through strict DOMPurify sanitization under a locked-down Tauri Content Security Policy (`withGlobalTauri: false`, `object-src 'none'`, `frame-ancestors 'none'`).
- **Attachment Validation:** Uploaded files are checked against strict magic-byte signatures and size limits.
- **Sync & OAuth:** Optional Google Drive sync uses `drive.appdata` with OAuth 2.0 PKCE (`S256`) and loopback redirect verification, restricted to allowlisted Google API hosts. Optional end-to-end encrypted sync envelopes protect deltas in transit and at rest.
- **Production Builds:** Public source maps are disabled (`sourcemap: false`) and release binaries are stripped.

## Reporting a Vulnerability

If you discover a security issue, please avoid posting exploit details publicly. Open a private security advisory through the repository's **Security** tab on GitHub with steps to reproduce and affected versions.
