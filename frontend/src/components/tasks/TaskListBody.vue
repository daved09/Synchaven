<script setup lang="ts">
import { t as tr } from '@/i18n'
import { computed, onBeforeUnmount, ref } from 'vue'
import type { Task } from '@/api/types'
import { useNotifyStore } from '@/stores/notify'
import { byDue, isRecurring, taskDueDate, useTasksStore } from '@/stores/tasks'
import { droppedTask, markDropped, taskDrag as drag } from '@/composables/taskDrag'
import { useTaskActions } from '@/composables/taskActions'
import { addDays, fmt, fmtTime, isSameDay, startOfDay } from '@/utils/date'

/** Contents of one task list: quick entry, open tasks with subtasks (own order by dragging), completed tasks.
 *  Used by the task panel next to the calendar and by the columns of the task board. */
const props = withDefaults(defineProps<{ listId: string; emptyText?: string }>(), { emptyText: undefined })
const emit = defineEmits<{ open: [task: Task] }>()
const tasks = useTasksStore()
const notify = useNotifyStore()

const quickTitle = ref('')
const adding = ref(false)
const showCompleted = ref(false)
/** Parent task under which a subtask is currently being entered */
const subFor = ref<string | null>(null)
const subTitle = ref('')

const list = computed(() => tasks.listById.get(props.listId))
const manual = computed(() => list.value?.sort_by !== 'due')
const open = computed(() => inPreview(TOP, tasks.openOf(props.listId)))
const completed = computed(() => tasks.completedOf(props.listId))

function dueText(t: Task) {
  const d = taskDueDate(t)
  if (!d) return ''
  const today = startOfDay(new Date())
  const day = isSameDay(d, today) ? tr('common.today')
    : isSameDay(d, addDays(today, 1)) ? tr('common.tomorrow')
    : isSameDay(d, addDays(today, -1)) ? tr('common.yesterday')
    : fmt(d, { weekday: 'short', day: 'numeric', month: 'short', ...(d.getFullYear() !== today.getFullYear() ? { year: 'numeric' } : {}) })
  return t.all_day ? day : `${day}, ${fmtTime(d)}`
}
function overdue(t: Task) {
  const d = taskDueDate(t)
  if (!d || t.completed) return false
  return t.all_day ? d < startOfDay(new Date()) : d < new Date()
}

async function quickAdd() {
  const title = quickTitle.value.trim()
  if (!title || !props.listId) return
  adding.value = true
  try {
    await tasks.create({ list_id: props.listId, title, notes: '', due: null, all_day: true })
    quickTitle.value = ''
  } catch (e) {
    notify.fail(e)
  } finally {
    adding.value = false
  }
}
function startSubtask(t: Task) {
  subFor.value = t.id
  subTitle.value = ''
}
async function addSubtask(parent: Task) {
  const title = subTitle.value.trim()
  if (!title) {
    subFor.value = null
    return
  }
  adding.value = true
  try {
    await tasks.createSubtask(parent, title)
    subTitle.value = '' // field stays open for the next subtask
  } catch (e) {
    notify.fail(e)
  } finally {
    adding.value = false
  }
}
function parentTitle(t: Task) {
  return t.parent_id ? tasks.tasks.find((x) => x.id === t.parent_id)?.title : undefined
}
const { toggle } = useTaskActions()

// --- Own order: drag a task (touch: hold it first), or Alt+↑/↓ on a focused task. A top-level task can also be
// dragged into another list shown on the page (the columns of the task board); the drag state is shared for that. ---
/** Group of the top-level tasks; subtasks are grouped by their parent task's ID */
const TOP = ''
const itemsEl = ref<HTMLElement>()

function inPreview(group: string, items: Task[]) {
  const d = drag.value
  if (!d || d.group !== group) return items
  // Top-level task dragged into another list: gone here, shown there
  if (group === TOP && d.list !== props.listId) return items.filter((t) => t.id !== d.task.id)
  const byId = new Map(items.map((t) => [t.id, t]))
  byId.set(d.task.id, d.task)
  return d.order.map((id) => byId.get(id)).filter((t): t is Task => !!t)
}
function openSubtasks(parent: Task) {
  return inPreview(parent.id, tasks.subtasksOf(parent.id).filter((x) => !x.completed))
}
/** Can be moved by hand within the list: subtasks always (they have no date order), top-level tasks in own order.
 *  Open subtasks listed at the top level because their parent task is completed stay where they are. */
