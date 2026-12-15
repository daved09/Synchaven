package de.dave.synchaven.wear

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.wear.compose.foundation.lazy.TransformingLazyColumn
import androidx.wear.compose.foundation.lazy.rememberTransformingLazyColumnState
import androidx.wear.compose.material3.Button
import androidx.wear.compose.material3.ListHeader
import androidx.wear.compose.material3.MaterialTheme
import androidx.wear.compose.material3.ScreenScaffold
import androidx.wear.compose.material3.Text
import androidx.wear.compose.material3.TitleCard
import java.time.LocalDate
import java.time.format.DateTimeFormatter
import java.time.format.FormatStyle

@Composable
fun AgendaScreen(state: AgendaState, onOpen: (Event) -> Unit, onRefresh: () -> Unit) {
    val listState = rememberTransformingLazyColumnState()
    ScreenScaffold(scrollState = listState) { padding ->
        TransformingLazyColumn(state = listState, contentPadding = padding) {
            if (state.days.isEmpty()) {
                item { ListHeader { Text(stringResource(R.string.agenda_today)) } }
                item { CenteredText(stringResource(R.string.agenda_empty)) }
            }
            for (day in state.days) {
                item(key = day.date.toString()) { ListHeader { Text(dayLabel(day.date)) } }
                for (event in day.events) {
                    item(key = "${day.date}/${event.id}") { EventCard(event, onClick = { onOpen(event) }) }
                }
            }
            // The phone wasn't reachable or refused: the cached events stay, with their age and the reason
            if (state.loadedAt != null && state.problem != null) {
                item { CenteredText(stringResource(R.string.agenda_offline, timeLabel(state.loadedAt)), small = true) }
                item { CenteredText(problemText(state.problem), small = true) }
            }
            item {
                Button(onClick = onRefresh, enabled = !state.loading, modifier = Modifier.fillMaxWidth()) {
                    Text(stringResource(if (state.loading) R.string.agenda_loading else R.string.agenda_refresh))
                }
            }
        }
    }
}

@Composable
private fun EventCard(event: Event, onClick: () -> Unit) {
    TitleCard(
        onClick = onClick,
        title = {
            Box(
                Modifier.padding(end = 6.dp).size(8.dp).background(Color(event.color), CircleShape)
                    .align(Alignment.CenterVertically),
            )
            Text(event.title, maxLines = 2, overflow = TextOverflow.Ellipsis)
        },
        subtitle = if (event.location.isBlank()) null else {
            { Text(event.location, maxLines = 1, overflow = TextOverflow.Ellipsis, style = MaterialTheme.typography.bodySmall) }
        },
        modifier = Modifier.fillMaxWidth(),
    ) {
        Text(timeRange(event), style = MaterialTheme.typography.bodySmall)
    }
}

/** "Heute", "Morgen" or e.g. "Mi., 17. Dez." */
@Composable
internal fun dayLabel(date: LocalDate): String {
    val today = LocalDate.now()
    return when (date) {
        today -> stringResource(R.string.agenda_today)
        today.plusDays(1) -> stringResource(R.string.agenda_tomorrow)
        else -> date.format(DateTimeFormatter.ofPattern(stringResource(R.string.agenda_day_pattern)))
    }
}

/** "09:00 – 10:00", "Ganztägig", or with dates for events over several days */
@Composable
internal fun timeRange(event: Event): String {
    val time = DateTimeFormatter.ofLocalizedTime(FormatStyle.SHORT)
    val date = DateTimeFormatter.ofPattern(stringResource(R.string.agenda_date_pattern))
    if (event.allDay) {
        val last = event.end.toLocalDate().minusDays(1)
        return if (last <= event.start.toLocalDate()) stringResource(R.string.agenda_all_day)
        else stringResource(R.string.agenda_all_day_until, last.format(date))
    }
    return if (event.start.toLocalDate() == event.end.toLocalDate()) {
        "${event.start.format(time)} – ${event.end.format(time)}"
    } else {
        "${event.start.format(date)} ${event.start.format(time)} – ${event.end.format(date)} ${event.end.format(time)}"
    }
}

private fun timeLabel(instant: java.time.Instant): String =
    instant.atZone(java.time.ZoneId.systemDefault()).format(DateTimeFormatter.ofLocalizedTime(FormatStyle.SHORT))
