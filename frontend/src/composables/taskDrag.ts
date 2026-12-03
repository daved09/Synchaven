import { ref } from 'vue'
import type { Task } from '@/api/types'

/** Task being dragged, shared by all task lists on the page so a top-level task can be dragged into another list.
 *  `group`: '' for top-level tasks, otherwise the parent task's ID. `list`: list it is currently previewed in.
 *  `order`: IDs of the group's tasks in that list in their previewed order. */
export interface TaskDrag {
  task: Task
  group: string
  list: string
  order: string[]
  moved: boolean
}

export const taskDrag = ref<TaskDrag | null>(null)

/** Task just dropped: its subtasks unfold downwards instead of sliding in from where they were hidden */
export const droppedTask = ref<string | null>(null)
let droppedTimer: number | undefined
export function markDropped(id: string) {
  droppedTask.value = id
  clearTimeout(droppedTimer)
  droppedTimer = window.setTimeout(() => (droppedTask.value = null), 400)
}
