package de.dave.synchaven.wear

import android.app.Application
import android.util.Log
import androidx.lifecycle.AndroidViewModel
import androidx.lifecycle.viewModelScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import org.json.JSONArray
import org.json.JSONException
import org.json.JSONObject
import java.time.DateTimeException
import java.time.Duration
import java.time.Instant
import java.time.LocalDate
import java.time.OffsetDateTime
import java.time.ZoneId
import java.time.ZonedDateTime

/** How many days from today the watch shows */
private const val DAYS = 7

private const val TAG = "Agenda"

/** One occurrence of an event, in the watch's time zone */
data class Event(
    val id: String,
    val title: String,
    val location: String,
    val description: String,
    val calendar: String,
    /** ARGB */
    val color: Long,
    val allDay: Boolean,
    val start: ZonedDateTime,
    /** Exclusive; for all-day events midnight after the last day */
    val end: ZonedDateTime,
)

/** Events of one day; a running or multi-day event appears under today or its first day in the range */
data class Day(val date: LocalDate, val events: List<Event>)

/** Why the phone couldn't be asked; the cached events (if any) stay visible */
sealed interface Problem {
    data object BluetoothOff : Problem
    data object NoPhone : Problem
    data object PermissionDenied : Problem
    /** The phone app didn't answer – the watch is probably not connected in its settings */
    data object PhoneNotReady : Problem
    /** Error message of the phone app, in the phone's language */
    data class Phone(val message: String) : Problem
}

data class AgendaState(
    val days: List<Day> = emptyList(),
    val loading: Boolean = false,
    /** When the shown events were loaded; null = the phone never answered yet */
    val loadedAt: Instant? = null,
    /** Why the last refresh failed */
    val problem: Problem? = null,
)

/** Events of the next [DAYS] days from the phone app (see [WatchLink]), with the last answer cached for offline use. */
class AgendaViewModel(app: Application) : AndroidViewModel(app) {
    private val store = AgendaStore(app)
    private val _state = MutableStateFlow(AgendaState())
    val state = _state.asStateFlow()

    init {
        // Show the last loaded events at once, also without a connection
        store.cache?.let { (json, time) ->
            viewModelScope.launch {
                try {
                    show(json, Instant.ofEpochMilli(time))
                } catch (e: JSONException) {
                    Log.w(TAG, "Cached events unreadable", e)
                } catch (e: DateTimeException) {
                    Log.w(TAG, "Cached events unreadable", e)
                }
            }
        }
    }

    fun event(id: String): Event? = _state.value.days.firstNotNullOfOrNull { d -> d.events.firstOrNull { it.id == id } }

    /** Nothing loaded yet, or the shown events are older than [maxAge] */
    fun isStale(maxAge: Duration): Boolean {
        val at = _state.value.loadedAt
        return at == null || Duration.between(at, Instant.now()) > maxAge
    }

    fun permissionDenied() {
        _state.value = _state.value.copy(loading = false, problem = Problem.PermissionDenied)
    }

    fun refresh() {
        if (_state.value.loading) return
        _state.value = _state.value.copy(loading = true, problem = null)
        viewModelScope.launch {
            val zone = ZoneId.systemDefault()
            val today = LocalDate.now(zone)
            val request = WatchLink.request(
                "agenda", mapOf(
                    "start" to today.atStartOfDay(zone).toInstant().toString(),
                    "end" to today.plusDays(DAYS.toLong()).atStartOfDay(zone).toInstant().toString(),
                ),
            )
            val problem = when (val r = WatchLink.send(getApplication(), request, store.phone)) {
                is WatchLink.Result.Answer -> {
                    store.phone = r.phone
                    val json = r.json.toString()
                    val now = Instant.now()
                    val shown = runCatching { show(json, now) }
                    if (shown.isSuccess) store.cache = json to now.toEpochMilli()
                    shown.exceptionOrNull()?.let { Problem.Phone(it.message ?: it.javaClass.simpleName) }
                }
                is WatchLink.Result.PhoneError -> {
                    store.phone = r.phone
                    Problem.Phone(r.message)
                }
                WatchLink.Result.BluetoothOff -> Problem.BluetoothOff
                WatchLink.Result.NoPairedPhone -> Problem.NoPhone
                is WatchLink.Result.Unreachable -> {
                    Log.i(TAG, "No answer from the phone: ${r.errors}")
                    Problem.PhoneNotReady
                }
            }
            _state.value = _state.value.copy(loading = false, problem = problem)
        }
    }

    private suspend fun show(json: String, loadedAt: Instant) {
        val days = withContext(Dispatchers.Default) { parse(JSONObject(json)) }
        _state.value = _state.value.copy(days = days, loadedAt = loadedAt)
    }

    private fun parse(json: JSONObject): List<Day> {
        val zone = ZoneId.systemDefault()
        val today = LocalDate.now(zone)
        val calendars = json.getJSONArray("calendars").objects().associateBy { it.getString("id") }
        val events = json.getJSONArray("events").objects().mapNotNull { o ->
            val cal = calendars[o.getString("calendar_id")] ?: return@mapNotNull null
            // Calendars hidden in the web UI or the app are hidden here as well
            if (!cal.optBoolean("visible", true)) return@mapNotNull null
            val allDay = o.optBoolean("all_day")
            val start = time(o.getString("start"), allDay, zone)
            val end = time(o.getString("end"), allDay, zone)
            if (!end.isAfter(today.atStartOfDay(zone))) return@mapNotNull null
            Event(
                id = o.getString("id"),
                title = o.optString("title"),
                location = o.optString("location"),
                description = o.optString("description"),
                calendar = cal.optString("name"),
                color = parseColor(cal.optString("color")),
                allDay = allDay,
                start = start,
                end = end,
            )
        }
        return events
            .groupBy { maxOf(it.start.toLocalDate(), today) }
            .toSortedMap()
            .map { (date, list) -> Day(date, list.sortedWith(compareBy({ !it.allDay }, { it.start }, { it.title }))) }
    }

    /** All-day events are midnight UTC on the server; only the date counts */
    private fun time(iso: String, allDay: Boolean, zone: ZoneId): ZonedDateTime =
        if (allDay) LocalDate.parse(iso.substring(0, 10)).atStartOfDay(zone)
        else OffsetDateTime.parse(iso).atZoneSameInstant(zone)

    private fun parseColor(hex: String): Long =
        hex.removePrefix("#").takeIf { it.length == 6 }?.toLongOrNull(16)?.let { 0xFF000000 or it } ?: 0xFF6750A4

    private fun JSONArray.objects(): List<JSONObject> = (0 until length()).map { getJSONObject(it) }
}
