package de.dave.synchaven.wear

import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.wear.compose.foundation.lazy.TransformingLazyColumn
import androidx.wear.compose.foundation.lazy.rememberTransformingLazyColumnState
import androidx.wear.compose.material3.ListHeader
import androidx.wear.compose.material3.MaterialTheme
import androidx.wear.compose.material3.ScreenScaffold
import androidx.wear.compose.material3.Text

/** Details of one event; [event] is null if it is no longer loaded (e.g. after a refresh) */
@Composable
fun EventScreen(event: Event?) {
    val listState = rememberTransformingLazyColumnState()
    ScreenScaffold(scrollState = listState) { padding ->
        TransformingLazyColumn(state = listState, contentPadding = padding) {
            if (event == null) {
                item { CenteredText(stringResource(R.string.event_gone)) }
                return@TransformingLazyColumn
            }
            item {
                ListHeader {
                    Text(event.title, textAlign = TextAlign.Center, style = MaterialTheme.typography.titleMedium)
                }
            }
            item { CenteredText(dayLabel(event.start.toLocalDate()) + " · " + timeRange(event)) }
            if (event.location.isNotBlank()) item { Detail(stringResource(R.string.event_location), event.location) }
            item {
                Text(
                    event.calendar, color = Color(event.color), style = MaterialTheme.typography.labelMedium,
                    textAlign = TextAlign.Center, modifier = Modifier.fillMaxWidth(),
                )
            }
            if (event.description.isNotBlank()) item { Detail(stringResource(R.string.event_notes), event.description) }
        }
    }
}

@Composable
private fun Detail(label: String, text: String) {
    Column(Modifier.fillMaxWidth().padding(horizontal = 12.dp, vertical = 4.dp)) {
        Text(label, style = MaterialTheme.typography.labelSmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
        Text(text, style = MaterialTheme.typography.bodyMedium)
    }
}
