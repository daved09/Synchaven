package de.dave.synchaven.wear

import android.content.Context
import androidx.core.content.edit

/** Stores the last answer of the phone (JSON of calendars and events) and which phone answered. */
class AgendaStore(context: Context) {
    private val prefs = context.getSharedPreferences("agenda", Context.MODE_PRIVATE)

    /** Last answer of the phone and when it was loaded (epoch millis) */
    var cache: Pair<String, Long>?
        get() = prefs.getString(CACHE, null)?.let { it to prefs.getLong(CACHE_TIME, 0) }
        set(value) = prefs.edit {
            if (value == null) remove(CACHE).remove(CACHE_TIME)
            else putString(CACHE, value.first).putLong(CACHE_TIME, value.second)
        }

    /** Bluetooth address of the phone that answered last; asked first next time */
    var phone: String?
        get() = prefs.getString(PHONE, null)
        set(value) = prefs.edit { putString(PHONE, value) }

    private companion object {
        const val CACHE = "cache"
        const val CACHE_TIME = "cache_time"
        const val PHONE = "phone"
    }
}
