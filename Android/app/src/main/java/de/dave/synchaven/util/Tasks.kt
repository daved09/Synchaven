package de.dave.synchaven.util

import de.dave.synchaven.R
import de.dave.synchaven.UiText
import de.dave.synchaven.data.TaskOrder
import de.dave.synchaven.data.model.Occurrence
import de.dave.synchaven.data.model.TASK_SORT_DUE
import de.dave.synchaven.data.model.TASK_SORT_MANUAL
import de.dave.synchaven.data.model.Task
import de.dave.synchaven.data.model.TaskList
import de.dave.synchaven.toUiText
import de.dave.synchaven.uiText
import java.time.Duration
import java.time.Instant
import java.time.LocalDate
import java.time.LocalDateTime
import java.time.LocalTime
import java.time.ZoneId
import java.time.ZoneOffset

/** Prefix of the IDs under which tasks appear in the calendar (separate from event IDs) */
const val TASK_PREFIX = "task:"

/** Height of a timed task in the time grid */
const val TASK_MINUTES = 30L

/** Colour of all tasks (in the calendar, the task screen and reminders); task lists have no colour of their own */
const val TASK_COLOR = "#1A73E8"

/** Due date in local time (all-day: midnight of the day); `null` = without date */
fun Task.dueLocal(zone: ZoneId = deviceZone()): LocalDateTime? {
    val d = due ?: return null
    return runCatching { if (allDay) allDayToLocal(d).atStartOfDay() else parseInstant(d).toLocal(zone) }.getOrNull()
}

/** Due date for the API: all-day as midnight UTC of the day, otherwise the point in time in UTC; without date `null`. */
fun taskDue(date: LocalDate?, time: LocalTime?, zone: ZoneId = deviceZone()): String? = when {
    date == null -> null
    time == null -> localToAllDay(date)
    else -> date.atTime(time).toInstant(zone).toString()
}

/** Task as a calendar entry: all-day for one day, with a time [TASK_MINUTES] minutes. */
fun Task.toViewEvent(color: String, zone: ZoneId = deviceZone()): ViewEvent? {
    val start = dueLocal(zone) ?: return null
    val end = if (allDay) start.plusDays(1) else start.plusMinutes(TASK_MINUTES)
    val occ = Occurrence(
        id = TASK_PREFIX + id,
        eventId = id,
        calendarId = listId,
        title = title,
        description = notes,
        start = due!!,
        end = if (allDay) localToAllDay(end.toLocalDate()) else end.toInstant(zone).toString(),
        allDay = allDay,
    )
    return ViewEvent(occ, start, end, color, task = this)
}

/** Recurring: checking off moves the task to its next due date instead of completing it */
val Task.isRecurring: Boolean get() = !rrule.isNullOrBlank() && due != null && parentId == null

/**
 * Next due date and remaining rule of a recurring task checked off at [now] – like `next_task_due` in
 * backend/crates/domain/src/recurrence.rs: the first occurrence after the old due date that is still ahead (timed: after [now],
 * all-day: after today in the task's time zone); COUNT is reduced by the occurrences used up.
 * `null` if the task doesn't recur or the series has ended.
 */
fun Task.nextOccurrence(now: Instant = Instant.now()): Pair<String, String>? {
    if (!isRecurring) return null
    val rule = rrule!!
    val start = runCatching { parseInstant(due!!) }.getOrNull() ?: return null
    val zone = runCatching { ZoneId.of(timezone) }.getOrDefault(ZoneOffset.UTC)
    val threshold = if (allDay) maxOf(start, now.atZone(zone).toLocalDate().atStartOfDay(ZoneOffset.UTC).toInstant()) else maxOf(start, now)
    val all = RRuleExpander.occurrences(
        start, start, zone, allDay, rule, emptySet(), start, threshold.plus(Duration.ofDays(366L * 30)),
    )
    val index = all.indexOfFirst { it > threshold }.takeIf { it >= 0 } ?: return null
    val left = rule.split(';').joinToString(";") { part ->
        if (part.substringBefore('=').trim().equals("COUNT", ignoreCase = true)) {
            "COUNT=" + ((part.substringAfter('=').trim().toIntOrNull() ?: 1) - index).coerceAtLeast(1)
        } else part
    }
    val next = all[index]
    return (if (allDay) localToAllDay(next.atZone(ZoneOffset.UTC).toLocalDate()) else next.toString()) to left
}

