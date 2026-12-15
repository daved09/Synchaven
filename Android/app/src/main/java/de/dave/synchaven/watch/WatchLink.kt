package de.dave.synchaven.watch

import android.annotation.SuppressLint
import android.bluetooth.BluetoothDevice
import android.bluetooth.BluetoothManager
import android.bluetooth.BluetoothServerSocket
import android.content.Context
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.channels.awaitClose
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.callbackFlow
import kotlinx.coroutines.isActive
import kotlinx.coroutines.launch
import org.json.JSONObject
import java.io.IOException
import java.util.UUID

/**
 * Hands the server address to the Synchaven watch app over the Bluetooth bond that already exists between phone
 * and watch – without Google Play Services. The phone listens on a secure RFCOMM channel (authenticated and
 * encrypted by the existing pairing); the watch connects to the paired phone and reads one JSON line.
 *
 * Prototype: tests whether Wear OS on the watch allows this connection next to its own link to the phone.
 */
object WatchLink {
    /** Must match `WatchLink.SERVICE_UUID` in the wear module */
    val SERVICE_UUID: UUID = UUID.fromString("6f1c3a52-8e0b-4d57-9b8e-5c2a9d7e41b3")
    private const val SERVICE_NAME = "Synchaven"
    private const val PROTOCOL_VERSION = 1

    sealed interface Status {
        /** Bluetooth is off or missing */
        data object Unavailable : Status
        data object Waiting : Status
        data class Sent(val device: String) : Status
        data class Failed(val message: String) : Status
    }

    /** Offers [serverUrl] to paired watches as long as the flow is collected. */
    @SuppressLint("MissingPermission") // the caller asks for BLUETOOTH_CONNECT first
    fun offer(context: Context, serverUrl: String): Flow<Status> = callbackFlow {
        val adapter = context.getSystemService(BluetoothManager::class.java)?.adapter
        val server: BluetoothServerSocket? = if (adapter?.isEnabled == true) {
            runCatching { adapter.listenUsingRfcommWithServiceRecord(SERVICE_NAME, SERVICE_UUID) }
                .onFailure { trySend(Status.Failed(it.message ?: it.javaClass.simpleName)) }
                .getOrNull()
        } else {
            trySend(Status.Unavailable)
            null
        }
        val payload = (JSONObject().put("v", PROTOCOL_VERSION).put("server", serverUrl).toString() + "\n").toByteArray()

        val job = server?.let {
            trySend(Status.Waiting)
            launch(Dispatchers.IO) {
                while (isActive) {
                    // accept() blocks until a watch connects; closing the server socket ends it
                    val socket = try { server.accept() } catch (_: IOException) { break }
                    socket.use { s ->
                        val device = s.remoteDevice
                        val name = runCatching { device.name }.getOrNull() ?: device.address
                        if (device.bondState != BluetoothDevice.BOND_BONDED) {
                            trySend(Status.Failed("$name: not paired"))
                            return@use
                        }
                        runCatching {
                            s.outputStream.write(payload)
                            s.outputStream.flush()
                        }.onSuccess { trySend(Status.Sent(name)) }
                            .onFailure { trySend(Status.Failed("$name: ${it.message}")) }
                        // Wait until the watch closes the connection (-1 or an exception), so the data is not cut off
                        runCatching { s.inputStream.read() }
                    }
                }
            }
        }
        awaitClose {
            runCatching { server?.close() }
            job?.cancel()
        }
    }
}
