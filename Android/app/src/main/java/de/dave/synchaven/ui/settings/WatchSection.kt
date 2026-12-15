package de.dave.synchaven.ui.settings

import android.Manifest
import android.content.pm.PackageManager
import android.os.Build
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.outlined.Watch
import androidx.compose.material3.Icon
import androidx.compose.material3.ListItem
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.core.content.ContextCompat
import de.dave.synchaven.R
import de.dave.synchaven.watch.WatchLink

/**
 * Prototype: offers the server address to the watch app over Bluetooth while the switch is on and the settings
 * are open.
 */
@Composable
fun WatchSection(serverUrl: String) {
    val context = LocalContext.current
    var active by remember { mutableStateOf(false) }
    var status by remember { mutableStateOf<WatchLink.Status?>(null) }
    var denied by remember { mutableStateOf(false) }
    val permission = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) Manifest.permission.BLUETOOTH_CONNECT else null
    fun granted() = permission == null ||
        ContextCompat.checkSelfPermission(context, permission) == PackageManager.PERMISSION_GRANTED
    val launcher = rememberLauncherForActivityResult(ActivityResultContracts.RequestPermission()) { ok ->
        active = ok
        denied = !ok
    }

    LaunchedEffect(active) {
        if (!active) return@LaunchedEffect
        WatchLink.offer(context, serverUrl).collect { status = it }
    }

    SectionTitle(stringResource(R.string.settings_watch))
    ListItem(
        leadingContent = { Icon(Icons.Outlined.Watch, null) },
        headlineContent = { Text(stringResource(R.string.watch_link_title)) },
        supportingContent = {
            Text(
                when (val s = status.takeIf { active }) {
                    null -> stringResource(if (denied) R.string.watch_link_permission_denied else R.string.watch_link_summary)
                    WatchLink.Status.Unavailable -> stringResource(R.string.watch_link_unavailable)
                    WatchLink.Status.Waiting -> stringResource(R.string.watch_link_waiting)
                    is WatchLink.Status.Sent -> stringResource(R.string.watch_link_sent, s.device)
                    is WatchLink.Status.Failed -> stringResource(R.string.watch_link_failed, s.message)
                }
            )
        },
        trailingContent = {
            Switch(active, onCheckedChange = { on ->
                status = null
                denied = false
                if (on && !granted()) launcher.launch(permission!!) else active = on
            })
        },
    )
}
