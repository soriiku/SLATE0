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
 * Nothing OS–styled 4x2 Checklist Home Screen Widget (Jetpack Glance).
 * Attach to `src-tauri/gen/android/app/src/main/java/app/slate0/notes/widgets/` after `tauri android init`.
 */
class SlateChecklistWidget : GlanceAppWidget() {
    override suspend fun provideGlance(context: Context, id: GlanceId) {
        provideContent {
            ChecklistWidgetContent(context)
        }
    }
}

@Composable
private fun ChecklistWidgetContent(context: Context) {
    val launchIntent = context.packageManager.getLaunchIntentForPackage(context.packageName)
        ?: Intent()
    Column(
        modifier = GlanceModifier
            .fillMaxSize()
            .background(Color(0xFF000000))
            .padding(14.dp)
            .clickable(actionStartActivity(launchIntent)),
        verticalAlignment = Alignment.Top,
    ) {
        Text(
            text = "TODAY // SLATE(0)",
            style = TextStyle(
                color = ColorProvider(Color(0xFFFFFFFF)),
                fontWeight = FontWeight.Bold,
                fontSize = 12.sp,
            ),
        )
        Spacer(modifier = GlanceModifier.height(8.dp))
        Text(
            text = "▪ Open SLATE(0) to sync checklists",
            style = TextStyle(
                color = ColorProvider(Color(0xFFA1A1A6)),
                fontSize = 11.sp,
            ),
        )
    }
}
