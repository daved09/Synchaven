package de.dave.synchaven.data

import de.dave.synchaven.data.api.AppJson
import de.dave.synchaven.data.model.Contact
import de.dave.synchaven.data.model.EventInput
import de.dave.synchaven.data.model.TaskInput
import de.dave.synchaven.data.offline.OfflineData
import de.dave.synchaven.data.offline.OfflineFiles
import de.dave.synchaven.data.offline.PendingOp
import de.dave.synchaven.data.offline.toLocalEvent
import de.dave.synchaven.data.offline.toLocalTask
import java.io.File
import org.junit.Assert.assertEquals
import org.junit.Assert.assertThrows
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder

class OfflineFilesTest {
    @get:Rule
    val tmp = TemporaryFolder()

    private val dir by lazy { File(tmp.root, "account") }

    private fun event(title: String) = EventInput(
        calendarId = "c1", title = title, description = "", location = "",
        start = "2026-11-23T09:00:00Z", end = "2026-11-23T10:00:00Z", allDay = false, timezone = "UTC", rrule = null, exdates = emptyList(),
    ).toLocalEvent("e1")

    private val data = OfflineData(
        events = listOf(event("A")),
        contacts = listOf(Contact(id = "p1", addressBookId = "b1", fullName = "P")),
        tasks = listOf(TaskInput(listId = "l1", title = "T").toLocalTask("t1")),
        outbox = listOf(PendingOp.DeleteEvent("x")),
        idMap = mapOf("local-1" to "s1"),
    )
    private val changed = data.copy(events = listOf(event("B")), outbox = emptyList())

    private fun load(keep: Boolean = false, d: File = dir) = OfflineFiles(d).load(keep)
    private fun names(d: File = dir) = d.list().orEmpty().sorted()
    private val committed = listOf("contacts-2.json", "data.json", "events-1.json", "tasks-3.json")

    @Test
    fun roundtrip() {
        OfflineFiles(dir).write(data)
        assertEquals(data, load())
        assertEquals(committed, names())
    }

    @Test
    fun nullAndEmptySectionsStayDifferent() {
        val d = OfflineData(events = emptyList())
        OfflineFiles(dir).write(d)
        assertEquals(d, load())
    }

    @Test
    fun oldFormatIsReadAndMigratedOnWrite() {
        dir.mkdirs()
        File(dir, "data.json").writeText(AppJson.encodeToString(OfflineData.serializer(), data))
        val files = OfflineFiles(dir)
        assertEquals(data, files.load(false))
        files.write(changed)
        assertEquals(changed, load())
        assertEquals(committed, names())
    }

    @Test
    fun atomicFileLeftoversAreRecovered() {
        dir.mkdirs()
        File(dir, "data.json.bak").writeText(AppJson.encodeToString(OfflineData.serializer(), data))
        File(dir, "data.json").writeText("{\"even")
        File(dir, "data.json.new").writeText("{")
        assertEquals(data, load(keep = true))
        assertEquals(listOf("data.json"), names())
    }

    @Test
    fun onlyChangedSectionsAreRewritten() {
        val files = OfflineFiles(dir)
        files.write(data)
        // Equal but not identical lists are not rewritten either
        files.write(data.copy(contacts = data.contacts!!.toList(), events = changed.events))
        assertEquals(listOf("contacts-2.json", "data.json", "events-4.json", "tasks-3.json"), names())
        // Also after loading again
        val again = OfflineFiles(dir)
        again.write(again.load(false).copy(lastSync = "now"))
        assertEquals(listOf("contacts-2.json", "data.json", "events-4.json", "tasks-3.json"), names())
    }

    /** [step] 1: after the section files, 2: after replacing the main file */
    private fun crashAt(step: Int, expected: OfflineData) {
        OfflineFiles(dir).write(data)
        var calls = 0
        val files = OfflineFiles(dir) { if (++calls == step) error("crash") }
        files.load(false)
        assertThrows(IllegalStateException::class.java) { files.write(changed) }
        assertEquals(expected, load(keep = true))
        // Orphans are gone
        assertEquals(4, names().size)
    }

    @Test
    fun crashBeforeCommitKeepsOldState() = crashAt(1, data)

    @Test
    fun crashAfterCommitKeepsNewState() = crashAt(2, changed)

    @Test
    fun partiallyWrittenFilesAreIgnoredAndRemoved() {
        OfflineFiles(dir).write(data)
        File(dir, "events-9.json").writeText("[{")
        File(dir, "data.json.new").writeText("{")
        assertEquals(data, load())
        assertEquals(committed, names())
    }

    @Test
    fun missingSectionMakesTheStoreUnreadableAndKeepsTheFiles() {
        OfflineFiles(dir).write(data)
        File(dir, "events-1.json").delete()
        val files = OfflineFiles(dir)
        assertEquals(OfflineData(), files.load(keepUnreadable = true))
        files.write(OfflineData(events = emptyList()))
        val aside = dir.listFiles()!!.single { it.isDirectory }
        assertEquals(listOf("contacts-2.json", "data.json", "tasks-3.json"), names(aside))
        assertEquals(OfflineData(events = emptyList()), load())
    }

    @Test
    fun missingSectionOfAServerAccountIsDiscarded() {
        OfflineFiles(dir).write(data)
        File(dir, "tasks-3.json").delete()
        assertEquals(OfflineData(), load(keep = false))
        assertTrue(dir.listFiles()!!.none { it.isDirectory })
    }

    @Test
    fun accountsAreIndependent() {
        val other = File(tmp.root, "other")
        val a = OfflineFiles(dir)
        val b = OfflineFiles(other)
        a.write(data)
        b.write(data)
        a.write(changed)
        b.write(data.copy(lastSync = "now"))
        assertEquals(changed, load())
        assertEquals(data.copy(lastSync = "now"), load(d = other))
    }
}