function movable(t: Task, group: string) {
  return group === TOP ? manual.value && !t.parent_id : t.parent_id === group
}
/** Can be picked up: also top-level tasks of a list sorted by date – they can still go into another list */
function draggable(t: Task, group: string) {
  return group === TOP ? !t.parent_id : movable(t, group)
}
function groupItems(group: string, listId = props.listId) {
  return group === TOP ? tasks.openOf(listId) : tasks.subtasksOf(group).filter((x) => !x.completed)
}
const sortedByDue = (listId: string) => tasks.listById.get(listId)?.sort_by === 'due'
/** Saves the new place: behind the nearest real sibling above it (completed or foreign ones don't count) */
async function place(t: Task, order: Task[]) {
  const i = order.findIndex((x) => x.id === t.id)
  const after = order.slice(0, i).reverse().find((x) => x.parent_id === t.parent_id)?.id ?? null
  try {
    await tasks.reorder(t, after)
  } catch (e) {
    notify.fail(e)
  }
}

/** Mouse and pen: the drag starts as soon as the pressed pointer moves a few pixels. Touch: a moving finger
 *  scrolls the list, so the task must be held still for a moment first. */
const DRAG_SLOP = 6
const HOLD_MS = 350
let press: { task: Task; group: string; x: number; y: number; touch: boolean; rect: DOMRect; timer?: number } | null = null
/** Card that follows the pointer while dragging: pointer position, where the task was grabbed, its width */
const ghost = ref<{ x: number; y: number; dx: number; dy: number; width: number } | null>(null)
/** The click that ends a drag must not open the task */
let dragEnded = false

function startPress(t: Task, group: string, e: PointerEvent) {
  if (!draggable(t, group) || e.button !== 0 || (e.target as Element).closest('button, input')) return
  endPress()
  const touch = e.pointerType === 'touch'
  const rect = (e.currentTarget as HTMLElement).getBoundingClientRect()
  press = { task: t, group, x: e.clientX, y: e.clientY, touch, rect }
  if (touch) press.timer = window.setTimeout(beginDrag, HOLD_MS)
  // On the window: reordering moves the element in the DOM, which would end a pointer capture
  window.addEventListener('pointermove', onPointerMove)
  window.addEventListener('pointerup', onPointerUp)
  window.addEventListener('pointercancel', onPointerCancel)
}
function endPress() {
  if (press?.timer) clearTimeout(press.timer)
  press = null
  window.removeEventListener('pointermove', onPointerMove)
  window.removeEventListener('pointerup', onPointerUp)
  window.removeEventListener('pointercancel', onPointerCancel)
}
function beginDrag() {
  if (!press) return
  const { task, group, touch, x, y, rect } = press
  ghost.value = { x, y, dx: x - rect.left, dy: y - rect.top, width: rect.width }
  drag.value = { task, group, list: props.listId, order: groupItems(group).map((x) => x.id), moved: false }
  if (touch) navigator.vibrate?.(20)
}
function onPointerMove(e: PointerEvent) {
  if (press && !drag.value && Math.hypot(e.clientX - press.x, e.clientY - press.y) > DRAG_SLOP) {
    // A finger that moves before the time is up scrolls the list
    if (press.touch) return endPress()
    beginDrag()
  }
  if (drag.value) {
    if (ghost.value) Object.assign(ghost.value, { x: e.clientX, y: e.clientY })
    onDrag(e)
  }
}
function onPointerUp() {
  void endDrag()
}
function onPointerCancel() {
  void endDrag(true)
}
function onDrag(e: PointerEvent) {
  const d = drag.value
  if (!d) return
  // A top-level task goes into the list under the pointer
  if (d.group === TOP) {
    const target = document.elementFromPoint(e.clientX, e.clientY)?.closest<HTMLElement>('[data-drop-list]')?.dataset.dropList
    if (target && target !== d.list) {
      d.list = target
      d.moved = true
    }
    scrollBoard(e)
  }
  const box = d.list === props.listId ? itemsEl.value
    : document.querySelector<HTMLElement>(`.list-body[data-drop-list="${d.list}"] .items`)
  if (!box) return
  // A list sorted by date shows it at its date
  if (d.group === TOP && sortedByDue(d.list)) {
    const moved = { ...d.task, list_id: d.list }
    const order = [...groupItems(TOP, d.list).filter((x) => x.id !== d.task.id), moved].sort(byDue).map((x) => x.id)
    if (order.join() !== d.order.join()) d.order = order
    return
  }
  // Scroll along near the edges of the list
  const r = box.getBoundingClientRect()
  if (e.clientY < r.top + 32) box.scrollTop -= 12
  else if (e.clientY > r.bottom - 32) box.scrollTop += 12
  // New place: behind all others whose middle lies above the pointer. Measured by the layout (offsetTop),
  // not the screen position, so the items sliding into place don't make the order flip back and forth.
  const others = [...box.querySelectorAll<HTMLElement>(`[data-group="${d.group}"]`)].filter((el) => el.dataset.id !== d.task.id)
  const y = e.clientY - r.top + box.scrollTop
  const index = others.filter((el) => el.offsetTop + el.offsetHeight / 2 < y).length
  const order = others.map((el) => el.dataset.id!)
  order.splice(index, 0, d.task.id)
  if (order.join() !== d.order.join()) {
    d.order = order
    d.moved = true
  }
}
/** Scroll the board sideways near its left and right edges */
function scrollBoard(e: PointerEvent) {
  const board = itemsEl.value?.closest<HTMLElement>('[data-board]')
  if (!board) return
  const r = board.getBoundingClientRect()
  if (e.clientX < r.left + 48) board.scrollLeft -= 16
  else if (e.clientX > r.right - 48) board.scrollLeft += 16
}
async function endDrag(cancel = false) {
  endPress()
  const d = drag.value
  if (!d) return
  drag.value = null
  ghost.value = null
  markDropped(d.task.id)
  dragEnded = true
  setTimeout(() => (dragEnded = false))
  if (!d.moved || cancel) return
  if (d.list !== d.task.list_id) return moveToList(d)
  if (!movable(d.task, d.group)) return
  const byId = new Map(groupItems(d.group).map((t) => [t.id, t]))
  await place(d.task, d.order.map((id) => byId.get(id)).filter((t): t is Task => !!t))
}
/** Dropped in another list: behind the nearest top-level task above it there (first in a list sorted by date) */
async function moveToList(d: { task: Task; list: string; order: string[] }) {
  const byId = new Map(tasks.tasks.map((t) => [t.id, t]))
  const above = d.order.slice(0, d.order.indexOf(d.task.id)).reverse()
  const after = sortedByDue(d.list) ? null : (above.find((id) => byId.get(id) && !byId.get(id)!.parent_id) ?? null)
  try {
    await tasks.moveToList(d.task, d.list, after)
    notify.info(tr('tasks.movedTo', { name: tasks.listById.get(d.list)?.name ?? '' }))
  } catch (e) {
    notify.fail(e)
  }
}
onBeforeUnmount(endPress)

