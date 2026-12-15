package de.dave.synchaven.watch

import android.Manifest
import android.annotation.SuppressLint
import android.bluetooth.BluetoothDevice
import android.bluetooth.BluetoothManager
import android.bluetooth.BluetoothSocket
import android.content.Context
import android.content.pm.PackageManager
import android.os.Build
import android.os.PowerManager
import android.util.Log
import androidx.core.content.ContextCompat
import androidx.core.content.edit
import de.dave.synchaven.R
import de.dave.synchaven.data.CalendarRepository
import de.dave.synchaven.data.api.AppJson
import de.dave.synchaven.data.model.Calendar
import de.dave.synchaven.data.model.Occurrence
import de.dave.synchaven.data.store.SessionState
import de.dave.synchaven.data.store.SessionStore
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.awaitCancellation
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.collectLatest
import kotlinx.coroutines.flow.combine
import kotlinx.coroutines.flow.distinctUntilChanged
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.isActive
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import kotlinx.coroutines.withTimeoutOrNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.addJsonObject
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.contentOrNull
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import kotlinx.serialization.json.put
import kotlinx.serialization.json.putJsonArray
import java.io.IOException
import java.time.Duration
import java.time.Instant
import java.time.OffsetDateTime
import java.util.UUID

/** Outcome of the last request of the watch, shown in Settings → Watch */
data class WatchRequestLog(
    val time: Instant,
    val device: String,
    /** Number of events sent, or null if the request failed */
    val events: Int?,
    /** Error message (phone's language) if the request failed */
    val error: String? = null,
)

/**
 * The phone side of the Synchaven watch app: the phone is the watch's only data source. Phone and watch talk over the
 * Bluetooth bond that already exists between them – no Google Play Services, no network on the watch. The phone
 * listens on a secure RFCOMM channel (authenticated and encrypted by the bond) while the associated watch is nearby
 * ([WatchPresenceService], see [WatchAssociations]) or the phone app is in the foreground, and only answers bonded
 * devices that are associated with the app through the CompanionDeviceManager.
 *
 * Protocol (version 3): one request per connection, one JSON line (UTF-8, `\n`) each way; the watch connects, sends
 * its request, reads the answer and closes the connection.
 *
 * - watch → phone: `{"v":3,"op":"<op>", …}`
 * - phone → watch: the answer of the op, or an error `{"error":"<code>","message":"<displayable, phone's language>"}`
 *
 * Ops:
 * - `agenda` with `"start"` and `"end"` (RFC 3339, end exclusive, at most [MAX_RANGE]): answers
 *   `{"calendars":[{"id","name","color","visible"}…],"events":[{"id","calendar_id","title","description",
 *   "location","start","end","all_day"}…]}` – the same field names as the server's JSON (`GET /api/calendars`,
 *   `GET /api/events`), recurring events expanded. From the server if it answers quickly, otherwise from the offline
 *   copy (also in local mode).
 *
 * Error codes: `not_signed_in` (the phone app is signed out), `no_data` (nothing synced yet), `bad_request`,
 * `unknown_op` (e.g. a newer watch app – new ops such as tasks are added under their own name), `failed`.
 * The watch ignores fields it doesn't know, so answers can grow without a new version.
 */
