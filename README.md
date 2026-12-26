# SLATE(0)

An industrial monochrome, local-first notes application built with Tauri v2, Rust, SQLite FTS5, and Svelte 5.

## Features

- **Document Modes (per note):** Switch any note between **Rich** (TipTap with collapsible headings, auto-sorting checklists, tables, and highlighters), **Markdown** (CodeMirror 6 with GFM, YAML frontmatter, callouts, and KaTeX), and **LaTeX** (CodeMirror 6 with offline KaTeX rendering).
- **Monochrome Themes (Dark & Light):** `OLED PURE`, `CHASSIS (3a) PRO`, `RECORDER // X`, and `E-INK PAPER`, paired with configurable paper grids and optional minimal sidebar modules.
- **Math Scratchpad:** Offline recursive-descent evaluator with cross-line variables, percentage helpers, and 2D SVG plotting.
- **Vector Sketching:** Pressure-sensitive drawing canvas (`perfect-freehand`) with shape snapping and automatic dark/light ink inversion.
- **Audio Memos & PDF Markup:** Local voice recording card, self-hosted `pdfjs-dist` viewer with non-destructive vector annotations, and full-text attachment indexing.
- **Encrypted Vault:** Per-note and vault locking powered by `Argon2id` + `XChaCha20-Poly1305` with lockout rate-limiting and FTS5 scrubbing for locked notes.
- **Cross-Device Sync & Portability:** `yrs` CRDT synchronization over local/cloud folders or Google Drive (`drive.appdata` via OAuth 2.0 PKCE `S256`), plus encrypted/unencrypted `.slate0backup` export and import.

## Supported Platforms

| Platform | Architecture | Output |
| :--- | :--- | :--- |
| macOS | Apple Silicon (`aarch64-apple-darwin`) | `.dmg` |
| Windows | x86_64 (`x86_64-pc-windows-msvc`) | `.exe`, `.msi` |
| Android | ARM64 (`aarch64-linux-android` / `arm64-v8a`) | `.apk` |

Prebuilt installers for tagged releases are built automatically via GitHub Actions and published on the [Releases](../../releases) page.

## Installation

Download the installer for your platform from the [Releases](../../releases) page. Because release binaries are currently unsigned/un-notarized, your OS may show a warning on first launch:

- **macOS (Apple Silicon):** Open the `.dmg` and drag **SLATE(0)** into **Applications**. If macOS displays `"SLATE(0)" is damaged and can't be opened`, clear the browser quarantine flag once in **Terminal**:
  ```bash
  xattr -dr com.apple.quarantine "/Applications/SLATE(0).app"
  ```
- **Windows (x86_64):** Use the `*-setup.exe` installer (recommended) or the `.msi`. If SmartScreen appears, click **More info** → **Run anyway**.
- **Android (ARM64):** Install the `.apk`, allow installs from your browser/files app if prompted, and choose **Install anyway** if Play Protect warns about an unrecognized developer certificate.

## Local Development

Prerequisites: Node.js LTS and Rust (`stable`).

```bash
npm install
npm run tauri dev
```

### Verification & Builds

```bash
npm run check
npm test
cargo test --manifest-path src-tauri/Cargo.toml --lib
npm run build
```

Platform release builds:

```bash
# macOS Apple Silicon
npm run tauri build -- --target aarch64-apple-darwin

# Windows x86_64 (run on Windows or via GitHub Actions)
npm run tauri build -- --target x86_64-pc-windows-msvc

# Android ARM64 (requires Android SDK, NDK 27, and JDK 17, or via GitHub Actions)
npx tauri android init --ci && npx tauri android build --apk --target aarch64
```

See [android-native/BUILD_TARGETS.md](android-native/BUILD_TARGETS.md) for optional Android widget and Glyph bridge files.
