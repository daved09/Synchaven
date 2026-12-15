package de.dave.synchaven.wear

import android.Manifest
import android.content.pm.PackageManager
import android.net.Uri
import android.os.Build
import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.compose.setContent
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.ui.platform.LocalContext
import androidx.core.content.ContextCompat
import androidx.lifecycle.compose.LifecycleResumeEffect
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.lifecycle.viewmodel.compose.viewModel
import androidx.wear.compose.material3.AppScaffold
import androidx.wear.compose.material3.MaterialTheme
import androidx.wear.compose.navigation.SwipeDismissableNavHost
import androidx.wear.compose.navigation.composable
import androidx.wear.compose.navigation.rememberSwipeDismissableNavController
import java.time.Duration

private const val SETUP = "setup"
private const val AGENDA = "agenda"
private const val EVENT = "event"

class MainActivity : ComponentActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        setContent { MaterialTheme { App() } }
    }
}

@Composable
private fun App() {
    val agenda: AgendaViewModel = viewModel()
    val state by agenda.state.collectAsStateWithLifecycle()
    val nav = rememberSwipeDismissableNavController()
    val refresh = rememberWithBluetooth(onDenied = agenda::permissionDenied, action = agenda::refresh)
    // Not after a refusal: asking again on every resume would keep the permission dialog coming back
    val autoRefresh = { if (agenda.state.value.problem != Problem.PermissionDenied) refresh() }

    // Once the phone answered: the agenda (with the cached events from then on), without a way back to the hint
    val connected = state.loadedAt != null
    LaunchedEffect(connected) {
        val target = if (connected) AGENDA else SETUP
        if (nav.currentDestination?.route != target) nav.navigate(target) { popUpTo(0) }
    }

    AppScaffold {
        SwipeDismissableNavHost(navController = nav, startDestination = if (connected) AGENDA else SETUP) {
            composable(SETUP) {
                LifecycleResumeEffect(Unit) {
                    autoRefresh()
                    onPauseOrDispose { }
                }
                SetupScreen(state, onRetry = refresh)
            }
            composable(AGENDA) {
                LifecycleResumeEffect(Unit) {
                    if (agenda.isStale(MAX_AGE)) autoRefresh()
                    onPauseOrDispose { }
                }
                AgendaScreen(
                    state,
                    onOpen = { nav.navigate("$EVENT/${Uri.encode(it.id)}") },
                    onRefresh = refresh,
                )
            }
            composable("$EVENT/{id}") { entry ->
                val event = entry.arguments?.getString("id")?.let(agenda::event)
                EventScreen(event)
            }
        }
    }
}

/** The agenda is loaded again on resume when it is older than this */
private val MAX_AGE: Duration = Duration.ofMinutes(5)

/** Runs [action] once BLUETOOTH_CONNECT is granted (asks for it first if needed). */
@Composable
private fun rememberWithBluetooth(onDenied: () -> Unit, action: () -> Unit): () -> Unit {
    val context = LocalContext.current
    val permission = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) Manifest.permission.BLUETOOTH_CONNECT else null
    val launcher = rememberLauncherForActivityResult(ActivityResultContracts.RequestPermission()) { ok ->
        if (ok) action() else onDenied()
    }
    return {
        val granted = permission == null ||
            ContextCompat.checkSelfPermission(context, permission) == PackageManager.PERMISSION_GRANTED
        if (granted) action() else launcher.launch(permission)
    }
}
