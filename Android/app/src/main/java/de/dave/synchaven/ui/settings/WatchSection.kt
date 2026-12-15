package de.dave.synchaven.ui.settings

import android.Manifest
import android.app.Activity
import android.content.IntentSender
import android.content.pm.PackageManager
import android.os.Build
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.IntentSenderRequest
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.padding
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.outlined.Watch
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Icon
import androidx.compose.material3.ListItem
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import androidx.core.content.ContextCompat
import androidx.lifecycle.ViewModel
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import de.dave.synchaven.R
import de.dave.synchaven.UiText
import de.dave.synchaven.ui.common.appViewModel
import de.dave.synchaven.uiText
import de.dave.synchaven.watch.AssociatedWatch
import de.dave.synchaven.watch.BondedDevice
import de.dave.synchaven.watch.WatchLink
import de.dave.synchaven.watch.WatchRequestLog
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import java.time.ZoneId
import java.time.format.DateTimeFormatter
import java.time.format.FormatStyle
import java.util.concurrent.Executor

class WatchViewModel(private val link: WatchLink) : ViewModel() {
    private val associations = link.associations
    val watches: StateFlow<List<AssociatedWatch>> = link.watches
    val lastRequest: StateFlow<WatchRequestLog?> = link.lastRequest
    val supported get() = associations.supported

    private val _choices = MutableStateFlow<List<BondedDevice>?>(null)
    /** Bonded devices to choose the watch from, while the dialog is open */
    val choices = _choices.asStateFlow()
    private val _message = MutableStateFlow<UiText?>(null)
    /** Outcome of the last attempt to connect a watch */
    val message = _message.asStateFlow()

    /** Bluetooth permission granted: pick the watch, or connect it directly if there is only one wearable */
    fun start(associate: (BondedDevice) -> Unit) {
        _message.value = null
        link.refreshWatches()
        val devices = associations.bondedDevices()
        when {
            devices.isEmpty() -> _message.value = uiText(R.string.watch_no_bonded)
            devices.count { it.wearable } == 1 -> associate(devices.first())
            else -> _choices.value = devices
        }
    }

    fun closeChoices() {
        _choices.value = null
    }

    fun failed(reason: String) {
        _message.value = uiText(R.string.watch_connect_failed, reason)
    }

    fun permissionDenied() {
        _message.value = uiText(R.string.watch_permission_denied)
    }

    /** Asks the system to associate [device]; its consent dialog goes to [onConsent] */
    fun associate(device: BondedDevice, executor: Executor, onConsent: (IntentSender) -> Unit) {
        _message.value = null
        associations.associate(device.address, executor, onConsent, onFailure = ::failed)
    }

    /** The system's consent dialog was closed: take over what it associated */
    fun associated() {
        link.refreshWatches()
    }

    fun disconnect(watch: AssociatedWatch) {
        _message.value = null
        link.disconnect(watch)
    }
}

/**
 * Connects the watch app: the watch is associated with the app once (Android's companion device dialog), after which
 * the phone answers the watch's requests over Bluetooth while it is nearby (see [WatchLink]).
 */
@Composable
fun WatchSection() {
    val context = LocalContext.current
    val vm = appViewModel { WatchViewModel(it.watchLink) }
    val watches by vm.watches.collectAsStateWithLifecycle()
    val lastRequest by vm.lastRequest.collectAsStateWithLifecycle()
    val choices by vm.choices.collectAsStateWithLifecycle()
    val message by vm.message.collectAsStateWithLifecycle()

    val consent = rememberLauncherForActivityResult(ActivityResultContracts.StartIntentSenderForResult()) { result ->
        if (result.resultCode == Activity.RESULT_OK) vm.associated()
    }
    val associate: (BondedDevice) -> Unit = { device ->
        vm.associate(device, ContextCompat.getMainExecutor(context)) { sender ->
            consent.launch(IntentSenderRequest.Builder(sender).build())
        }
    }
    val permission = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) Manifest.permission.BLUETOOTH_CONNECT else null
    val launcher = rememberLauncherForActivityResult(ActivityResultContracts.RequestPermission()) { ok ->
        if (ok) vm.start(associate) else vm.permissionDenied()
    }
    fun connect() {
        val granted = permission == null ||
            ContextCompat.checkSelfPermission(context, permission) == PackageManager.PERMISSION_GRANTED
        if (granted) vm.start(associate) else launcher.launch(permission)
    }

    SectionTitle(stringResource(R.string.settings_watch))
    if (!vm.supported) {
        ListItem(
            leadingContent = { Icon(Icons.Outlined.Watch, null) },
            headlineContent = { Text(stringResource(R.string.watch_none)) },
            supportingContent = { Text(stringResource(R.string.watch_unsupported)) },
        )
        return
    }
    for (watch in watches) {
        ListItem(
            leadingContent = { Icon(Icons.Outlined.Watch, null) },
            headlineContent = { Text(watch.name) },
            supportingContent = {
                Column {
                    Text(lastRequestText(lastRequest))
                    if (Build.VERSION.SDK_INT < Build.VERSION_CODES.TIRAMISU) {
                        Text(stringResource(R.string.watch_foreground_only), modifier = Modifier.padding(top = 4.dp))
                    }
                }
            },
            trailingContent = { TextButton(onClick = { vm.disconnect(watch) }) { Text(stringResource(R.string.watch_disconnect)) } },
        )
    }
    if (watches.isEmpty()) {
        ListItem(
            leadingContent = { Icon(Icons.Outlined.Watch, null) },
            headlineContent = { Text(stringResource(R.string.watch_none)) },
            supportingContent = {
                Column {
                    Text(stringResource(R.string.watch_none_hint))
                    message?.let {
                        Text(it.asString(), color = MaterialTheme.colorScheme.primary, modifier = Modifier.padding(top = 4.dp))
                    }
                }
            },
            trailingContent = { TextButton(onClick = ::connect) { Text(stringResource(R.string.watch_connect)) } },
        )
    }

    choices?.let { list ->
        AlertDialog(
            onDismissRequest = vm::closeChoices,
            icon = { Icon(Icons.Outlined.Watch, null) },
            title = { Text(stringResource(R.string.watch_choose_title)) },
            text = {
                Column {
                    for (device in list) {
                        ListItem(
                            headlineContent = { Text(device.name) },
                            supportingContent = { Text(device.address) },
                            modifier = Modifier.clickable {
                                vm.closeChoices()
                                associate(device)
                            },
                        )
                    }
                }
            },
            confirmButton = {},
            dismissButton = { TextButton(onClick = vm::closeChoices) { Text(stringResource(R.string.action_cancel)) } },
        )
    }
}

@Composable
private fun lastRequestText(log: WatchRequestLog?): String {
    if (log == null) return stringResource(R.string.watch_no_request)
    val time = log.time.atZone(ZoneId.systemDefault()).format(DateTimeFormatter.ofLocalizedDateTime(FormatStyle.SHORT))
    return if (log.events != null) pluralStringResource(R.plurals.watch_last_sent, log.events, time, log.device, log.events)
    else stringResource(R.string.watch_last_failed, time, log.device, log.error.orEmpty())
}
