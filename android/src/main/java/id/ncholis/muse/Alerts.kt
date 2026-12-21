package id.ncholis.muse

import android.Manifest
import android.app.*
import android.content.*
import android.content.pm.PackageManager
import android.net.Uri
import android.os.Build
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.layout.*
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.unit.dp

private const val CHANNEL = "muse_updates"
internal const val OPEN_ACTIVITY = "id.ncholis.muse.OPEN_ACTIVITY"

fun alert(context: Context, message: String, target: String? = null) {
    if (!context.getSharedPreferences("workspace", 0).getBoolean("alerts", false)) return
    val manager = context.getSystemService(NotificationManager::class.java)
    if (!manager.areNotificationsEnabled()) return
    manager.createNotificationChannel(NotificationChannel(CHANNEL, "Aktivitas Muse", NotificationManager.IMPORTANCE_DEFAULT))
    val intent = Intent(context, MainActivity::class.java).addFlags(Intent.FLAG_ACTIVITY_SINGLE_TOP)
    if (target != null) {
        intent.action = OPEN_ACTIVITY
        intent.data = Uri.Builder().scheme("muse-workspace").authority("activity").appendPath(target).build()
    }
    val open = PendingIntent.getActivity(context, 0, intent, PendingIntent.FLAG_IMMUTABLE)
    val notification = Notification.Builder(context, CHANNEL).setSmallIcon(R.drawable.logo)
        .setContentTitle("Muse Workspace").setContentText(message).setAutoCancel(true)
        .setContentIntent(open).setVisibility(Notification.VISIBILITY_PRIVATE).build()
    if (Build.VERSION.SDK_INT < 33 || context.checkSelfPermission(Manifest.permission.POST_NOTIFICATIONS) ==
        PackageManager.PERMISSION_GRANTED) manager.notify(target, 6, notification)
}

@Composable
fun AlertsSetting(prefs: SharedPreferences) {
    val context = LocalContext.current
    val manager = context.getSystemService(NotificationManager::class.java)
    var enabled by remember { mutableStateOf(prefs.getBoolean("alerts", false) && manager.areNotificationsEnabled()) }
    var blocked by remember { mutableStateOf(false) }
    DisposableEffect(context) {
        val lifecycle = (context as MainActivity).lifecycle
        val observer = androidx.lifecycle.LifecycleEventObserver { _, event ->
            if (event == androidx.lifecycle.Lifecycle.Event.ON_RESUME) {
                val allowed = manager.areNotificationsEnabled()
                enabled = allowed && prefs.getBoolean("alerts", false)
                if (allowed) blocked = false
            }
        }
        lifecycle.addObserver(observer)
        onDispose { lifecycle.removeObserver(observer) }
    }
    fun save(on: Boolean) {
        enabled = on && manager.areNotificationsEnabled()
        blocked = on && !enabled
        prefs.edit().putBoolean("alerts", enabled).apply()
    }
    val permission = rememberLauncherForActivityResult(ActivityResultContracts.RequestPermission()) {
        save(it)
        blocked = !it
    }
    Row(verticalAlignment = Alignment.CenterVertically) {
        Text("Notifikasi", Modifier.weight(1f))
        Switch(enabled, {
            if (it && Build.VERSION.SDK_INT >= 33 && !manager.areNotificationsEnabled())
                permission.launch(Manifest.permission.POST_NOTIFICATIONS)
            else save(it)
        })
    }
    Text("Balasan dan permintaan izin saat sesi chat aktif, serta hasil putaran grup.",
        style = MaterialTheme.typography.bodySmall)
    if (blocked) TextButton({
        context.startActivity(Intent(android.provider.Settings.ACTION_APP_NOTIFICATION_SETTINGS)
            .putExtra(android.provider.Settings.EXTRA_APP_PACKAGE, context.packageName))
    }) { Text("Buka izin notifikasi Android") }
    if (enabled) TextButton({ alert(context, "Notifikasi Muse aktif.") }) { Text("Uji notifikasi") }
    Spacer(Modifier.height(12.dp))
}
