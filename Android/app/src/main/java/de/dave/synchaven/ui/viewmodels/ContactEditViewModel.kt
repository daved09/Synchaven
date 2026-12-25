package de.dave.synchaven.ui.viewmodels

import android.graphics.Bitmap
import android.net.Uri
import androidx.lifecycle.SavedStateHandle
import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import androidx.navigation.toRoute
import de.dave.synchaven.R
import de.dave.synchaven.UiText
import de.dave.synchaven.data.ContactRepository
import de.dave.synchaven.data.FileTransfer
import de.dave.synchaven.data.model.AddressBook
import de.dave.synchaven.data.model.Contact
import de.dave.synchaven.data.model.PostalAddress
import de.dave.synchaven.data.model.TypedValue
import de.dave.synchaven.data.userMessage
import de.dave.synchaven.ui.navigation.ContactEditRoute
import de.dave.synchaven.uiText
import de.dave.synchaven.util.birthdayFromInput
import de.dave.synchaven.util.birthdayToInput
import de.dave.synchaven.util.cleanCategories
import de.dave.synchaven.util.sameCategory
import de.dave.synchaven.util.decodePhoto
import de.dave.synchaven.util.derivedName
import de.dave.synchaven.util.isBlank
import de.dave.synchaven.util.ownName
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch

/** Which list of a contact is being edited */
enum class TypedField { PHONES, EMAILS, URLS }

data class ContactEditUiState(
    val loading: Boolean = true,
    val isNew: Boolean = true,
    val addressBooks: List<AddressBook> = emptyList(),
    /**
     * `fullName` is only kept for contacts without a nickname and name parts (e.g. imported with only FN),
     * otherwise empty: the display name is always built from the nickname or name parts.
     */
    val contact: Contact = Contact(),
    /** Photo shown on the screen */
    val photo: Bitmap? = null,
    /** Changed photo as a data: URL, `""` removes it, `null` leaves it unchanged */
    val newPhoto: String? = null,
    /** A chosen photo is being read */
    val photoLoading: Boolean = false,
    /** Birthday as entered (DD.MM.YYYY or DD.MM.) */
    val birthdayInput: String = "",
    /** Input of a new category */
    val categoryInput: String = "",
    /** Categories of all contacts (suggestions) */
    val allCategories: List<String> = emptyList(),
    /** Show prefix, middle name, suffix and nickname */
    val showAllNameFields: Boolean = false,
    val saving: Boolean = false,
    val error: UiText? = null,
    /** Saved → close the screen; contains the contact's ID */
    val savedId: String? = null,
) {
    val birthdayValid: Boolean get() = birthdayFromInput(birthdayInput) != null
}