/** Tasks with a due date from visible lists – for the calendar views */
fun calendarTasks(lists: List<TaskList>, tasks: List<Task>, zone: ZoneId = deviceZone()): List<ViewEvent> {
    val visible = lists.filter { it.visible }.associateBy { it.id }
    return tasks.mapNotNull { t -> if (t.listId in visible) t.toViewEvent(TASK_COLOR, zone) else null }
}

/**
 * Open top-level tasks of a list in the list's order: own order ([TASK_SORT_MANUAL]) or by due date, without date
 * last. Open subtasks without an open parent task in the list are listed here too, so nothing gets lost.
 */
fun openTasks(tasks: List<Task>, listId: String, sortBy: String = TASK_SORT_DUE): List<Task> {
    val open = tasks.filter { it.listId == listId && !it.completed }
    val openIds = open.mapTo(HashSet()) { it.id }
    val byDue = compareBy<Task>({ it.due == null }, { it.due?.let(::parseInstant) }, { it.createdAt }, { it.id })
    return open.filter { it.parentId == null || it.parentId !in openIds }
        .sortedWith(if (sortBy == TASK_SORT_MANUAL) TaskOrder else byDue)
}

/** Open subtasks per open top-level task of the list, in their own order */
fun openSubtasks(tasks: List<Task>, listId: String): Map<String, List<Task>> =
    tasks.filter { it.listId == listId && !it.completed && it.parentId != null }
        .sortedWith(TaskOrder)
        .groupBy { it.parentId!! }

/** Completed tasks of a list, most recently completed first */
fun completedTasks(tasks: List<Task>, listId: String): List<Task> =
    tasks.filter { it.listId == listId && it.completed }.sortedByDescending { it.completedAt.orEmpty() }

/** Overdue: open and due date passed (all-day: before today) */
fun Task.isOverdue(now: LocalDateTime = LocalDateTime.now(), zone: ZoneId = deviceZone()): Boolean {
    if (completed) return false
    val d = dueLocal(zone) ?: return false
    return if (allDay) d.toLocalDate() < now.toLocalDate() else d < now
}

/** Feedback after checking off ([completed]) or reopening: a recurring task that stayed open says when it is due next */
fun completedMessage(completed: Boolean, saved: Task): UiText {
    val next = saved.dueText().takeIf { completed && !saved.completed }
    return when {
        next != null -> uiText(R.string.msg_task_done_next, next)
        completed -> uiText(R.string.msg_task_done)
        else -> uiText(R.string.msg_task_reopened)
    }
}

/** Short due date for lists: "Today", "Tomorrow", "Yesterday" or "Tue, Nov 24", with the time if set */
fun Task.dueText(today: LocalDate = LocalDate.now(), zone: ZoneId = deviceZone()): UiText? {
    val d = dueLocal(zone) ?: return null
    val day = d.toLocalDate()
    val dayText = when (day) {
        today -> uiText(R.string.task_due_today)
        today.plusDays(1) -> uiText(R.string.task_due_tomorrow)
        today.minusDays(1) -> uiText(R.string.task_due_yesterday)
        else -> day.format(if (day.year == today.year) FMT_TASK_DAY else FMT_TASK_DAY_YEAR).toUiText()
    }
    return if (allDay) dayText else uiText(R.string.task_due_with_time, dayText, d.format(FMT_TIME))
}
