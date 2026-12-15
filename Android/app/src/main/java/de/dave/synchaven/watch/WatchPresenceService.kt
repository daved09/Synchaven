package de.dave.synchaven.watch

import android.companion.CompanionDeviceService
import android.companion.DevicePresenceEvent
import android.os.Build
import android.util.Log
import androidx.annotation.RequiresApi
import de.dave.synchaven.SyncHavenApp

/**
 * Bound by the system while an associated watch is nearby (connected over Bluetooth, Android 13+) – also when the
 * app isn't running. As long as it is bound, [WatchLink] listens for the watch app's requests; the binding keeps the
 * process alive, and the association exempts it from battery optimizations. Nothing happens in the presence callbacks
 * themselves: the system binds before the first one and unbinds after the last watch disappeared.
 */
@RequiresApi(Build.VERSION_CODES.S)
class WatchPresenceService : CompanionDeviceService() {
    private val link get() = (application as SyncHavenApp).container.watchLink

    override fun onCreate() {
        super.onCreate()
        Log.d(TAG, "Watch nearby: listening")
        link.hold(WatchLink.HOLD_PRESENCE)
    }

    override fun onDestroy() {
        Log.d(TAG, "Watch gone: stop listening")
        link.release(WatchLink.HOLD_PRESENCE)
        super.onDestroy()
    }

    @RequiresApi(Build.VERSION_CODES.BAKLAVA)
    override fun onDevicePresenceEvent(event: DevicePresenceEvent) {
        Log.d(TAG, "Presence event ${event.event} for association ${event.associationId}")
    }

    private companion object {
        const val TAG = "WatchPresence"
    }
}