function openTask(t: Task) {
  if (!dragEnded) emit('open', t)
}
/** Alt+↑/↓: one place up or down */
async function moveBy(t: Task, group: string, step: number) {
  if (!movable(t, group)) return
  const order = groupItems(group)
  const i = order.findIndex((x) => x.id === t.id)
  const j = i + step
  if (i < 0 || j < 0 || j >= order.length) return
  order.splice(i, 1)
  order.splice(j, 0, t)
  await place(t, order)
}
</script>

<template>
  <div class="list-body" :data-drop-list="listId">
    <div class="px-4 pt-2">
      <v-text-field
        v-model="quickTitle" :placeholder="$t('tasks.add')" :aria-label="$t('task.new')" density="compact"
        variant="solo-filled" flat rounded="lg" hide-details prepend-inner-icon="mdi-plus" maxlength="500"
        bg-color="surface-container-high" :loading="adding" @keydown.enter="quickAdd"
      />
    </div>

    <div ref="itemsEl" class="items" :class="{ sorting: drag, 'drop-target': drag && drag.group === TOP && drag.list === listId && drag.list !== drag.task.list_id }">
      <div v-if="!open.length" class="empty text-body-medium">
        <v-icon icon="mdi-check-all" size="40" color="outline" />
        <div class="mt-2">{{ emptyText ?? $t('tasks.noneOpen') }}</div>
      </div>
      <TransitionGroup name="reorder" tag="div">
        <div
          v-for="t in open" :key="t.id" class="block" :class="{ placeholder: drag?.task.id === t.id }" :data-group="TOP"
          :data-id="t.id"
        >
          <div
            class="task" role="button" tabindex="0" :aria-keyshortcuts="movable(t, TOP) ? 'Alt+ArrowUp Alt+ArrowDown' : undefined"
            @click="openTask(t)" @keydown.enter.self="emit('open', t)"
            @keydown.alt.up.prevent.self="moveBy(t, TOP, -1)" @keydown.alt.down.prevent.self="moveBy(t, TOP, 1)"
            @pointerdown="startPress(t, TOP, $event)"
            @touchmove="drag && $event.preventDefault()" @contextmenu="drag && $event.preventDefault()"
          >
            <v-btn
              icon size="small" variant="text" class="check" :title="$t('task.markDone')" :color="list?.color"
              @click.stop="toggle(t)"
            >
              <v-icon icon="mdi-checkbox-blank-circle-outline" class="off" />
              <v-icon icon="mdi-check-circle-outline" class="on" />
            </v-btn>
            <div class="body">
              <div class="text-body-large name">{{ t.title }}</div>
              <div v-if="t.notes" class="text-body-small text-medium-emphasis notes">{{ t.notes }}</div>
              <v-chip
                v-if="t.due" size="x-small" variant="outlined" class="mt-1" :color="overdue(t) ? 'error' : undefined"
                prepend-icon="mdi-calendar-outline" :append-icon="isRecurring(t) ? 'mdi-repeat' : undefined"
                :title="isRecurring(t) ? $t('task.recurring') : undefined"
              >
                {{ dueText(t) }}
              </v-chip>
            </div>
            <v-btn
              v-if="!t.parent_id" icon="mdi-subdirectory-arrow-right" size="small" variant="text" class="add-sub"
              :title="$t('task.addSubtask')" @click.stop="startSubtask(t)"
            />
          </div>
          <template v-if="!t.parent_id">
            <!-- While its task is dragged the subtasks are hidden: no sliding in from there, they unfold downwards -->
            <div class="subs" :class="{ unfold: droppedTask === t.id }">
              <TransitionGroup :name="drag?.task.id === t.id || droppedTask === t.id ? 'none' : 'reorder'" tag="div" class="subs-inner">
                <div
                  v-for="s in openSubtasks(t)" :key="s.id" class="task sub" :class="{ placeholder: drag?.task.id === s.id }"
                  role="button" tabindex="0" :data-group="t.id" :data-id="s.id" aria-keyshortcuts="Alt+ArrowUp Alt+ArrowDown"
                  @click="openTask(s)" @keydown.enter.self="emit('open', s)" @keydown.alt.up.prevent.self="moveBy(s, t.id, -1)"
                  @keydown.alt.down.prevent.self="moveBy(s, t.id, 1)" @pointerdown="startPress(s, t.id, $event)"
                  @touchmove="drag && $event.preventDefault()" @contextmenu="drag && $event.preventDefault()"
                >
                  <v-btn
                    icon size="small" variant="text" class="check" :title="$t('task.markDone')" :color="list?.color"
                    @click.stop="toggle(s)"
                  >
                    <v-icon icon="mdi-checkbox-blank-circle-outline" class="off" />
                    <v-icon icon="mdi-check-circle-outline" class="on" />
                  </v-btn>
                  <div class="body">
                    <div class="text-body-medium name">{{ s.title }}</div>
                    <v-chip
                      v-if="s.due" size="x-small" variant="outlined" class="mt-1" :color="overdue(s) ? 'error' : undefined"
                      prepend-icon="mdi-calendar-outline"
                    >
                      {{ dueText(s) }}
                    </v-chip>
                  </div>
                </div>
              </TransitionGroup>
            </div>
            <div v-if="subFor === t.id" class="sub-input">
              <v-text-field
                v-model="subTitle" :placeholder="$t('task.addSubtask')" :aria-label="$t('task.newSubtask')" density="compact"
                variant="underlined" hide-details autofocus maxlength="500" :loading="adding"
                @keydown.enter="addSubtask(t)" @keydown.esc="subFor = null" @blur="!subTitle.trim() && (subFor = null)"
              />
            </div>
          </template>
        </div>
      </TransitionGroup>

      <template v-if="completed.length">
        <button class="completed-head text-title-small" @click="showCompleted = !showCompleted">
          <v-icon :icon="showCompleted ? 'mdi-chevron-down' : 'mdi-chevron-right'" size="20" />
          {{ $t('tasks.completed', { n: completed.length }) }}
        </button>
        <template v-if="showCompleted">
          <div
            v-for="t in completed" :key="t.id" class="task done" role="button" tabindex="0"
            @click="emit('open', t)" @keydown.enter="emit('open', t)"
          >
            <v-btn
              icon="mdi-check" size="small" variant="text" class="check" :title="$t('task.markOpen')" :color="list?.color"
              @click.stop="toggle(t)"
            />
            <div class="body">
              <div class="text-body-large name">{{ t.title }}</div>
              <div v-if="parentTitle(t)" class="text-body-small text-medium-emphasis notes">
                <v-icon icon="mdi-subdirectory-arrow-right" size="14" /> {{ parentTitle(t) }}
              </div>
              <div v-if="t.due" class="text-body-small text-medium-emphasis">{{ dueText(t) }}</div>
            </div>
          </div>
        </template>
      </template>
    </div>
    <!-- The task being dragged, held under the pointer; a line in the list shows where it goes -->
    <!-- In the app root: inside a drawer (which is transformed) a fixed position would not follow the window -->
    <Teleport to=".v-application">
      <div
        v-if="ghost && drag" class="ghost" aria-hidden="true"
        :style="{ left: `${ghost.x - ghost.dx}px`, top: `${ghost.y - ghost.dy}px`, width: `${ghost.width}px` }"
      >
        <v-icon icon="mdi-checkbox-blank-circle-outline" size="20" :color="tasks.listById.get(drag.list)?.color" class="mx-2" />
        <span class="text-body-large name">{{ drag.task.title }}</span>
      </div>
    </Teleport>
  </div>
