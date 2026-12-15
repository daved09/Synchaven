package de.dave.synchaven.wear

import android.annotation.SuppressLint
import android.bluetooth.BluetoothClass
import android.bluetooth.BluetoothDevice
import android.bluetooth.BluetoothManager
import android.bluetooth.BluetoothSocket
import android.content.Context
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import org.json.JSONObject
import java.io.IOException
import java.util.UUID

/**
 * Requests to the Synchaven phone app over the existing Bluetooth bond (secure RFCOMM, no Google Play Services) –
 * the phone is the watch's only data source. Counterpart of `de.dave.synchaven.watch.WatchLink` in the phone app,
 * which describes the protocol: one request per connection, one JSON line each way.
 */
object WatchLink {
    /** Must match `WatchLink.SERVICE_UUID` in the phone app */
    val SERVICE_UUID: UUID = UUID.fromString("6f1c3a52-8e0b-4d57-9b8e-5c2a9d7e41b3")
    const val PROTOCOL_VERSION = 3

    /** How long a request may take in total, over all devices tried */
    private const val TIMEOUT_MS = 10_000L

    sealed interface Result {
        /** [phone] (Bluetooth address) answered with [json] */
        data class Answer(val json: JSONObject, val phone: String) : Result
        /** The phone app answered with an error; [message] is displayable (in the phone's language) */
        data class PhoneError(val code: String, val message: String, val phone: String) : Result
        data object BluetoothOff : Result
        data object NoPairedPhone : Result
        /** No paired device answered in time – the phone app isn't listening (watch not connected in its settings) */
        data class Unreachable(val errors: List<String>) : Result
    }

    /** `{"v":3,"op":[op], …}` with the fields of [params] */
    fun request(op: String, params: Map<String, Any> = emptyMap()): JSONObject =
        JSONObject().put("v", PROTOCOL_VERSION).put("op", op).apply { params.forEach { (k, v) -> put(k, v) } }

    /**
     * Sends [request] to the phone app and returns its answer. Tries [preferred] (the phone that answered last) first,
     * then the other paired phones and finally the remaining paired devices. The caller asks for BLUETOOTH_CONNECT first.
     */
    @SuppressLint("MissingPermission")
    suspend fun send(context: Context, request: JSONObject, preferred: String?): Result = withContext(Dispatchers.IO) {
        val adapter = context.getSystemService(BluetoothManager::class.java)?.adapter
        if (adapter == null || !adapter.isEnabled) return@withContext Result.BluetoothOff
        val bonded = adapter.bondedDevices.orEmpty()
        if (bonded.isEmpty()) return@withContext Result.NoPairedPhone
        val candidates = bonded.sortedWith(compareBy(
            { !it.address.equals(preferred, ignoreCase = true) },
            { it.bluetoothClass?.majorDeviceClass != BluetoothClass.Device.Major.PHONE },
        ))

        val deadline = System.currentTimeMillis() + TIMEOUT_MS
        val errors = mutableListOf<String>()
        for (device in candidates) {
            val remaining = deadline - System.currentTimeMillis()
            if (remaining <= 0) break
            val name = runCatching { device.name }.getOrNull() ?: device.address
            runCatching { exchange(device, request, remaining) }
                .onSuccess { json ->
                    val error = json.optString("error")
                    return@withContext if (error.isBlank()) Result.Answer(json, device.address)
                    else Result.PhoneError(error, json.optString("message").ifBlank { error }, device.address)
                }
                .onFailure { errors += "$name: ${it.message ?: it.javaClass.simpleName}" }
        }
        Result.Unreachable(errors)
    }

    /** One connection: send the request line, read the answer line. Blocking calls end at the latest after [timeoutMs]. */
    @SuppressLint("MissingPermission")
    private suspend fun exchange(device: BluetoothDevice, request: JSONObject, timeoutMs: Long): JSONObject =
        coroutineScope {
            val socket = device.createRfcommSocketToServiceRecord(SERVICE_UUID)
            // Closing the socket is the only way to end a blocking connect() or read in time
            val watchdog = launch {
                try {
                    delay(timeoutMs)
                } finally {
                    closeQuietly(socket)
                }
            }
            try {
                socket.connect()
                socket.outputStream.write((request.toString() + "\n").toByteArray())
                socket.outputStream.flush()
                val line = socket.inputStream.bufferedReader().readLine() ?: error("connection closed without an answer")
                JSONObject(line)
            } finally {
                watchdog.cancel()
                closeQuietly(socket)
            }
        }

    private fun closeQuietly(socket: BluetoothSocket) {
        try {
            socket.close()
        } catch (_: IOException) {
        }
    }
}
