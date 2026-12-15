package de.dave.synchaven.wear

import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.wear.compose.foundation.lazy.TransformingLazyColumn
import androidx.wear.compose.foundation.lazy.rememberTransformingLazyColumnState
import androidx.wear.compose.material3.Button
import androidx.wear.compose.material3.CircularProgressIndicator
import androidx.wear.compose.material3.ListHeader
import androidx.wear.compose.material3.MaterialTheme
import androidx.wear.compose.material3.ScreenScaffold
import androidx.wear.compose.material3.Text

/** Until the phone answered for the first time: how to connect the watch on the phone, and "Try again". */
@Composable
fun SetupScreen(state: AgendaState, onRetry: () -> Unit) {
    val listState = rememberTransformingLazyColumnState()
    ScreenScaffold(scrollState = listState) { padding ->
        TransformingLazyColumn(state = listState, contentPadding = padding) {
            item { ListHeader { Text(stringResource(R.string.setup_title), textAlign = TextAlign.Center) } }
            if (state.loading) {
                item { CenteredText(stringResource(R.string.setup_connecting)) }
                item { CircularProgressIndicator(Modifier.padding(8.dp)) }
                return@TransformingLazyColumn
            }
            state.problem?.takeIf { it != Problem.PhoneNotReady }?.let { problem ->
                item { CenteredText(problemText(problem)) }
            }
            item { CenteredText(stringResource(R.string.setup_hint), small = state.problem != null && state.problem != Problem.PhoneNotReady) }
            item {
                Button(onClick = onRetry, modifier = Modifier.fillMaxWidth()) {
                    Text(stringResource(R.string.setup_retry))
                }
            }
        }
    }
}

@Composable
internal fun problemText(problem: Problem): String = when (problem) {
    Problem.BluetoothOff -> stringResource(R.string.problem_bluetooth_off)
    Problem.NoPhone -> stringResource(R.string.problem_no_phone)
    Problem.PermissionDenied -> stringResource(R.string.problem_permission_denied)
    Problem.PhoneNotReady -> stringResource(R.string.problem_phone_not_ready)
    is Problem.Phone -> problem.message
}

@Composable
internal fun CenteredText(text: String, small: Boolean = false) {
    Text(
        text,
        style = if (small) MaterialTheme.typography.bodySmall else MaterialTheme.typography.bodyMedium,
        textAlign = TextAlign.Center,
        modifier = Modifier.fillMaxWidth().padding(horizontal = 8.dp),
    )
}
