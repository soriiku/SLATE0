# SLATE(0) Cross-Platform Build Targets

Supported native build targets:

| Platform | Target Triple | Build Command |
| :--- | :--- | :--- |
| **macOS ARM64 (Apple Silicon)** | `aarch64-apple-darwin` | `npm run tauri build -- --target aarch64-apple-darwin` |
| **Windows x86_64** | `x86_64-pc-windows-msvc` | `npm run tauri build -- --target x86_64-pc-windows-msvc` (or via GitHub Actions `.github/workflows/release.yml`) |
| **Android ARM64 (`arm64-v8a`)** | `aarch64-linux-android` | `npx tauri android init --ci && npx tauri android build --apk --target aarch64` |

## Attaching Native Nothing Widgets & Glyph Bridge (Android)
After running `npm run tauri android init` on a machine with Android Studio / SDK / NDK:
1. Copy `SlateChecklistWidget.kt`, `SlateQuickVoiceWidget.kt`, `SlatePinnedNoteWidget.kt`, and `NothingGlyphBridge.kt` into `src-tauri/gen/android/app/src/main/java/app/slate0/notes/`.
2. Add Jetpack Glance dependencies (`androidx.glance:glance-appwidget`) to `src-tauri/gen/android/app/build.gradle.kts` and register the widget receivers in `AndroidManifest.xml`.
