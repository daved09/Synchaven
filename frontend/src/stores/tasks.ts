import { defineStore } from 'pinia'
import { computed, ref } from 'vue'
import { api } from '@/api/client'
import type { Task, TaskInput, TaskList, TaskListInput, TaskSortBy, ViewEvent } from '@/api/types'
import { addDays, addMinutes, allDayToLocal, localToAllDay } from '@/utils/date'

/** Prefix of the IDs under which tasks appear in the calendar (separate from event IDs) */
export const TASK_PREFIX = 'task:'
/** Colour of all tasks (in the calendar, the board and the dialogs); task lists have no colour of their own */
export const TASK_COLOR = '#1A73E8'
/** Height of a timed task in the time grid */
const TASK_MINUTES = 30

/** Due date as a local date (all-day: local midnight) */
export function taskDueDate(t: Task): Date | null {
  if (!t.due) return null
  return t.all_day ? allDayToLocal(t.due) : new Date(t.due)
}

/** Recurring: checking off moves the task to its next due date instead of completing it */
export function isRecurring(t: Task): boolean {
  return !!t.rrule && !!t.due && !t.parent_id
}

/** Input for saving an existing task with changed fields */
export function taskInput(t: Task, patch: Partial<TaskInput> = {}): TaskInput {
  return { list_id: t.list_id, title: t.title, notes: t.notes, due: t.due, all_day: t.all_day, ...patch }
}

function toViewEvent(t: Task): ViewEvent | null {
  const startDate = taskDueDate(t)
  if (!startDate) return null
  const endDate = t.all_day ? addDays(startDate, 1) : addMinutes(startDate, TASK_MINUTES)
  return {
    id: TASK_PREFIX + t.id,
    event_id: t.id,
    calendar_id: t.list_id,
    title: t.title,
    description: t.notes,
    location: '',
    start: t.due!,
    end: t.all_day ? localToAllDay(endDate) : endDate.toISOString(),
    all_day: t.all_day,
    timezone: '',
    recurring: false,
    rrule: null,
    contact_id: null,
    contact_ids: [],
    read_only: false,
    reminders: null,
    startDate,
    endDate,
    color: TASK_COLOR,
    task: t,
  }
}

function byCreated(a: Task, b: Task) {
  return a.created_at.localeCompare(b.created_at) || a.id.localeCompare(b.id)
}
/** Order of a list sorted by due date: undated last */
export function byDue(a: Task, b: Task) {
  if (!a.due !== !b.due) return a.due ? -1 : 1
  return (a.due ?? '').localeCompare(b.due ?? '') || byCreated(a, b)
}
/** Manual order (as in the backend) */
export function byPosition(a: Task, b: Task) {
  return a.position - b.position || byCreated(a, b)
}

