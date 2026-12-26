package app.slate0.notes.widgets

import android.content.Context
import android.content.Intent
import androidx.compose.runtime.Composable
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.glance.GlanceId
import androidx.glance.GlanceModifier
import androidx.glance.action.clickable
import androidx.glance.appwidget.GlanceAppWidget
import androidx.glance.appwidget.action.actionStartActivity
import androidx.glance.appwidget.provideContent
import androidx.glance.background
import androidx.glance.layout.*
import androidx.glance.text.FontWeight
import androidx.glance.text.Text
import androidx.glance.text.TextStyle
import androidx.glance.unit.ColorProvider

/**
 * Nothing OS–styled 2x2 Pinned Note Preview Widget.
 */
class SlatePinnedNoteWidget : GlanceAppWidget() {
    override suspend fun provideGlance(context: Context, id: GlanceId) {
        provideContent {
            val prefs = context.getSharedPreferences("slate0_widget", Context.MODE_PRIVATE)
            val title = prefs.getString("pinned_title", "PINNED") ?: "PINNED"
            val snippet = prefs.getString("pinned_snippet", "Tap to open SLATE(0)") ?: ""
            val launchIntent = context.packageManager.getLaunchIntentForPackage(context.packageName) ?: Intent()

            Column(
                modifier = GlanceModifier
                    .fillMaxSize()
                    .background(Color(0xFF0B0B0C))
                    .padding(12.dp)
                    .clickable(actionStartActivity(launchIntent)),
                verticalAlignment = Alignment.Top,
            ) {
                Text(
                    text = title.uppercase(),
                    style = TextStyle(
                        color = ColorProvider(Color(0xFFFFFFFF)),
                        fontWeight = FontWeight.Bold,
                        fontSize = 11.sp,
                    ),
                )
                Spacer(modifier = GlanceModifier.height(6.dp))
                Text(
                    text = snippet,
                    style = TextStyle(
                        color = ColorProvider(Color(0xFFA1A1A6)),
                        fontSize = 10.sp,
                    ),
                )
            }
        }
    }
}
