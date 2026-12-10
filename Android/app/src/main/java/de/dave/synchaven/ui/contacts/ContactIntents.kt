package de.dave.synchaven.ui.contacts

import android.content.Context
import android.content.Intent
import android.net.Uri
import androidx.core.net.toUri

/** Opens the dialer with the number (the user still has to start the call). */
fun Context.dial(phone: String) = launch(Intent(Intent.ACTION_DIAL, "tel:${Uri.encode(phone)}".toUri()))

/** Opens the messaging app with a text message to the number. */
fun Context.sendSms(phone: String) = launch(Intent(Intent.ACTION_SENDTO, "smsto:${Uri.encode(phone)}".toUri()))

/** Opens the email app with a new email to the address. */
fun Context.sendEmail(email: String) = launch(Intent(Intent.ACTION_SENDTO, "mailto:${Uri.encode(email.trim())}".toUri()))

/** Starts the activity; does nothing if no app can handle it. */
private fun Context.launch(intent: Intent) {
    runCatching { startActivity(intent) }
}
