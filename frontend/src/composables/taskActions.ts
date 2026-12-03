import { t as tr } from '@/i18n'
import type { Task, TaskList } from '@/api/types'
import { useConfirmStore } from '@/stores/confirm'
import { useNotifyStore } from '@/stores/notify'
import { isRecurring, taskDueDate, useTasksStore } from '@/stores/tasks'
import { fmt, fmtTime } from '@/utils/date'

/** Feedback after checking off a recurring task: when it is due next (or that the series has ended) */
export function recurringDoneText(t: Task): string {
  const d = taskDueDate(t)
  if (t.completed || !d) return tr('calendarView.taskDone')
  const day = fmt(d, { weekday: 'short', day: 'numeric', month: 'short' })
  return tr('task.nextDue', { date: t.all_day ? day : `${day}, ${fmtTime(d)}` })
}

/** Task actions with confirmation and feedback */
export function useTaskActions() {
  const tasks = useTasksStore()
  const notify = useNotifyStore()
  const confirm = useConfirmStore()

  /** Check off or reopen. Checking off offers "Undo" – the only way back for a recurring task, which has already
   *  moved on to its next date. */
  async function toggle(t: Task) {
    try {
      const done = !t.completed
      if (!done) {
        await tasks.setCompleted(t, false)
        notify.info(tr('calendarView.taskReopened'))
        return
      }
      const before = tasks.tasks.find((x) => x.id === t.id) ?? t
      const subsBefore = tasks.subtasksOf(t.id)
      const saved = await tasks.setCompleted(before, true)
      const undo = async () => {
        try {
          await tasks.restore(before, subsBefore)
          notify.info(tr('task.undone'))
        } catch (e) {
          notify.fail(e)
        }
      }
      notify.info(isRecurring(before) ? recurringDoneText(saved) : tr('calendarView.taskDone'), { label: tr('common.undo'), run: undo })
    } catch (e) {
      notify.fail(e)
    }
  }
  async function move(t: Task, due: Date) {
    try {
      await tasks.move(t, due)
      notify.info(tr('calendarView.taskMoved'))
    } catch (e) {
      notify.fail(e)
    }
  }
  /** Asks first; resolves to true once the task (with its subtasks) is deleted */
  async function remove(t: Task): Promise<boolean> {
    const subs = tasks.subtasksOf(t.id).length
    const text = subs === 0 ? tr('common.deletesNamed', { name: t.title })
      : tr('calendarView.deleteTaskWithSubtasks', { name: t.title, n: subs }, subs)
    if (!(await confirm.ask(tr('calendarView.deleteTaskTitle'), text))) return false
    try {
      await tasks.remove(t.id)
      notify.info(tr('calendarView.taskDeleted'))
      return true
    } catch (e) {
      notify.fail(e)
      return false
    }
  }

  /** Asks first; deletes the list with all its tasks */
  async function removeList(l: TaskList): Promise<boolean> {
    if (!(await confirm.ask(tr('calendarView.deleteListTitle'), tr('calendarView.deleteListText', { name: l.name })))) return false
    try {
      await tasks.removeList(l.id)
      notify.info(tr('calendarView.listDeleted'))
      return true
    } catch (e) {
      notify.fail(e)
      return false
    }
  }

  return { toggle, move, remove, removeList }
}