</template>

<style scoped>
.list-body { display: flex; flex-direction: column; flex: 1 1 auto; min-height: 0; }
.items { position: relative; flex: 1 1 auto; min-height: 0; overflow-y: auto; padding: 8px 8px 24px; }
.empty { display: flex; flex-direction: column; align-items: center; padding: 32px 16px; text-align: center; color: rgb(var(--v-theme-on-m3-surface-variant)); }
.task { display: flex; align-items: flex-start; gap: 4px; padding: 4px 8px 6px 0; border-radius: 12px; cursor: pointer; }
.task:hover { background: rgba(var(--v-theme-on-surface), .06); }
.task:focus-visible { outline: 2px solid rgb(var(--v-theme-primary)); }
.body { flex: 1; min-width: 0; padding-top: 6px; }
.name { word-break: break-word; line-height: 20px; }
.notes { white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
.task.done .name { text-decoration: line-through; opacity: .6; }
.task.sub { margin-left: 32px; padding-top: 0; padding-bottom: 2px; }
/* Holding a task picks it up: no text selection or callout menu meanwhile */
.task { user-select: none; -webkit-touch-callout: none; }
.sorting, .sorting .task { cursor: grabbing; }
.sorting .task:hover { background: none; }
/* List a task is being dragged into from another list */
.items.drop-target { background: rgba(var(--v-theme-primary), .06); border-radius: 12px; }
/* Where the dragged task goes: a line in its place */
.block.placeholder > *, .task.sub.placeholder > * { display: none; }
.block.placeholder::before, .task.sub.placeholder::before {
  content: ''; display: block; height: 2px; margin: 3px 8px; border-radius: 1px; background: rgb(var(--v-theme-primary));
}
.task.sub.placeholder { padding: 0; }
.task.sub.placeholder::before { flex: 1; }
.ghost {
  position: fixed; z-index: 2000; display: flex; align-items: center; min-height: 44px; max-width: 360px; padding: 8px 16px 8px 4px;
  border-radius: 12px; background: rgb(var(--v-theme-surface-container-highest)); color: rgb(var(--v-theme-on-surface));
  box-shadow: 0 4px 12px rgba(0, 0, 0, .3); pointer-events: none; cursor: grabbing;
}
.ghost .name { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
.reorder-move { transition: transform .2s ease; }
.reorder-enter-active { transition: opacity .2s ease, transform .2s ease; }
.reorder-enter-from { opacity: 0; transform: translateY(-8px); }
@media (prefers-reduced-motion: reduce) { .reorder-move, .reorder-enter-active { transition: none; } }
.task.sub .body { padding-top: 8px; }
.sub-input { margin: 0 8px 4px 72px; }
.subs { display: grid; grid-template-rows: 1fr; }
.subs-inner { min-height: 0; }
.subs.unfold { animation: unfold .25s ease-out; }
.subs.unfold > .subs-inner { overflow: hidden; }
@keyframes unfold { from { grid-template-rows: 0fr; opacity: 0; } to { grid-template-rows: 1fr; opacity: 1; } }
@media (prefers-reduced-motion: reduce) { .subs.unfold { animation: none; } }
.add-sub { opacity: 0; transition: opacity .15s; }
.task:hover .add-sub, .task:focus-within .add-sub { opacity: 1; }
@media (hover: none) { .add-sub { opacity: .7; } }
.check .on { display: none; }
.check:hover .on { display: inline-flex; }
.check:hover .off { display: none; }
.completed-head {
  display: flex; align-items: center; gap: 4px; width: 100%; padding: 12px 8px 8px; text-align: left;
  color: rgb(var(--v-theme-on-m3-surface-variant));
}
</style>
