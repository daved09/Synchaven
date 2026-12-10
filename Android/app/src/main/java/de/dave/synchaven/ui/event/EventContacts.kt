package de.dave.synchaven.ui.event

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.outlined.Message
import androidx.compose.material.icons.outlined.Add
import androidx.compose.material.icons.outlined.Call
import androidx.compose.material.icons.outlined.Close
import androidx.compose.material.icons.outlined.Mail
import androidx.compose.material.icons.outlined.PeopleOutline
import androidx.compose.material.icons.outlined.Search
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Checkbox
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.InputChip
import androidx.compose.material3.InputChipDefaults
import androidx.compose.material3.ListItem
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import de.dave.synchaven.R
import de.dave.synchaven.data.model.Contact
import de.dave.synchaven.data.model.TypedValue
import de.dave.synchaven.ui.contacts.Avatar
import de.dave.synchaven.ui.contacts.dial
import de.dave.synchaven.ui.contacts.sendEmail
import de.dave.synchaven.ui.contacts.sendSms
import de.dave.synchaven.util.matches
import de.dave.synchaven.util.mobileFirst
import de.dave.synchaven.util.realName
import de.dave.synchaven.util.realNameText
import de.dave.synchaven.util.subtitle
import de.dave.synchaven.util.typeLabel

/**
 * Contacts linked to an event, with buttons to call them, send a text message or write an email.
 * With several numbers or addresses, the button opens a menu to choose one. The name opens the contact.
 */
@Composable
fun EventContactList(contacts: List<Contact>, onOpenContact: (String) -> Unit) {
    if (contacts.isEmpty()) return
    val context = LocalContext.current
    Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.Top) {
        Icon(
            Icons.Outlined.PeopleOutline, stringResource(R.string.event_contacts),
            tint = MaterialTheme.colorScheme.onSurfaceVariant,
            modifier = Modifier.padding(top = 10.dp).size(20.dp),
        )
        Spacer(Modifier.size(16.dp))
        Column(Modifier.weight(1f)) {
            for (c in contacts) {
                val name = c.realNameText().asString()
                Row(Modifier.fillMaxWidth().heightIn(min = 44.dp), verticalAlignment = Alignment.CenterVertically) {
                    Row(
                        Modifier.weight(1f).clickable { onOpenContact(c.id) }.padding(vertical = 4.dp),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Avatar(c, 32)
                        Spacer(Modifier.size(12.dp))
                        Text(name, style = MaterialTheme.typography.bodyLarge, maxLines = 1, overflow = TextOverflow.Ellipsis)
                    }
                    ContactAction(Icons.Outlined.Call, stringResource(R.string.contact_call), name, c.phones, phone = true, context::dial)
                    ContactAction(
                        Icons.AutoMirrored.Outlined.Message, stringResource(R.string.contact_sms), name, mobileFirst(c.phones),
                        phone = true, context::sendSms,
                    )
                    ContactAction(Icons.Outlined.Mail, stringResource(R.string.contact_email), name, c.emails, phone = false, context::sendEmail)
                }
            }
        }
    }
}

/** Button for one way of reaching the contact; nothing without values, a menu with several. */
@Composable
private fun ContactAction(
    icon: ImageVector,
    label: String,
    name: String,
    values: List<TypedValue>,
    phone: Boolean,
    onPick: (String) -> Unit,
) {
    if (values.isEmpty()) return
    var menu by remember { mutableStateOf(false) }
    Box {
        IconButton(onClick = { if (values.size == 1) onPick(values[0].value) else menu = true }) {
            Icon(icon, stringResource(R.string.event_contact_action, label, name), tint = MaterialTheme.colorScheme.primary)
        }
        DropdownMenu(expanded = menu, onDismissRequest = { menu = false }) {
            for (v in values) {
                DropdownMenuItem(
                    text = {
                        Column {
                            Text(v.value)
                            Text(
                                typeLabel(v.type, phone).asString(), style = MaterialTheme.typography.bodySmall,
                                color = MaterialTheme.colorScheme.onSurfaceVariant,
                            )
                        }
                    },
                    onClick = { menu = false; onPick(v.value) },
                )
            }
        }
    }
}

/**
 * Editor for the contacts linked to an event: chips of the chosen contacts (in the order they were added) and a
 * dialog with search to add more. [all] is `null` while the contacts are still loading.
 */
