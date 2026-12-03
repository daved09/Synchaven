package de.dave.synchaven.sync

import android.accounts.Account
import android.accounts.AccountManager
import android.Manifest
import android.content.Context
import android.content.pm.PackageManager
import androidx.core.content.ContextCompat
import de.dave.synchaven.R
import de.dave.synchaven.data.store.LOCAL_USER
import android.provider.CalendarContract
import android.provider.ContactsContract

/** Account type under which Android keeps the synced calendars and contacts (see res/xml/authenticator.xml). */
const val ACCOUNT_TYPE = "de.dave.synchaven"

/** Type of the bearer token in the AccountManager */
const val TOKEN_TYPE = "synchaven"

/** Synced areas – one SyncAdapter each. */
enum class SyncKind(val authority: String) {
    CALENDAR(CalendarContract.AUTHORITY),
    CONTACTS(ContactsContract.AUTHORITY);

    companion object {
        fun of(authority: String): SyncKind? = entries.firstOrNull { it.authority == authority }
    }
}

/** Runtime permissions per area */
val SyncKind.permissions: Array<String>
    get() = when (this) {
        SyncKind.CALENDAR -> arrayOf(Manifest.permission.READ_CALENDAR, Manifest.permission.WRITE_CALENDAR)
        SyncKind.CONTACTS -> arrayOf(Manifest.permission.READ_CONTACTS, Manifest.permission.WRITE_CONTACTS)
    }

fun Context.hasPermissions(kind: SyncKind) =
    kind.permissions.all { ContextCompat.checkSelfPermission(this, it) == PackageManager.PERMISSION_GRANTED }

/**
 * Access to the app's Android account. The token is stored in the AccountManager and renewed before it expires
 * (`/auth/refresh`), so the sync keeps running without the app being open. The account password is deliberately
 * not stored: if the server revokes the token (password change, "sign out everywhere"), the sync must stop.
 */
class SyncAccounts(private val context: Context) {
    private val am = AccountManager.get(context)

    private object Keys {
        const val SERVER = "server_url"
        const val USER_ID = "user_id"
        const val EMAIL = "email"
        const val INTERVAL = "sync_interval_minutes"
        const val TOKEN_EXPIRES = "token_expires_at"
        const val ONBOARDED = "onboarding_done"
        fun lastSync(kind: SyncKind) = "last_sync_${kind.name.lowercase()}"
        fun lastError(kind: SyncKind) = "last_error_${kind.name.lowercase()}"
    }

    fun account(): Account? = am.getAccountsByType(ACCOUNT_TYPE).firstOrNull()

    fun serverUrl(account: Account): String? = am.getUserData(account, Keys.SERVER)
    fun userId(account: Account): String? = am.getUserData(account, Keys.USER_ID)

    /** Account of the local mode: syncs with the app's data instead of with a server */
    fun isLocal(account: Account): Boolean = serverUrl(account).isNullOrEmpty() && userId(account) == LOCAL_USER

    /** Email address for sign-in (the account name stays the same if the address changes). */
    fun email(account: Account): String = am.getUserData(account, Keys.EMAIL) ?: account.name

    fun token(account: Account): String? = am.peekAuthToken(account, TOKEN_TYPE)

    fun setToken(account: Account, token: String?) = am.setAuthToken(account, TOKEN_TYPE, token)

    /** Expiry of the token (epoch milliseconds), `null` if unknown */
    fun tokenExpiresAt(account: Account): Long? = am.getUserData(account, Keys.TOKEN_EXPIRES)?.toLongOrNull()

    /** Stores the token and expiry from the login/refresh response (`expires_at` in RFC 3339 format). */
    fun setToken(account: Account, token: String, expiresAt: String) {
        setToken(account, token)
        val ms = runCatching { java.time.Instant.parse(expiresAt).toEpochMilli() }.getOrNull()
        am.setUserData(account, Keys.TOKEN_EXPIRES, ms?.toString())
    }

    /** Have the permissions already been requested once after creating the account? */
    fun onboarded(account: Account): Boolean = am.getUserData(account, Keys.ONBOARDED) == "1"
    fun setOnboarded(account: Account) = am.setUserData(account, Keys.ONBOARDED, "1")
    fun setEmail(account: Account, email: String) = am.setUserData(account, Keys.EMAIL, email)

    /** Interval of the automatic sync in minutes, 0 = only on changes and manually */
    fun intervalMinutes(account: Account): Int =
        am.getUserData(account, Keys.INTERVAL)?.toIntOrNull() ?: DEFAULT_INTERVAL_MINUTES

    fun setIntervalMinutes(account: Account, minutes: Int) = am.setUserData(account, Keys.INTERVAL, minutes.toString())

    fun lastSync(account: Account, kind: SyncKind): Long? = am.getUserData(account, Keys.lastSync(kind))?.toLongOrNull()
    fun lastError(account: Account, kind: SyncKind): String? =
        am.getUserData(account, Keys.lastError(kind))?.takeIf { it.isNotBlank() }

    fun recordResult(account: Account, kind: SyncKind, error: String?) {
        if (error == null) am.setUserData(account, Keys.lastSync(kind), System.currentTimeMillis().toString())
        am.setUserData(account, Keys.lastError(kind), error)
    }

    /**
     * Creates or updates the account. An account of another user or server is removed
     * first – Android then deletes its calendars and contacts from the device.
     */
    fun createOrUpdate(
        serverUrl: String, userId: String, email: String, token: String, expiresAt: String,
    ): Account {
        account()?.let { existing ->
            // In local mode the address is empty – AccountManager may then return it as null
            if (serverUrl(existing).orEmpty() == serverUrl && userId(existing) == userId) {
                clearPassword(existing)
                setToken(existing, token, expiresAt)
                setEmail(existing, email)
                return existing
            }
            am.removeAccountExplicitly(existing)
        }
        val account = Account(email, ACCOUNT_TYPE)
        val data = android.os.Bundle().apply {
            putString(Keys.SERVER, serverUrl)
            putString(Keys.USER_ID, userId)
            putString(Keys.EMAIL, email)
            putString(Keys.INTERVAL, DEFAULT_INTERVAL_MINUTES.toString())
        }
        check(am.addAccountExplicitly(account, null, data)) { context.getString(R.string.sync_error_account) }
        setToken(account, token, expiresAt)
        return account
    }

    /** Deletes a password stored by older versions (they kept it as a fallback for signing in again). */
    fun clearStoredPasswords() {
        am.getAccountsByType(ACCOUNT_TYPE).forEach(::clearPassword)
    }

    /**
     * Only if one is stored: AccountManager deletes all auth tokens of the account along with the password, even if
     * there was none – unconditionally, that would sign the sync out on every start of the app's process.
     */
    private fun clearPassword(account: Account) {
        if (am.getPassword(account) != null) am.clearPassword(account)
    }

    /** Removes the account including all synced calendars and contacts on this device. */
    fun remove() {
        am.getAccountsByType(ACCOUNT_TYPE).forEach { am.removeAccountExplicitly(it) }
    }

    companion object {
        const val DEFAULT_INTERVAL_MINUTES = 60
    }
}
