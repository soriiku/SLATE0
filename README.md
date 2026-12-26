# SLATE(0)

An industrial monochrome, local-first notes app for **macOS**, **Windows**, and **Android**.

[![Latest Release](https://img.shields.io/github/v/release/soriiku/SLATE0?label=release&style=flat-square&color=111111)](https://github.com/soriiku/SLATE0/releases/latest)
[![macOS ARM64](https://img.shields.io/badge/macOS-Apple%20Silicon-111111?style=flat-square)](https://github.com/soriiku/SLATE0/releases/latest)
[![Windows x86_64](https://img.shields.io/badge/Windows-x86__64-111111?style=flat-square)](https://github.com/soriiku/SLATE0/releases/latest)
[![Android ARM64](https://img.shields.io/badge/Android-ARM64-111111?style=flat-square)](https://github.com/soriiku/SLATE0/releases/latest)

---

## Download

Grab the latest build from **[GitHub Releases](https://github.com/soriiku/SLATE0/releases/latest)** or download directly:

| Platform | Architecture | Installer | Size |
| :--- | :--- | :--- | :--- |
| **macOS** | Apple Silicon (`arm64`) | [SLATE.0._0.2.0_aarch64.dmg](https://github.com/soriiku/SLATE0/releases/download/v0.2.0/SLATE.0._0.2.0_aarch64.dmg) | ~5.2 MB |
| **Windows** | x86_64 (recommended) | [SLATE.0._0.2.0_x64-setup.exe](https://github.com/soriiku/SLATE0/releases/download/v0.2.0/SLATE.0._0.2.0_x64-setup.exe) | ~4.6 MB |
| **Windows** | x86_64 (MSI) | [SLATE.0._0.2.0_x64_en-US.msi](https://github.com/soriiku/SLATE0/releases/download/v0.2.0/SLATE.0._0.2.0_x64_en-US.msi) | ~5.4 MB |
| **Android** | ARM64 (`arm64-v8a`) | [SLATE0-android-arm64.apk](https://github.com/soriiku/SLATE0/releases/download/v0.2.0/SLATE0-android-arm64.apk) | ~11.9 MB |

> Free, local-first, no account required. See [First-Time Installation](#first-time-installation) below if your OS shows an unsigned-app prompt on launch.

---

![SLATE(0) running the CHASSIS (3a) PRO dark theme](docs/screenshots/hero-chassis-dark.png)

## Screenshots

| Markdown Split + KaTeX (`OLED PURE`) | Light Mode + LaTeX (`CHASSIS (3a) PRO`) | Math Notes (`RECORDER // X`) |
| :---: | :---: | :---: |
| ![Markdown Split view with KaTeX math](docs/screenshots/markdown-math-dark.png) | ![Light mode LaTeX split view](docs/screenshots/latex-light.png) | ![Recorder X theme with Math Notes plot](docs/screenshots/recorder-math-dark.png) |

## Features

- **Per-Note Document Modes:** Switch any note between **Rich** (TipTap with collapsible headings, auto-sorting checklists, tables, and highlighters), **Markdown** (CodeMirror 6 with GFM, YAML frontmatter, callouts, checklists, and KaTeX), and **LaTeX** (CodeMirror 6 with offline KaTeX rendering).
- **4 Monochrome Themes (Dark & Light):** `OLED PURE`, `CHASSIS (3a) PRO`, `RECORDER // X`, and `E-INK PAPER`, plus configurable paper grids (`blank`, `dot`, `grid`, `lined`).
- **Minimal, Configurable Sidebar:** Starts uncluttered (`All Notes`, `Pinned`, `Folders`, `Trash`). Enable optional modules (`Daily Note`, `Smart Folders`, `Tags`, `Attachments`, `Graph View`, `Vault`) inside **Settings → Sidebar**.
- **Math Notes Scratchpad:** Offline evaluator with cross-line variables, percentage helpers (`15% of 480`), and 2D SVG plotting.
- **Vector Sketching:** Pressure-sensitive drawing canvas (`perfect-freehand`) with shape snapping and automatic dark/light ink inversion.
- **Voice Memos & PDF Markup:** Local voice recording card, self-hosted `pdfjs-dist` viewer with non-destructive vector annotations, and full-text attachment search.
- **Encrypted Vault:** Lock individual notes or the whole vault with `Argon2id` + `XChaCha20-Poly1305`, failed-attempt backoff, and FTS5 scrubbing for locked notes.
- **Sync & Portability:** Local/cloud folder sync or optional Google Drive (`drive.appdata` OAuth 2.0 PKCE `S256`) using `yrs` CRDT merging, plus encrypted/unencrypted `.slate0backup` export and import.
- **Tiny Native Footprint:** Built with Tauri v2, Rust, SQLite FTS5, and Svelte 5 (~5 MB desktop installers).

## First-Time Installation

Because release binaries are currently unsigned/un-notarized, your OS may display a warning on first launch:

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
