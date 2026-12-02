package de.dave.synchaven.ui.common

import androidx.compose.material3.SnackbarDuration
import androidx.compose.material3.SnackbarHostState
import androidx.compose.material3.SnackbarResult
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.ui.platform.LocalResources
import de.dave.synchaven.UiText
import kotlinx.coroutines.channels.Channel
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.receiveAsFlow

/** A snackbar message, optionally with a button (e.g. "Undo") that runs [onAction]. */
data class UiMessage(val text: UiText, val action: UiText? = null, val onAction: () -> Unit = {})

/** One-time messages from a ViewModel to the UI, shown as a snackbar. */
class UiMessages {
    private val channel = Channel<UiMessage>(Channel.BUFFERED)
    val flow: Flow<UiMessage> = channel.receiveAsFlow()

    fun send(message: UiText) {
        channel.trySend(UiMessage(message))
    }

    /** Message with a button: [onAction] runs when it is tapped before the snackbar disappears. */
    fun send(message: UiText, action: UiText, onAction: () -> Unit) {
        channel.trySend(UiMessage(message, action, onAction))
    }
}

@Composable
fun CollectMessages(messages: Flow<UiMessage>, snackbar: SnackbarHostState) {
    val resources = LocalResources.current
    LaunchedEffect(messages) {
        messages.collect { m ->
            val result = snackbar.showSnackbar(
                m.text.resolve(resources),
                actionLabel = m.action?.resolve(resources),
                duration = if (m.action != null) SnackbarDuration.Long else SnackbarDuration.Short,
            )
            if (result == SnackbarResult.ActionPerformed) m.onAction()
        }
    }
}