export const useTasksStore = defineStore('tasks', () => {
  const lists = ref<TaskList[]>([])
  const tasks = ref<Task[]>([])
  const listById = computed(() => new Map(lists.value.map((l) => [l.id, l])))
  const visibleListIds = computed(() => new Set(lists.value.filter((l) => l.visible).map((l) => l.id)))

  /** Tasks with a due date from visible lists – for the calendar views */
  const calendarEvents = computed<ViewEvent[]>(() =>
    tasks.value
      .filter((t) => visibleListIds.value.has(t.list_id))
      .map(toViewEvent)
      .filter((e): e is ViewEvent => e !== null),
  )

  function openCount(listId: string) {
    return tasks.value.filter((t) => t.list_id === listId && !t.completed).length
  }
  function sortOf(listId: string): TaskSortBy {
    return listById.value.get(listId)?.sort_by ?? 'manual'
  }
  /** Open top-level tasks of a list in the list's order (manual, or by due date with undated last).
   *  Open subtasks without an open parent task in the list are listed here too, so nothing gets lost. */
  function openOf(listId: string) {
    const open = tasks.value.filter((t) => t.list_id === listId && !t.completed)
    const openIds = new Set(open.map((t) => t.id))
    return open
      .filter((t) => !t.parent_id || !openIds.has(t.parent_id))
      .sort(sortOf(listId) === 'due' ? byDue : byPosition)
  }
  /** Subtasks of a task in their manual order */
  function subtasksOf(id: string) {
    return tasks.value.filter((t) => t.parent_id === id).sort(byPosition)
  }
  /** Completed tasks of a list, most recently completed first */
  function completedOf(listId: string) {
    return tasks.value
      .filter((t) => t.list_id === listId && t.completed)
      .sort((a, b) => (b.completed_at ?? '').localeCompare(a.completed_at ?? ''))
  }

  async function load() {
    const [l, t] = await Promise.all([api.taskLists(), api.tasks()])
    lists.value = l
    tasks.value = t
  }
  function put(t: Task) {
    tasks.value = tasks.value.some((x) => x.id === t.id)
      ? tasks.value.map((x) => (x.id === t.id ? t : x))
      : [...tasks.value, t]
    return t
  }

  // --- Lists ---
  async function createList(data: TaskListInput) {
    const l = await api.createTaskList(data)
    lists.value.push(l)
    return l
  }
  async function updateList(id: string, data: TaskListInput) {
    const l = await api.updateTaskList(id, data)
    lists.value = lists.value.map((x) => (x.id === id ? l : x))
    return l
  }
  async function removeList(id: string) {
    await api.deleteTaskList(id)
    lists.value = lists.value.filter((x) => x.id !== id)
    tasks.value = tasks.value.filter((t) => t.list_id !== id)
  }
  async function toggleListVisible(list: TaskList) {
    list.visible = !list.visible // optimistic
    try {
      await updateList(list.id, { name: list.name, visible: list.visible })
    } catch (e) {
      list.visible = !list.visible
      throw e
    }
  }
  /** Switch between own order and by due date – visible immediately, reverted on error */
  async function setSortBy(list: TaskList, sortBy: TaskSortBy) {
    const before = list.sort_by
    list.sort_by = sortBy
    try {
      await updateList(list.id, { name: list.name, sort_by: sortBy })
    } catch (e) {
      list.sort_by = before
      throw e
    }
  }
  /** Moves a list behind `after` among all lists (`null` = first) – visible immediately, reverted on error */
  let listSeq = 0
  async function moveList(list: TaskList, after: string | null) {
    const seq = ++listSeq
    const snapshot = lists.value
    const others = lists.value.filter((l) => l.id !== list.id)
    others.splice(after ? others.findIndex((l) => l.id === after) + 1 : 0, 0, list)
    lists.value = others.map((l, i) => (l.position === i ? l : { ...l, position: i }))
    try {
      const fresh = await api.moveTaskList(list.id, after)
      // A later move (already shown) must not be undone by this older answer
      if (seq === listSeq) lists.value = fresh
    } catch (e) {
      if (seq === listSeq) lists.value = snapshot
      throw e
    }
  }
  async function clearCompleted(listId: string) {
    const r = await api.clearCompletedTasks(listId)
    const gone = new Set(tasks.value.filter((t) => t.list_id === listId && t.completed).map((t) => t.id))
    tasks.value = tasks.value.filter((t) => !gone.has(t.id) && !(t.parent_id && gone.has(t.parent_id)))
    return r.deleted
  }

  // --- Tasks ---
  async function create(input: TaskInput) {
    return put(await api.createTask(input))
  }
  /** New subtask without a date under a parent task */
  async function createSubtask(parent: Task, title: string) {
    return create({ list_id: parent.list_id, parent_id: parent.id, title, notes: '', due: null, all_day: true })
  }
  async function update(id: string, input: TaskInput) {
    const before = tasks.value.find((t) => t.id === id)
    const t = put(await api.updateTask(id, input))
    // Subtasks move along with their parent task to the other list (as in the backend)
    if (before && before.list_id !== t.list_id) {
      tasks.value = tasks.value.map((x) => (x.parent_id === id ? { ...x, list_id: t.list_id } : x))
    }
    if (before && before.completed !== t.completed) applyCompleted(t)
    return t
  }
  async function remove(id: string) {
    await api.deleteTask(id)
    tasks.value = tasks.value.filter((t) => t.id !== id && t.parent_id !== id)
  }
  /** Consequences of checking off, as in the backend: a parent task checks off its open subtasks,
   *  a reopened subtask reopens its parent task. */
  function applyCompleted(t: Task) {
    tasks.value = tasks.value.map((x) =>
      t.completed && x.parent_id === t.id && !x.completed ? { ...x, completed: true, completed_at: t.completed_at }
      : !t.completed && x.id === t.parent_id && x.completed ? { ...x, completed: false, completed_at: null }
      : x,
    )
  }
  /** Check off or reopen – visible immediately, reverted on error. A recurring task stays open: the server moves it
   *  to its next due date and reopens its subtasks (it is not shown as completed in between). */
  async function setCompleted(task: Task, completed: boolean) {
    const snapshot = tasks.value
    const before = tasks.value.find((t) => t.id === task.id) ?? task
    if (completed && !before.completed && isRecurring(before)) {
      const t = put(await api.setTaskCompleted(task.id, true))
      if (!t.completed) {
        tasks.value = tasks.value.map((x) => (x.parent_id === t.id && x.completed ? { ...x, completed: false, completed_at: null } : x))
      } else applyCompleted(t)
      return t
    }
    applyCompleted(put({ ...before, completed, completed_at: completed ? new Date().toISOString() : null }))
    try {
      return put(await api.setTaskCompleted(task.id, completed))
    } catch (e) {
      tasks.value = snapshot
      throw e
    }
  }
  /** Undoes checking off: puts the task back as it was in `before` (for a recurring task: the old due date and
   *  rule) and its subtasks back to their state in `subsBefore`. */
  async function restore(before: Task, subsBefore: Task[]) {
    const cur = tasks.value.find((t) => t.id === before.id)
    if (!cur) return
    if (cur.due !== before.due || cur.rrule !== before.rrule || cur.all_day !== before.all_day) {
      await update(before.id, taskInput(before, { rrule: before.rrule, timezone: before.timezone }))
    }
    const now = tasks.value.find((t) => t.id === before.id)
    if (now && now.completed !== before.completed) await setCompleted(now, before.completed)
    for (const s of subsBefore) {
      const c = tasks.value.find((t) => t.id === s.id)
      if (c && c.completed !== s.completed) await setCompleted(c, s.completed)
    }
  }
  /** Moves a task behind `after` among the tasks with the same list and parent task (`null` = first).
   *  Visible immediately, reverted on error. */
  let reorderSeq = 0
  async function reorder(task: Task, after: string | null) {
    const seq = ++reorderSeq
    const snapshot = tasks.value
    const siblings = tasks.value
      .filter((t) => t.list_id === task.list_id && t.parent_id === task.parent_id && t.id !== task.id)
      .sort(byPosition)
    siblings.splice(after ? siblings.findIndex((t) => t.id === after) + 1 : 0, 0, task)
    const pos = new Map(siblings.map((t, i) => [t.id, i]))
    tasks.value = tasks.value.map((t) => (pos.has(t.id) ? { ...t, position: pos.get(t.id)! } : t))
    try {
      const fresh = new Map((await api.moveTask(task.id, after)).map((t) => [t.id, t]))
      // A later move (already shown) must not be undone by this older answer
      if (seq === reorderSeq) tasks.value = tasks.value.map((t) => fresh.get(t.id) ?? t)
    } catch (e) {
      if (seq === reorderSeq) tasks.value = snapshot
      throw e
    }
  }
  /** Moves a top-level task (with its subtasks) into another list, behind `after` there (`null` = first).
   *  Visible immediately, reverted on error. */
  async function moveToList(task: Task, listId: string, after: string | null) {
    const snapshot = tasks.value
    const before = tasks.value.find((t) => t.id === task.id) ?? task
    const siblings = tasks.value.filter((t) => t.list_id === listId && !t.parent_id).sort(byPosition)
    siblings.splice(after ? siblings.findIndex((t) => t.id === after) + 1 : 0, 0, before)
    const pos = new Map(siblings.map((t, i) => [t.id, i]))
    const moved = (t: Task) => (t.id === before.id || t.parent_id === before.id ? { ...t, list_id: listId } : t)
    tasks.value = tasks.value.map((t) => moved(pos.has(t.id) ? { ...t, position: pos.get(t.id)! } : t))
    try {
      // The server puts it first in the new list; keep the shown place until it is moved there as well
      const saved = await api.updateTask(before.id, taskInput(before, { list_id: listId }))
      put({ ...saved, position: pos.get(saved.id)! })
      if (after) {
        const fresh = new Map((await api.moveTask(before.id, after)).map((t) => [t.id, t]))
        tasks.value = tasks.value.map((t) => fresh.get(t.id) ?? t)
      }
    } catch (e) {
      tasks.value = snapshot
      throw e
    }
  }
  /** Move the due date (drag & drop in the calendar); the time moves along */
  async function move(task: Task, newStart: Date) {
    const due = task.all_day ? localToAllDay(newStart) : newStart.toISOString()
    const before = tasks.value.find((t) => t.id === task.id) ?? task
    put({ ...before, due })
    try {
      return put(await api.updateTask(task.id, taskInput(before, { due })))
    } catch (e) {
      put(before)
      throw e
    }
  }

  function reset() {
    lists.value = []
    tasks.value = []
  }
  return {
    lists, tasks, listById, visibleListIds, calendarEvents, openCount, openOf, subtasksOf, completedOf,
    load, createList, updateList, removeList, toggleListVisible, setSortBy, moveList, clearCompleted,
    create, createSubtask, update, remove, setCompleted, restore, reorder, moveToList, move, reset,
  }
})

/** Icon of a task in the calendar: empty circle or check mark */
export function taskIcon(t: Task): string {
  return t.completed ? 'mdi-check-circle' : 'mdi-checkbox-blank-circle-outline'
}
