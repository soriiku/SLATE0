import fs from 'node:fs';
import path from 'node:path';

const ROOT = process.cwd();
const MAIN_DIR = path.join(ROOT, 'src-tauri', 'gen', 'android', 'app', 'src', 'main');
const RES_DIR = path.join(MAIN_DIR, 'res');
const ICON_SRC_DIR = path.join(ROOT, 'src-tauri', 'icons', 'android');

if (!fs.existsSync(MAIN_DIR)) {
  console.error(`Android project not found at ${MAIN_DIR}. Run "npx tauri android init --ci" first.`);
  process.exit(1);
}

function ensureDir(dir) {
  fs.mkdirSync(dir, { recursive: true });
}

function rmIfExists(p) {
  if (fs.existsSync(p)) fs.rmSync(p, { force: true });
}

// 1. Replace Tauri's default cyan/yellow launcher icons with the SLATE(0) icon across all densities
rmIfExists(path.join(RES_DIR, 'drawable-v24', 'ic_launcher_foreground.xml'));
rmIfExists(path.join(RES_DIR, 'drawable', 'ic_launcher_background.xml'));

const densities = ['mipmap-mdpi', 'mipmap-hdpi', 'mipmap-xhdpi', 'mipmap-xxhdpi', 'mipmap-xxxhdpi'];
for (const d of densities) {
  const srcDir = path.join(ICON_SRC_DIR, d);
  const dstDir = path.join(RES_DIR, d);
  ensureDir(dstDir);
  rmIfExists(path.join(dstDir, 'ic_launcher_foreground.png'));
  for (const file of ['ic_launcher.png', 'ic_launcher_round.png']) {
    const src = path.join(srcDir, file);
    if (fs.existsSync(src)) {
      fs.copyFileSync(src, path.join(dstDir, file));
    }
  }
}

ensureDir(path.join(RES_DIR, 'values'));
fs.writeFileSync(
  path.join(RES_DIR, 'values', 'ic_launcher_background.xml'),
  `<?xml version="1.0" encoding="utf-8"?>
<resources>
    <color name="ic_launcher_background">#111111</color>
</resources>
`,
);

ensureDir(path.join(RES_DIR, 'drawable'));
// Vector foreground matching src-tauri/icons/icon.png inside Android's 66dp inner safe zone
fs.writeFileSync(
  path.join(RES_DIR, 'drawable', 'ic_launcher_foreground.xml'),
  `<?xml version="1.0" encoding="utf-8"?>
<vector xmlns:android="http://schemas.android.com/apk/res/android"
    android:width="108dp"
    android:height="108dp"
    android:viewportWidth="108"
    android:viewportHeight="108">
    <path
        android:fillColor="#00000000"
        android:strokeColor="#FFFFFF"
        android:strokeWidth="5.5"
        android:pathData="M54,33 A21,21 0 1,1 53.99,33 Z" />
    <path
        android:fillColor="#FFFFFF"
        android:pathData="M54,47.2 A6.8,6.8 0 1,1 53.99,47.2 Z" />
    <path
        android:fillColor="#D71921"
        android:pathData="M69,32.8 A6.2,6.2 0 1,1 68.99,32.8 Z" />
</vector>
`,
);

// Matching monochrome layer for Android 13+ / Nothing OS themed icons
fs.writeFileSync(
  path.join(RES_DIR, 'drawable', 'ic_launcher_monochrome.xml'),
  `<?xml version="1.0" encoding="utf-8"?>
<vector xmlns:android="http://schemas.android.com/apk/res/android"
    android:width="108dp"
    android:height="108dp"
    android:viewportWidth="108"
    android:viewportHeight="108">
    <path
        android:fillColor="#00000000"
        android:strokeColor="#FFFFFF"
        android:strokeWidth="5.5"
        android:pathData="M54,33 A21,21 0 1,1 53.99,33 Z" />
    <path
        android:fillColor="#FFFFFF"
        android:pathData="M54,47.2 A6.8,6.8 0 1,1 53.99,47.2 Z" />
    <path
        android:fillColor="#FFFFFF"
        android:pathData="M69,33.5 A5.5,5.5 0 1,1 68.99,33.5 Z" />
</vector>
`,
);

const anydpiDir = path.join(RES_DIR, 'mipmap-anydpi-v26');
ensureDir(anydpiDir);
const adaptiveIconXml = `<?xml version="1.0" encoding="utf-8"?>
<adaptive-icon xmlns:android="http://schemas.android.com/apk/res/android">
    <background android:drawable="@color/ic_launcher_background" />
    <foreground android:drawable="@drawable/ic_launcher_foreground" />
    <monochrome android:drawable="@drawable/ic_launcher_monochrome" />
</adaptive-icon>
`;
fs.writeFileSync(path.join(anydpiDir, 'ic_launcher.xml'), adaptiveIconXml);
fs.writeFileSync(path.join(anydpiDir, 'ic_launcher_round.xml'), adaptiveIconXml);