class ContactEditViewModel(
    private val repo: ContactRepository,
    private val files: FileTransfer,
    savedStateHandle: SavedStateHandle,
) : ViewModel() {
    private val route = savedStateHandle.toRoute<ContactEditRoute>()
    private val _state = MutableStateFlow(ContactEditUiState(isNew = route.id == null))
    val state = _state.asStateFlow()

    init {
        viewModelScope.launch {
            runCatching {
                val books = repo.ensureAddressBooks()
                val contact = route.id?.let { repo.contact(it) }
                    ?: Contact(
                        addressBookId = route.addressBookId?.takeIf { id -> books.any { it.id == id } }
                            ?: books.firstOrNull()?.id.orEmpty(),
                        phones = listOf(TypedValue("mobile", "")),
                        emails = listOf(TypedValue("home", "")),
                        categories = listOfNotNull(route.category),
                    )
                Triple(books, contact, contact.photo?.let { decodePhoto(it) })
            }.onSuccess { (books, contact, photo) ->
                _state.update {
                    it.copy(
                        loading = false, addressBooks = books,
                        allCategories = cleanCategories(repo.contacts.value.orEmpty().flatMap { c -> c.categories })
                            .sortedWith(String.CASE_INSENSITIVE_ORDER),
                        contact = contact.copy(photo = null, fullName = if (contact.ownName().isEmpty()) contact.fullName else ""),
                        photo = photo,
                        birthdayInput = birthdayToInput(contact.birthday),
                        showAllNameFields = listOf(contact.prefix, contact.additionalNames, contact.suffix, contact.nickname)
                            .any { s -> s.isNotBlank() },
                    )
                }
            }.onFailure { e -> _state.update { it.copy(loading = false, error = e.userMessage()) } }
        }
    }

    fun update(transform: (Contact) -> Contact) = _state.update { it.copy(contact = transform(it.contact), error = null) }

    fun onBirthdayChange(v: String) = _state.update { it.copy(birthdayInput = v, error = null) }

    fun showAllNameFields() = _state.update { it.copy(showAllNameFields = true) }

    // ---------- Photo ----------

    fun setPhoto(uri: Uri) {
        _state.update { it.copy(photoLoading = true, error = null) }
        viewModelScope.launch {
            runCatching { files.readPhoto(uri).let { it to decodePhoto(it) } }
                .onSuccess { (url, bitmap) ->
                    _state.update {
                        it.copy(photoLoading = false, photo = bitmap, newPhoto = url, contact = it.contact.copy(hasPhoto = true))
                    }
                }
                .onFailure { e -> _state.update { it.copy(photoLoading = false, error = e.userMessage()) } }
        }
    }

    fun removePhoto() = _state.update {
        it.copy(photo = null, newPhoto = "", contact = it.contact.copy(hasPhoto = false), error = null)
    }

    // ---------- Categories ----------

    fun onCategoryInput(v: String) = _state.update { it.copy(categoryInput = v, error = null) }

    /** Adds the entered (or a suggested) category; known ones in their existing spelling. */
    fun addCategory(name: String = _state.value.categoryInput) = _state.update { s ->
        val known = s.allCategories.firstOrNull { sameCategory(it, name.trim()) } ?: name
        s.copy(contact = s.contact.copy(categories = cleanCategories(s.contact.categories + known)), categoryInput = "")
    }

    fun removeCategory(name: String) = update { it.copy(categories = it.categories.filterNot { c -> c == name }) }

    // ---------- Phone, email, websites ----------

    private fun Contact.list(field: TypedField) = when (field) {
        TypedField.PHONES -> phones
        TypedField.EMAILS -> emails
        TypedField.URLS -> urls
    }

    private fun Contact.withList(field: TypedField, list: List<TypedValue>) = when (field) {
        TypedField.PHONES -> copy(phones = list)
        TypedField.EMAILS -> copy(emails = list)
        TypedField.URLS -> copy(urls = list)
    }

    fun addTyped(field: TypedField) = update {
        val type = when (field) {
            TypedField.PHONES -> if (it.phones.isEmpty()) "mobile" else "home"
            TypedField.EMAILS -> "home"
            TypedField.URLS -> "home"
        }
        it.withList(field, it.list(field) + TypedValue(type, ""))
    }

    fun updateTyped(field: TypedField, index: Int, value: TypedValue) = update {
        it.withList(field, it.list(field).mapIndexed { i, v -> if (i == index) value else v })
    }

    fun removeTyped(field: TypedField, index: Int) = update {
        it.withList(field, it.list(field).filterIndexed { i, _ -> i != index })
    }

    // ---------- Addresses ----------

    fun addAddress() = update { it.copy(addresses = it.addresses + PostalAddress(type = "home")) }

    fun updateAddress(index: Int, value: PostalAddress) = update {
        it.copy(addresses = it.addresses.mapIndexed { i, a -> if (i == index) value else a })
    }

    fun removeAddress(index: Int) = update { it.copy(addresses = it.addresses.filterIndexed { i, _ -> i != index }) }

    fun save() {
        if (_state.value.categoryInput.isNotBlank()) addCategory()
        val s = _state.value
        val birthday = birthdayFromInput(s.birthdayInput)
        val c = s.contact.copy(
            phones = s.contact.phones.filter { it.value.isNotBlank() }.map { it.copy(value = it.value.trim()) },
            emails = s.contact.emails.filter { it.value.isNotBlank() }.map { it.copy(value = it.value.trim()) },
            urls = s.contact.urls.filter { it.value.isNotBlank() }.map { it.copy(value = it.value.trim()) },
            addresses = s.contact.addresses.filterNot { it.isBlank() },
            birthday = birthday.orEmpty(),
        )
        val error = when {
            birthday == null -> uiText(R.string.error_birthday)
            c.addressBookId.isEmpty() -> uiText(R.string.error_address_book_required)
            c.fullName.isBlank() && c.derivedName().isBlank() -> uiText(R.string.error_contact_empty)
            else -> null
        }
        if (error != null) {
            _state.update { it.copy(error = error) }
            return
        }
        _state.update { it.copy(saving = true, error = null) }
        viewModelScope.launch {
            runCatching {
                val id = route.id
                val input = c.toInput().copy(photo = s.newPhoto)
                if (id == null) repo.createContact(input) else repo.updateContact(id, input)
            }
                .onSuccess { saved -> _state.update { it.copy(saving = false, savedId = saved.id) } }
                .onFailure { e -> _state.update { it.copy(saving = false, error = e.userMessage()) } }
        }
    }
}
