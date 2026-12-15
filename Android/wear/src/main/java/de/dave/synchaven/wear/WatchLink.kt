package de.dave.synchaven.wear

import android.annotation.SuppressLint
import android.bluetooth.BluetoothClass
import android.bluetooth.BluetoothManager
import android.content.Context
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import org.json.JSONObject
import java.util.UUID

/**
 * Reads the server address from the Synchaven phone app over the existing Bluetooth bond (secure RFCOMM, no Google
 * Play Services). Counterpart of `de.dave.synchaven.watch.WatchLink` in the phone app.
 */
object WatchLink {
    /** Must match `WatchLink.SERVICE_UUID` in the phone app */
    val SERVICE_UUID: UUID = UUID.fromString("6f1c3a52-8e0b-4d57-9b8e-5c2a9d7e41b3")

    sealed interface Result {
        data class Server(val url: String, val phone: String) : Result
        data object BluetoothOff : Result
        data object NoPairedPhone : Result
        /** Every paired phone was tried; [errors] says per device what went wrong */
        data class Failed(val errors: List<String>) : Result
    }

    /** Tries the paired phones one after another. The caller asks for BLUETOOTH_CONNECT first. */
    @SuppressLint("MissingPermission")
    suspend fun fetchServer(context: Context): Result = withContext(Dispatchers.IO) {
        val adapter = context.getSystemService(BluetoothManager::class.java)?.adapter
        if (adapter == null || !adapter.isEnabled) return@withContext Result.BluetoothOff
        val bonded = adapter.bondedDevices.orEmpty()
        // Phones first; if the class is unknown, try the other paired devices as well
        val phones = bonded.filter { it.bluetoothClass?.majorDeviceClass == BluetoothClass.Device.Major.PHONE }
        val candidates = phones + (bonded - phones.toSet())
        if (candidates.isEmpty()) return@withContext Result.NoPairedPhone

        val errors = mutableListOf<String>()
        for (device in candidates) {
            val name = runCatching { device.name }.getOrNull() ?: device.address
            val result = runCatching {
                device.createRfcommSocketToServiceRecord(SERVICE_UUID).use { socket ->
                    socket.connect()
                    val line = socket.inputStream.bufferedReader().readLine()
                        ?: error("connection closed without data")
                    val json = JSONObject(line)
                    Result.Server(json.getString("server"), name)
                }
            }
            result.onSuccess { return@withContext it }
            errors += "$name: ${result.exceptionOrNull()?.message ?: "?"}"
        }
        Result.Failed(errors)
    }
}