class WatchLink(
    context: Context,
    private val sessionStore: SessionStore,
    private val calendars: CalendarRepository,
    private val scope: CoroutineScope,
) {
    private val context = context.applicationContext
    private val prefs = this.context.getSharedPreferences("watch_link", Context.MODE_PRIVATE)
    /** Association of the watch with the app */
    val associations = WatchAssociations(this.context)

    private val _watches = MutableStateFlow(associations.list())
    /** Watches associated with the app; only they get answers */
    val watches: StateFlow<List<AssociatedWatch>> = _watches.asStateFlow()

    private val _lastRequest = MutableStateFlow(loadLog())
    val lastRequest: StateFlow<WatchRequestLog?> = _lastRequest.asStateFlow()

    /** Why the phone listens right now (app in the foreground, watch nearby); nobody → it doesn't */
    private val holders = MutableStateFlow(emptySet<String>())

    init {
        scope.launch {
            combine(holders, _watches) { h, w -> h.isNotEmpty() && w.isNotEmpty() }
                .distinctUntilChanged()
                .collectLatest { if (it) listen() }
        }
    }

    /** Keeps the listener running for [reason] until [release] */
    fun hold(reason: String) = holders.update { it + reason }

    fun release(reason: String) = holders.update { it - reason }

    /** Associations changed (connected or disconnected in the settings): observe them and listen again. */
    fun refreshWatches() {
        val list = associations.list()
        list.forEach { associations.observePresence(it) }
        _watches.value = list
    }

    fun disconnect(watch: AssociatedWatch) {
        associations.disassociate(watch)
        refreshWatches()
    }

    // ---------- Listener ----------

    private fun hasPermission() = Build.VERSION.SDK_INT < Build.VERSION_CODES.S ||
        ContextCompat.checkSelfPermission(context, Manifest.permission.BLUETOOTH_CONNECT) == PackageManager.PERMISSION_GRANTED

    /** Accepts connections until cancelled; retries after a while if Bluetooth is off or fails. */
    @SuppressLint("MissingPermission") // checked in hasPermission()
    private suspend fun listen() = withContext(Dispatchers.IO) {
        while (isActive) {
            val adapter = context.getSystemService(BluetoothManager::class.java)?.adapter
            val server = if (hasPermission() && adapter?.isEnabled == true) {
                runCatching { adapter.listenUsingRfcommWithServiceRecord(SERVICE_NAME, SERVICE_UUID) }
                    .onFailure { Log.w(TAG, "Listening failed", it) }
                    .getOrNull()
            } else null
            if (server != null) {
                // Closing the server socket ends a blocking accept() when the coroutine is cancelled
                val closer = launch {
                    try {
                        awaitCancellation()
                    } finally {
                        runCatching { server.close() }
                    }
                }
                try {
                    while (isActive) {
                        val socket = try { server.accept() } catch (_: IOException) { break }
                        scope.launch(Dispatchers.IO) { serve(socket) }
                    }
                } finally {
                    closer.cancel()
                    runCatching { server.close() }
                }
            }
            // Bluetooth off, permission missing or the socket broke: try again later
            delay(RETRY.toMillis())
        }
    }

    /** Answers one request of the watch connected through [socket]. */
    @SuppressLint("MissingPermission")
    private suspend fun serve(socket: BluetoothSocket) = coroutineScope {
        // The phone may be dozing: stay awake until the answer is out
        val wake = context.getSystemService(PowerManager::class.java)
            ?.newWakeLock(PowerManager.PARTIAL_WAKE_LOCK, "Synchaven:watch")
        wake?.acquire(CONNECTION_TIMEOUT.toMillis())
        // Socket I/O blocks: a watch that connects but never sends anything is cut off by closing the socket
        val watchdog = launch {
            delay(CONNECTION_TIMEOUT.toMillis())
            runCatching { socket.close() }
        }
        try {
            socket.use { s ->
                val device = s.remoteDevice
                val name = runCatching { device.name }.getOrNull() ?: device.address
                val known = _watches.value.any { it.address.equals(device.address, ignoreCase = true) }
                if (device.bondState != BluetoothDevice.BOND_BONDED || !known) {
                    Log.w(TAG, "Ignoring $name: not an associated watch")
                    return@use
                }
                val line = s.inputStream.bufferedReader().readLine() ?: return@use
                val (answer, log) = answer(line, name)
                s.outputStream.write((answer.toString() + "\n").toByteArray())
                s.outputStream.flush()
                saveLog(log)
                // The watch closes the connection once it has read the answer; closing first could cut it off
                runCatching { s.inputStream.read() }
            }
        } catch (e: IOException) {
            Log.w(TAG, "Request of the watch failed", e)
        } finally {
            watchdog.cancel()
            if (wake?.isHeld == true) wake.release()
        }
    }

    // ---------- Requests ----------

    private suspend fun answer(line: String, device: String): Pair<JsonObject, WatchRequestLog> {
        val now = Instant.now()
        val request = runCatching { AppJson.parseToJsonElement(line).jsonObject }.getOrNull()
        val op = request?.get("op")?.jsonPrimitive?.contentOrNull
        val result = try {
            when (op) {
                null -> WatchError("bad_request", R.string.watch_error_bad_request)
                "agenda" -> agenda(request)
                else -> WatchError("unknown_op", R.string.watch_error_unknown_op)
            }
        } catch (e: Exception) {
            if (e is CancellationException) throw e
            Log.w(TAG, "Answering $op failed", e)
            WatchError("failed", R.string.watch_error_failed, e.message ?: e.javaClass.simpleName)
        }
        return when (result) {
            is WatchError -> {
                val message = context.getString(result.message, *result.args)
                buildJsonObject {
                    put("error", result.code)
                    put("message", message)
                } to WatchRequestLog(now, device, null, message)
            }
            is WatchAnswer -> result.json to WatchRequestLog(now, device, result.events)
        }
    }

    private sealed interface WatchResult
    private class WatchAnswer(val json: JsonObject, val events: Int) : WatchResult
    private class WatchError(val code: String, val message: Int, vararg val args: Any) : WatchResult

    private suspend fun agenda(request: JsonObject): WatchResult {
        fun time(key: String) = request[key]?.jsonPrimitive?.contentOrNull
            ?.let { runCatching { OffsetDateTime.parse(it).toInstant() }.getOrNull() }
        val start = time("start")
        val end = time("end")
        if (start == null || end == null || end <= start || Duration.between(start, end) > MAX_RANGE) {
            return WatchError("bad_request", R.string.watch_error_bad_request)
        }
        // Right after the process started the session is still being read
        val session = (sessionStore.state.first { it !is SessionState.Loading } as? SessionState.LoggedIn)?.session
            ?: return WatchError("not_signed_in", R.string.watch_error_not_signed_in)
        Log.d(TAG, "Agenda for the watch (local mode: ${session.local})")

        // Fresh from the server if it answers quickly, otherwise from the offline copy
        val fresh = withTimeoutOrNull(SERVER_BUDGET.toMillis()) {
            try {
                calendars.ensureCalendars() to calendars.occurrences(start, end)
            } catch (e: Exception) {
                if (e is CancellationException) throw e
                null
            }
        }
        val cals: List<Calendar>
        val events: List<Occurrence>
        if (fresh != null) {
            cals = fresh.first
            events = fresh.second
        } else {
            cals = calendars.calendars.value ?: return WatchError("no_data", R.string.watch_error_no_data)
            events = calendars.cachedOccurrences(start, end) ?: return WatchError("no_data", R.string.watch_error_no_data)
        }
        val json = buildJsonObject {
            putJsonArray("calendars") {
                for (c in cals) addJsonObject {
                    put("id", c.id)
                    put("name", c.name)
                    put("color", c.color)
                    put("visible", c.visible)
                }
            }
            putJsonArray("events") {
                for (o in events) addJsonObject {
                    put("id", o.id)
                    put("calendar_id", o.calendarId)
                    put("title", o.title)
                    put("description", o.description)
                    put("location", o.location)
                    put("start", o.start)
                    put("end", o.end)
                    put("all_day", o.allDay)
                }
            }
        }
        return WatchAnswer(json, events.size)
    }

    // ---------- Status ----------

    private fun loadLog(): WatchRequestLog? {
        val time = prefs.getLong(LOG_TIME, 0).takeIf { it > 0 } ?: return null
        return WatchRequestLog(
            Instant.ofEpochMilli(time),
            prefs.getString(LOG_DEVICE, "").orEmpty(),
            prefs.getInt(LOG_EVENTS, -1).takeIf { it >= 0 },
            prefs.getString(LOG_ERROR, null),
        )
    }

    private fun saveLog(log: WatchRequestLog) {
        _lastRequest.value = log
        prefs.edit {
            putLong(LOG_TIME, log.time.toEpochMilli())
            putString(LOG_DEVICE, log.device)
            putInt(LOG_EVENTS, log.events ?: -1)
            if (log.error != null) putString(LOG_ERROR, log.error) else remove(LOG_ERROR)
        }
    }

    companion object {
        /** Must match `WatchLink.SERVICE_UUID` in the wear module */
        val SERVICE_UUID: UUID = UUID.fromString("6f1c3a52-8e0b-4d57-9b8e-5c2a9d7e41b3")
        private const val SERVICE_NAME = "Synchaven"
        private const val TAG = "WatchLink"

        /** Reasons for [hold] */
        const val HOLD_APP = "app"
        const val HOLD_PRESENCE = "presence"

        /** Longest range the watch may ask for */
        private val MAX_RANGE: Duration = Duration.ofDays(62)
        /** How long the server may take before the offline copy is used (the watch shows a spinner) */
        private val SERVER_BUDGET: Duration = Duration.ofMillis(2500)
        private val CONNECTION_TIMEOUT: Duration = Duration.ofSeconds(15)
        private val RETRY: Duration = Duration.ofSeconds(30)

        private const val LOG_TIME = "last_time"
        private const val LOG_DEVICE = "last_device"
        private const val LOG_EVENTS = "last_events"
        private const val LOG_ERROR = "last_error"
    }
}
