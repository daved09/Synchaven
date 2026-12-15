package de.dave.synchaven.wear

import android.Manifest
import android.content.pm.PackageManager
import android.os.Build
import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.compose.setContent
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.core.content.ContextCompat
import androidx.wear.compose.material3.Button
import androidx.wear.compose.material3.MaterialTheme
import androidx.wear.compose.material3.Text
import kotlinx.coroutines.launch

/** Prototype screen: fetch the server address from the phone and show it. */
class MainActivity : ComponentActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        setContent { MaterialTheme { LinkScreen() } }
    }
}

@Composable
private fun LinkScreen() {
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    var busy by remember { mutableStateOf(false) }
    var result by remember { mutableStateOf<WatchLink.Result?>(null) }
    var denied by remember { mutableStateOf(false) }

    val permission = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) Manifest.permission.BLUETOOTH_CONNECT else null
    fun fetch() {
        busy = true
        result = null
        denied = false
        scope.launch {
            result = WatchLink.fetchServer(context)
            busy = false
        }
    }
    val launcher = rememberLauncherForActivityResult(ActivityResultContracts.RequestPermission()) { ok ->
        if (ok) fetch() else denied = true
    }

    Column(
        Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(horizontal = 24.dp, vertical = 32.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        Text(stringResource(R.string.link_title), style = MaterialTheme.typography.titleMedium, textAlign = TextAlign.Center)
        Text(
            when (val r = result) {
                is WatchLink.Result.Server -> stringResource(R.string.link_server, r.url, r.phone)
                WatchLink.Result.BluetoothOff -> stringResource(R.string.link_bluetooth_off)
                WatchLink.Result.NoPairedPhone -> stringResource(R.string.link_no_phone)
                is WatchLink.Result.Failed -> stringResource(R.string.link_failed, r.errors.joinToString("\n"))
                null -> stringResource(
                    when {
                        busy -> R.string.link_busy
                        denied -> R.string.link_permission_denied
                        else -> R.string.link_hint
                    }
                )
            },
            style = MaterialTheme.typography.bodySmall,
            textAlign = TextAlign.Center,
        )
        Button(
            onClick = {
                val granted = permission == null ||
                    ContextCompat.checkSelfPermission(context, permission) == PackageManager.PERMISSION_GRANTED
                if (granted) fetch() else launcher.launch(permission!!)
            },
            enabled = !busy,
        ) { Text(stringResource(R.string.link_button)) }
    }
}
