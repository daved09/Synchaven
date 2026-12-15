package de.dave.synchaven.watch

import android.annotation.SuppressLint
import android.bluetooth.BluetoothClass
import android.bluetooth.BluetoothManager
import android.companion.AssociationRequest
import android.companion.BluetoothDeviceFilter
import android.companion.CompanionDeviceManager
import android.companion.ObservingDevicePresenceRequest
import android.content.Context
import android.content.IntentSender
import android.content.pm.PackageManager
import android.os.Build
import android.util.Log
import java.util.concurrent.Executor

/** A watch associated with the app (CompanionDeviceManager); [id] is -1 before Android 13 */
data class AssociatedWatch(val id: Int, val address: String, val name: String)

/** A device bonded with the phone that can be associated */
data class BondedDevice(val address: String, val name: String, val wearable: Boolean)

/**
 * Association of the watch with the app through Android's CompanionDeviceManager (no Google Play Services): the
 * system shows its own consent dialog once; afterwards the app may observe the watch's presence, so that
 * [WatchPresenceService] keeps the [WatchLink] listener running in the background while the watch is connected
 * (Android 13+ reports Bluetooth connections of associated devices). Associating also puts the app on the battery
 * optimization allowlist (`REQUEST_COMPANION_RUN_IN_BACKGROUND`), so the listener keeps working while the phone dozes.
 */
class WatchAssociations(private val context: Context) {
    private val cdm: CompanionDeviceManager? =
        if (context.packageManager.hasSystemFeature(PackageManager.FEATURE_COMPANION_DEVICE_SETUP)) {
            context.getSystemService(CompanionDeviceManager::class.java)
        } else null

    val supported: Boolean get() = cdm != null

    @SuppressLint("MissingPermission") // device names: the settings ask for BLUETOOTH_CONNECT first
    fun list(): List<AssociatedWatch> {
        val cdm = cdm ?: return emptyList()
        return runCatching {
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
                cdm.myAssociations.mapNotNull { a ->
                    val address = a.deviceMacAddress?.toString()?.uppercase() ?: return@mapNotNull null
                    AssociatedWatch(a.id, address, a.displayName?.toString() ?: deviceName(address))
                }
            } else {
                @Suppress("DEPRECATION") // replaced by myAssociations on Android 13
                cdm.associations.map { AssociatedWatch(-1, it.uppercase(), deviceName(it)) }
            }
        }.onFailure { Log.w(TAG, "Reading associations failed", it) }.getOrDefault(emptyList())
    }

    /** Devices bonded with the phone that aren't associated yet, wearables first. Needs BLUETOOTH_CONNECT. */
    @SuppressLint("MissingPermission")
    fun bondedDevices(): List<BondedDevice> {
        val associated = list().map { it.address }.toSet()
        val adapter = context.getSystemService(BluetoothManager::class.java)?.adapter ?: return emptyList()
        return adapter.bondedDevices.orEmpty()
            .filter { it.address.uppercase() !in associated }
            .map {
                BondedDevice(
                    it.address, runCatching { it.name }.getOrNull() ?: it.address,
                    it.bluetoothClass?.majorDeviceClass == BluetoothClass.Device.Major.WEARABLE,
                )
            }
            .sortedWith(compareBy({ !it.wearable }, { it.name }))
    }

    /**
     * Asks the system to associate the bonded device [address]. The system finds an already bonded device only with
     * an address filter and a single device, so the device is chosen beforehand. [onConsent] gets the system's
     * consent dialog to launch, [onFailure] the reason if there is none.
     */
    fun associate(
        address: String,
        executor: Executor,
        onConsent: (IntentSender) -> Unit,
        onFailure: (String) -> Unit,
    ) {
        val cdm = cdm ?: return onFailure("CompanionDeviceManager unavailable")
        val request = AssociationRequest.Builder()
            .addDeviceFilter(BluetoothDeviceFilter.Builder().setAddress(address).build())
            .setSingleDevice(true)
            .build()
        val callback = object : CompanionDeviceManager.Callback() {
            override fun onAssociationPending(intentSender: IntentSender) = onConsent(intentSender)

            // Before Android 13 the dialog comes through onDeviceFound
            @Deprecated("Replaced by onAssociationPending on Android 13")
            override fun onDeviceFound(intentSender: IntentSender) = onConsent(intentSender)

            override fun onFailure(error: CharSequence?) = onFailure(error?.toString().orEmpty())
        }
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
            cdm.associate(request, executor, callback)
        } else {
            cdm.associate(request, callback, null)
        }
    }

    /** Lets the system bind [WatchPresenceService] while [watch] is nearby (Android 12+; Bluetooth classic: 13+). */
    fun observePresence(watch: AssociatedWatch) {
        val cdm = cdm ?: return
        runCatching {
            when {
                Build.VERSION.SDK_INT >= Build.VERSION_CODES.BAKLAVA -> cdm.startObservingDevicePresence(
                    ObservingDevicePresenceRequest.Builder().setAssociationId(watch.id).build()
                )
                Build.VERSION.SDK_INT >= Build.VERSION_CODES.S -> {
                    @Suppress("DEPRECATION") // replaced by the request above on Android 16
                    cdm.startObservingDevicePresence(watch.address)
                }
            }
        }.onFailure { Log.w(TAG, "Observing ${watch.address} failed", it) }
    }

    /** Ends the association; the system stops observing the watch. */
    fun disassociate(watch: AssociatedWatch) {
        val cdm = cdm ?: return
        runCatching {
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU && watch.id >= 0) {
                cdm.disassociate(watch.id)
            } else {
                @Suppress("DEPRECATION") // replaced by disassociate(id) on Android 13
                cdm.disassociate(watch.address)
            }
        }.onFailure { Log.w(TAG, "Disassociating ${watch.address} failed", it) }
    }

    @SuppressLint("MissingPermission")
    private fun deviceName(address: String): String = runCatching {
        context.getSystemService(BluetoothManager::class.java)?.adapter?.getRemoteDevice(address.uppercase())?.name
    }.getOrNull() ?: address

    private companion object {
        const val TAG = "WatchAssociations"
    }
}