// Dark window background to eliminate white launch flash
const themeXml = `<resources xmlns:tools="http://schemas.android.com/tools">
    <style name="Theme.slate0" parent="Theme.Material3.DayNight.NoActionBar">
        <item name="android:windowBackground">#000000</item>
        <item name="android:statusBarColor">@android:color/transparent</item>
        <item name="android:navigationBarColor">@android:color/transparent</item>
    </style>
</resources>
`;
fs.writeFileSync(path.join(RES_DIR, 'values', 'themes.xml'), themeXml);
ensureDir(path.join(RES_DIR, 'values-night'));
fs.writeFileSync(path.join(RES_DIR, 'values-night', 'themes.xml'), themeXml);

// 2. Patch MainActivity.kt for safe-area insets (status bar, cutouts, nav bar, IME), dynamic theme bars, and Back button
const mainActivityPath = path.join(MAIN_DIR, 'java', 'app', 'slate0', 'notes', 'MainActivity.kt');
fs.writeFileSync(
  mainActivityPath,
  `package app.slate0.notes

import android.graphics.Color
import android.os.Bundle
import android.view.View
import android.webkit.JavascriptInterface
import android.webkit.WebView
import androidx.activity.OnBackPressedCallback
import androidx.activity.enableEdgeToEdge
import androidx.core.view.ViewCompat
import androidx.core.view.WindowInsetsCompat
import androidx.core.view.WindowInsetsControllerCompat

class MainActivity : TauriActivity() {
    private var activeWebView: WebView? = null
    private lateinit var backCallback: OnBackPressedCallback
    private val hexColorRe = Regex("^#[0-9A-Fa-f]{6}$")

    override fun onCreate(savedInstanceState: Bundle?) {
        enableEdgeToEdge()
        super.onCreate(savedInstanceState)

        applySystemBarAppearance(isDark = true, bgHex = "#000000")

        val contentView: View = findViewById(android.R.id.content)
        ViewCompat.setOnApplyWindowInsetsListener(contentView) { view, insets ->
            val bars = insets.getInsets(
                WindowInsetsCompat.Type.systemBars() or
                    WindowInsetsCompat.Type.displayCutout() or
                    WindowInsetsCompat.Type.ime()
            )
            view.setPadding(bars.left, bars.top, bars.right, bars.bottom)
            insets
        }
        ViewCompat.requestApplyInsets(contentView)

        backCallback = object : OnBackPressedCallback(true) {
            override fun handleOnBackPressed() {
                val wv = activeWebView
                if (wv == null) {
                    isEnabled = false
                    onBackPressedDispatcher.onBackPressed()
                    isEnabled = true
                    return
                }
                wv.evaluateJavascript("window.__slateHandleBack ? window.__slateHandleBack() : false") { result ->
                    if (result != "true") {
                        runOnUiThread {
                            isEnabled = false
                            onBackPressedDispatcher.onBackPressed()
                            isEnabled = true
                        }
                    }
                }
            }
        }
        onBackPressedDispatcher.addCallback(this, backCallback)
    }

    override fun onWebViewCreate(webView: WebView) {
        super.onWebViewCreate(webView)
        activeWebView = webView
        webView.addJavascriptInterface(SlateAndroidBridge(), "SlateAndroid")
    }

    private fun applySystemBarAppearance(isDark: Boolean, bgHex: String) {
        val safeHex = if (hexColorRe.matches(bgHex)) bgHex else if (isDark) "#000000" else "#FFFFFF"
        val color = Color.parseColor(safeHex)
        window.decorView.setBackgroundColor(color)
        val controller = WindowInsetsControllerCompat(window, window.decorView)
        controller.isAppearanceLightStatusBars = !isDark
        controller.isAppearanceLightNavigationBars = !isDark
    }

    inner class SlateAndroidBridge {
        @JavascriptInterface
        fun setSystemBarTheme(isDark: Boolean, bgHex: String) {
            runOnUiThread {
                applySystemBarAppearance(isDark, bgHex)
            }
        }
    }
}
`,
);

// 3. Ensure MainActivity uses adjustResize for clean IME keyboard handling
const manifestPath = path.join(MAIN_DIR, 'AndroidManifest.xml');
let manifest = fs.readFileSync(manifestPath, 'utf8');
if (!manifest.includes('android:windowSoftInputMode=')) {
  manifest = manifest.replace(
    'android:name=".MainActivity"',
    'android:name=".MainActivity"\n            android:windowSoftInputMode="adjustResize"',
  );
  fs.writeFileSync(manifestPath, manifest);
}

console.log('Patched Android project: SLATE(0) icons, edge-to-edge insets, system bar bridge, back handler, adjustResize.');
