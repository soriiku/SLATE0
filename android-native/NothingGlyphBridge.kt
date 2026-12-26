package app.slate0.notes.glyph

import android.content.Context
import android.os.Build

/**
 * Optional Nothing Phone Glyph LED integration.
 * Gracefully checks device manufacturer and acts as a zero-overhead no-op on non-Nothing phones.
 */
object NothingGlyphBridge {
    fun isNothingDevice(): Boolean {
        return Build.MANUFACTURER.equals("Nothing", ignoreCase = true)
    }

    fun setRecordingIndicator(context: Context, active: Boolean) {
        if (!isNothingDevice()) return
        // Hook into official Nothing Glyph Developer Kit when bundled on-device.
        // Kept decoupled so non-Nothing Android ARM64 builds compile with zero SDK dependency.
    }
}