@OptIn(ExperimentalLayoutApi::class)
@Composable
fun EventContactPicker(selected: List<String>, all: List<Contact>?, onChange: (List<String>) -> Unit) {
    var picking by remember { mutableStateOf(false) }
    val byId = remember(all) { all.orEmpty().associateBy { it.id } }
    Row(verticalAlignment = Alignment.Top) {
        Icon(
            Icons.Outlined.PeopleOutline, null, tint = MaterialTheme.colorScheme.onSurfaceVariant,
            modifier = Modifier.padding(top = 12.dp),
        )
        Spacer(Modifier.size(12.dp))
        FlowRow(
            Modifier.weight(1f),
            horizontalArrangement = Arrangement.spacedBy(8.dp),
            verticalArrangement = Arrangement.Center,
        ) {
            for (id in selected) {
                // Contacts that are not loaded (yet) are shown once they are known
                val c = byId[id] ?: continue
                val name = c.realNameText().asString()
                InputChip(
                    selected = false,
                    onClick = { onChange(selected - id) },
                    label = { Text(name, maxLines = 1, overflow = TextOverflow.Ellipsis) },
                    avatar = { Avatar(c, InputChipDefaults.AvatarSize.value.toInt()) },
                    trailingIcon = {
                        Icon(Icons.Outlined.Close, stringResource(R.string.event_remove_contact, name), Modifier.size(InputChipDefaults.IconSize))
                    },
                )
            }
            TextButton(onClick = { picking = true }, enabled = all != null) {
                if (all == null) CircularProgressIndicator(Modifier.size(18.dp), strokeWidth = 2.dp)
                else Icon(Icons.Outlined.Add, null, Modifier.size(18.dp))
                Spacer(Modifier.size(8.dp))
                Text(stringResource(R.string.event_add_contacts))
            }
        }
    }
    if (picking && all != null) {
        ContactPickerDialog(selected, all, onDone = { onChange(it); picking = false }, onDismiss = { picking = false })
    }
}

@Composable
private fun ContactPickerDialog(
    initial: List<String>,
    all: List<Contact>,
    onDone: (List<String>) -> Unit,
    onDismiss: () -> Unit,
) {
    var chosen by remember { mutableStateOf(initial) }
    var query by remember { mutableStateOf("") }
    val sorted = remember(all) { all.sortedWith(compareBy(String.CASE_INSENSITIVE_ORDER) { it.realName() }) }
    AlertDialog(
        onDismissRequest = onDismiss,
        title = { Text(stringResource(R.string.event_add_contacts)) },
        text = {
            Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                OutlinedTextField(
                    value = query, onValueChange = { query = it }, singleLine = true,
                    leadingIcon = { Icon(Icons.Outlined.Search, null) },
                    placeholder = { Text(stringResource(R.string.event_search_contacts)) },
                    modifier = Modifier.fillMaxWidth(),
                )
                val matches = sorted.filter { it.matches(query) }
                if (matches.isEmpty()) {
                    Text(
                        stringResource(R.string.event_no_contacts_found), color = MaterialTheme.colorScheme.onSurfaceVariant,
                        modifier = Modifier.padding(vertical = 16.dp),
                    )
                }
                LazyColumn(Modifier.heightIn(max = 400.dp)) {
                    items(matches, key = { it.id }) { c ->
                        val checked = c.id in chosen
                        val toggle = { chosen = if (checked) chosen - c.id else chosen + c.id }
                        ListItem(
                            leadingContent = { Avatar(c, 36) },
                            headlineContent = { Text(c.realNameText().asString(), maxLines = 1, overflow = TextOverflow.Ellipsis) },
                            supportingContent = c.subtitle().takeIf { it.isNotBlank() }?.let { s -> { Text(s, maxLines = 1, overflow = TextOverflow.Ellipsis) } },
                            trailingContent = { Checkbox(checked = checked, onCheckedChange = { toggle() }) },
                            modifier = Modifier.clickable(onClick = toggle),
                        )
                    }
                }
            }
        },
        confirmButton = {
            TextButton(onClick = { onDone(chosen) }) { Text(stringResource(R.string.action_ok)) }
        },
        dismissButton = { TextButton(onClick = onDismiss) { Text(stringResource(R.string.action_cancel)) } },
    )
}
