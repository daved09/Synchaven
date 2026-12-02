package de.dave.synchaven.data

import de.dave.synchaven.data.api.AppJson
import de.dave.synchaven.data.model.Task
import de.dave.synchaven.data.model.TaskInput
import de.dave.synchaven.data.offline.toLocalTask
import de.dave.synchaven.data.offline.withCompleted
import de.dave.synchaven.util.isRecurring
import de.dave.synchaven.util.nextOccurrence
import java.time.Instant
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

/** Recurring tasks – the same cases as `next_task_due` in backend/test/recurrence.rs */
class TaskRecurrenceTest {
    private fun task(due: String, rrule: String, allDay: Boolean = true, tz: String = "UTC") =
        Task("t", "l1", "Miete", due = due, allDay = allDay, rrule = rrule, timezone = tz)

    private fun at(s: String) = Instant.parse(s)

    @Test
    fun doneEarlyMovesOneStep() {
        val next = task("2026-12-01T00:00:00Z", "FREQ=MONTHLY;BYMONTHDAY=1").nextOccurrence(at("2026-11-28T10:00:00Z"))
        assertEquals("2027-01-01T00:00:00Z" to "FREQ=MONTHLY;BYMONTHDAY=1", next)
    }

    @Test
    fun overdueAllDayTaskJumpsPastToday() {
        assertEquals("2026-11-30T00:00:00Z", task("2026-11-25T00:00:00Z", "FREQ=DAILY").nextOccurrence(at("2026-11-29T10:00:00Z"))?.first)
        assertEquals(
            "2026-11-30T00:00:00Z",
            task("2026-11-23T00:00:00Z", "FREQ=WEEKLY;BYDAY=MO").nextOccurrence(at("2026-11-25T09:00:00Z"))?.first,
        )
    }

    @Test
    fun allDayTodayFollowsTheTimeZone() {
        // 00:30 in Berlin on Nov 30 is still Nov 29 in UTC
        val t = task("2026-11-29T00:00:00Z", "FREQ=DAILY", tz = "Europe/Berlin")
        assertEquals("2026-12-01T00:00:00Z", t.nextOccurrence(at("2026-11-29T23:30:00Z"))?.first)
    }

    @Test
    fun timedTaskKeepsLocalTime() {
        val daily = task("2026-11-28T07:00:00Z", "FREQ=DAILY", allDay = false, tz = "Europe/Berlin")
        assertEquals("2026-11-29T07:00:00Z", daily.nextOccurrence(at("2026-11-29T06:00:00Z"))?.first)
        // 08:00 Berlin across the change to summer time
        val weekly = task("2027-03-22T07:00:00Z", "FREQ=WEEKLY", allDay = false, tz = "Europe/Berlin")
        assertEquals("2027-03-29T06:00:00Z", weekly.nextOccurrence(at("2027-03-20T00:00:00Z"))?.first)
    }

    @Test
    fun countIsReducedAndSeriesEnds() {
        val next = task("2026-11-02T00:00:00Z", "FREQ=WEEKLY;COUNT=3").nextOccurrence(at("2026-11-12T00:00:00Z"))
        assertEquals("2026-11-16T00:00:00Z" to "FREQ=WEEKLY;COUNT=1", next)
        assertNull(task(next!!.first, next.second).nextOccurrence(at("2026-11-16T09:00:00Z")))
        assertNull(task("2026-11-30T00:00:00Z", "FREQ=DAILY;UNTIL=20261130T235959Z").nextOccurrence(at("2026-11-30T08:00:00Z")))
    }

    @Test
    fun onlyTopLevelTasksWithDateRecur() {
        assertTrue(task("2026-11-30T00:00:00Z", "FREQ=DAILY").isRecurring)
        assertFalse(task("2026-11-30T00:00:00Z", "FREQ=DAILY").copy(parentId = "p").isRecurring)
        assertFalse(Task("t", "l1", "x", rrule = "FREQ=DAILY").isRecurring)
        // Saved locally like the server: the rule goes with the date
        val undated = TaskInput("l1", "x", rrule = "FREQ=DAILY").toLocalTask("t")
        assertNull(undated.rrule)
        val dated = TaskInput("l1", "x", due = "2026-11-30T00:00:00Z", rrule = "rrule:freq=daily", timezone = "Europe/Berlin").toLocalTask("t")
        assertEquals("FREQ=DAILY", dated.rrule)
        assertEquals("Europe/Berlin", dated.timezone)
        // Editing keeps the time zone if none is sent
        assertEquals("Europe/Berlin", TaskInput("l1", "x").toLocalTask("t", base = dated).timezone)
    }

    @Test
    fun rruleIsAlwaysSentAndTimezoneOnlyWhenSet() {
        val json = AppJson.encodeToString(TaskInput.serializer(), TaskInput("l1", "A"))
        // `null` ends the recurrence; a missing time zone keeps it
        assertTrue(json, json.contains("\"rrule\":null"))
        assertFalse(json, json.contains("timezone"))
        val t = Task("t", "l1", "x", due = "2026-11-30T00:00:00Z", rrule = "FREQ=DAILY", timezone = "Europe/Berlin")
        assertEquals("FREQ=DAILY", t.toInput().rrule)
        assertEquals("Europe/Berlin", t.toInput().timezone)
    }

    @Test
    fun advancingReopensSubtasks() {
        val set: (Task, Boolean) -> Task = { t, done -> t.withCompleted(done, "2026-11-29T12:00:00Z") }
        val parent = task("2026-11-29T00:00:00Z", "FREQ=WEEKLY")
        val sub = Task("s", "l1", "Bad", parentId = "t", completed = true, completedAt = "2026-11-29T11:00:00Z")
        val other = Task("o", "l1", "Steuer", completed = true, completedAt = "2026-11-29T11:00:00Z")
        val out = listOf(parent, sub, other).withRecurrenceAdvanced("t", "2026-12-06T00:00:00Z", "FREQ=WEEKLY", set)
        assertEquals("2026-12-06T00:00:00Z", out[0].due)
        assertFalse(out[0].completed)
        assertFalse(out[1].completed)
        assertTrue(out[2].completed)
    }
}
