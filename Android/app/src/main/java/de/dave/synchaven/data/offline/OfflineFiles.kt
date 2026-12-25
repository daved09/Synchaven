package de.dave.synchaven.data.offline

import de.dave.synchaven.data.api.AppJson
import de.dave.synchaven.data.model.CalEvent
import de.dave.synchaven.data.model.Contact
import de.dave.synchaven.data.model.Task
import java.io.File
import java.io.FileOutputStream
import java.io.IOException
import java.nio.file.Files
import java.nio.file.StandardCopyOption
import kotlinx.serialization.KSerializer
import kotlinx.serialization.Serializable
import kotlinx.serialization.builtins.ListSerializer
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.jsonObject

/**
 * The [OfflineData] of one account in [dir]. The big lists are stored in separate, immutable files
 * (`events-<n>.json`), so that only changed ones are rewritten. `data.json` holds the rest and names the files that
 * belong to it: replacing it is the single commit point, so a crash leaves either the old or the new state.
 * Not thread-safe.
 *
 * [syncDir] makes renames and new files in a directory durable (platform specific).
 */
class OfflineFiles(val dir: File, private val syncDir: (File) -> Unit = {}) {
    private class Section<T>(
        val name: String,
        val serializer: KSerializer<List<T>>,
        val get: (OfflineData) -> List<T>?,
        val set: (OfflineData, List<T>?) -> OfflineData,
    ) {
        /** What the file [file] on disk contains */
        class Stored<T>(val list: List<T>, val file: String)

        fun read(dir: File, file: String, data: OfflineData): Pair<OfflineData, Stored<T>> {
            val list = AppJson.decodeFromString(serializer, File(dir, file).readText())
            return set(data, list) to Stored(list, file)
        }
    }

    private val sections: List<Section<*>> = listOf(
        Section("events", ListSerializer(CalEvent.serializer()), { it.events }, { d, l -> d.copy(events = l) }),
        Section("contacts", ListSerializer(Contact.serializer()), { it.contacts }, { d, l -> d.copy(contacts = l) }),
        Section("tasks", ListSerializer(Task.serializer()), { it.tasks }, { d, l -> d.copy(tasks = l) }),
    )

    @Serializable
    private data class Header(val sections: Map<String, String> = emptyMap())

    private var stored = mapOf<String, Section.Stored<*>>()
    /** Unreadable files that couldn't be moved aside must not be overwritten */
    private var blocked = false

    private val main = File(dir, MAIN)

    /**
     * Reads the stored state; empty if there is none or it is unreadable ([onError]). With [keepUnreadable] the
     * unreadable files are moved into a subdirectory instead of being overwritten later.
     */
    fun load(keepUnreadable: Boolean, onError: (Exception) -> Unit = {}): OfflineData {
        stored = emptyMap()
        try {
            recoverAtomicFile()
            if (!main.exists()) return OfflineData()
            val text = main.readText()
            var data = AppJson.decodeFromString<OfflineData>(text)
            val names = AppJson.decodeFromString<Header>(text).sections
            val read = mutableMapOf<String, Section.Stored<*>>()
            for (s in sections) {
                val file = names[s.name] ?: continue
                val (next, st) = s.read(dir, file, data)
                data = next
                read[s.name] = st
            }
            stored = read
            deleteUnreferenced()
            return data
        } catch (e: Exception) {
            onError(e)
            if (keepUnreadable) moveAside()
            return OfflineData()
        }
    }

    fun write(data: OfflineData) {
        if (blocked) throw IOException("Unreadable files in $dir, not overwriting them")
        if (!dir.isDirectory && !dir.mkdirs()) throw IOException("Cannot create $dir")
        var version = sectionFiles().maxOfOrNull { SECTION_FILE.matchEntire(it.name)!!.groupValues[1].toLong() } ?: 0
        val next = mutableMapOf<String, Section.Stored<*>>()
        var rest = data
        fun <T> store(s: Section<T>) {
            val list = s.get(data) ?: return
            rest = s.set(rest, null)
            val old = stored[s.name]
            // List.equals checks the reference first
            next[s.name] = if (old != null && old.list == list) Section.Stored(list, old.file) else {
                val file = "${s.name}-${++version}.json"
                writeSynced(File(dir, file), AppJson.encodeToString(s.serializer, list))
                Section.Stored(list, file)
            }
        }
        sections.forEach { store(it) }
        // The new files must be on disk before something refers to them
        syncDir(dir)

        val json = AppJson.encodeToJsonElement(OfflineData.serializer(), rest).jsonObject +
            ("sections" to JsonObject(next.mapValues { JsonPrimitive(it.value.file) }))
        val tmp = File(dir, "$MAIN.new")
        writeSynced(tmp, JsonObject(json).toString())
        Files.move(tmp.toPath(), main.toPath(), StandardCopyOption.ATOMIC_MOVE, StandardCopyOption.REPLACE_EXISTING)
        // The commit must be on disk before the old files are gone
        syncDir(dir)
        stored = next
        deleteUnreferenced()
    }

    /** What `android.util.AtomicFile` (used before) may have left behind after a crash */
    private fun recoverAtomicFile() {
        val backup = File(dir, "$MAIN.bak")
        // Android 10: a backup means the write of the main file didn't finish
        if (backup.exists()) Files.move(backup.toPath(), main.toPath(), StandardCopyOption.REPLACE_EXISTING)
        // Never committed, possibly incomplete
        File(dir, "$MAIN.new").delete()
    }

    private fun sectionFiles(): List<File> = dir.listFiles().orEmpty().filter { SECTION_FILE.matches(it.name) }

    private fun deleteUnreferenced() {
        val used = stored.values.map { it.file }.toSet()
        sectionFiles().forEach { if (it.name !in used) it.delete() }
    }

    private fun moveAside() {
        val files = sectionFiles() + listOf(main, File(dir, "$MAIN.bak")).filter { it.exists() }
        val aside = File(dir, "unreadable-${System.currentTimeMillis()}")
        aside.mkdirs()
        // All must be tried, so no short-circuit
        blocked = files.map { it.renameTo(File(aside, it.name)) }.any { !it }
    }

    private fun writeSynced(file: File, text: String) {
        FileOutputStream(file).use {
            it.write(text.encodeToByteArray())
            it.fd.sync()
        }
    }

    private companion object {
        const val MAIN = "data.json"
        val SECTION_FILE = Regex("""(?:events|contacts|tasks)-(\d+)\.json""")
    }
}
