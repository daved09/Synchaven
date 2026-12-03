<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, onMounted, ref } from 'vue'
import { useRoute, useRouter } from 'vue-router'
import { useDisplay } from 'vuetify'
import type { Task, TaskList } from '@/api/types'
import AccountMenu from '@/components/AccountMenu.vue'
import TaskDetails from '@/components/TaskDetails.vue'
import TaskDialog, { type TaskPreset } from '@/components/TaskDialog.vue'
import TaskListDialog from '@/components/TaskListDialog.vue'
import TaskListList from '@/components/calendar/TaskListList.vue'
import TaskListBody from '@/components/tasks/TaskListBody.vue'
import TaskListMenu from '@/components/tasks/TaskListMenu.vue'
import { useLiveSync } from '@/composables/liveSync'
import { useShortcuts } from '@/composables/shortcuts'
import { useTaskActions } from '@/composables/taskActions'
import { useAuthStore } from '@/stores/auth'
import { useNotifyStore } from '@/stores/notify'
import { useTasksStore } from '@/stores/tasks'

/** Task board: one column per ticked task list, side by side (like the tasks view of Google Calendar) */
const route = useRoute()
const router = useRouter()
const { mdAndUp, lgAndUp, smAndDown } = useDisplay()
const auth = useAuthStore()
const tasks = useTasksStore()
const notify = useNotifyStore()
const taskActions = useTaskActions()

const drawer = ref(mdAndUp.value)
const board = ref<HTMLElement>()
const loaded = ref(false)

const shown = computed(() => tasks.lists.filter((l) => l.visible))
/** Columns in their order – while a list is dragged, in the order it would get */
const columns = computed(() => {
  const d = colDrag.value
  if (!d) return shown.value
  const byId = new Map(shown.value.map((l) => [l.id, l]))
  return d.order.map((id) => byId.get(id)).filter((l): l is TaskList => !!l)
})

const detailsOpen = ref(false)
const detailsId = ref<string | null>(null)
const editorOpen = ref(false)
const editTask = ref<Task | null>(null)
const preset = ref<TaskPreset | null>(null)
const listDialogOpen = ref(false)
const editList = ref<TaskList | null>(null)

// Changes from other devices show up without reloading the page
useLiveSync(() => tasks.load())
onMounted(async () => {
  try {
    await Promise.all([auth.fetchMe(), tasks.load()])
  } catch (e) {
    notify.fail(e)
  } finally {
    loaded.value = true
  }
  // "Show tasks" of a list in the calendar: ?list=<id>
  const l = tasks.listById.get(route.query.list as string)
  if (route.query.list) router.replace({ query: {} })
  if (l) await showList(l)
})

function openTask(t: Task) {
  detailsId.value = t.id
  detailsOpen.value = true
}
/** New task without a date, in the given list (or the first shown one) */
function newTask(listId?: string) {
  editTask.value = null
  preset.value = { listId: listId ?? columns.value[0]?.id ?? tasks.lists[0]?.id }
  editorOpen.value = true
}
function editTaskOpen(t: Task) {
  detailsOpen.value = false
  editTask.value = t
  preset.value = null
  editorOpen.value = true
}
async function deleteTask(t: Task) {
  if (await taskActions.remove(t)) detailsOpen.value = false
}
function openListDialog(l: TaskList | null) {
  editList.value = l
  listDialogOpen.value = true
}
/** "Show tasks" in the sidebar: show the list (if hidden) and scroll its column into view */
async function showList(l: TaskList) {
  if (!l.visible) {
    try {
      await tasks.toggleListVisible(l)
    } catch (e) {
      return notify.fail(e)
    }
  }
  if (smAndDown.value) drawer.value = false
  await nextTick()
  const el = board.value?.querySelector<HTMLElement>(`[data-list="${l.id}"]`)
  el?.scrollIntoView({ behavior: 'smooth', inline: 'nearest', block: 'nearest' })
  el?.querySelector<HTMLInputElement>('input')?.focus({ preventScroll: true })
}

// --- Own order of the lists: drag a column by its head (touch: hold it first), or Alt+←/→ on the focused head ---
const DRAG_SLOP = 6
const HOLD_MS = 350
const colDrag = ref<{ list: TaskList; order: string[]; moved: boolean } | null>(null)
/** Head that follows the pointer while dragging: pointer position, where the head was grabbed, its width */
const colGhost = ref<{ x: number; y: number; dx: number; dy: number; width: number } | null>(null)
let colPress: { list: TaskList; x: number; y: number; touch: boolean; rect: DOMRect; timer?: number } | null = null

function startColumnPress(l: TaskList, e: PointerEvent) {
  if (e.button !== 0 || (e.target as Element).closest('button, input')) return
  endColumnPress()
  const touch = e.pointerType === 'touch'
  const rect = (e.currentTarget as HTMLElement).getBoundingClientRect()
  colPress = { list: l, x: e.clientX, y: e.clientY, touch, rect }
  if (touch) colPress.timer = window.setTimeout(beginColumnDrag, HOLD_MS)
  window.addEventListener('pointermove', onColumnMove)
  window.addEventListener('pointerup', onColumnUp)
  window.addEventListener('pointercancel', onColumnCancel)
}
function endColumnPress() {
  if (colPress?.timer) clearTimeout(colPress.timer)
  colPress = null
  window.removeEventListener('pointermove', onColumnMove)
  window.removeEventListener('pointerup', onColumnUp)
  window.removeEventListener('pointercancel', onColumnCancel)
}
function beginColumnDrag() {
  if (!colPress) return
  const { list, x, y, rect, touch } = colPress
  colGhost.value = { x, y, dx: x - rect.left, dy: y - rect.top, width: rect.width }
  colDrag.value = { list, order: shown.value.map((l) => l.id), moved: false }
  if (touch) navigator.vibrate?.(20)
}
function onColumnMove(e: PointerEvent) {
  if (colPress && !colDrag.value && Math.hypot(e.clientX - colPress.x, e.clientY - colPress.y) > DRAG_SLOP) {
    // A finger that moves before the time is up scrolls the board
    if (colPress.touch) return endColumnPress()
    beginColumnDrag()
  }
  const d = colDrag.value
  const el = board.value
  if (!d || !el) return
  if (colGhost.value) Object.assign(colGhost.value, { x: e.clientX, y: e.clientY })
  const r = el.getBoundingClientRect()
  if (e.clientX < r.left + 48) el.scrollLeft -= 16
  else if (e.clientX > r.right - 48) el.scrollLeft += 16
  // New place: behind all columns whose middle lies left of the pointer. Measured by the layout (offsetLeft),
  // so the columns sliding into place don't make the order flip back and forth.
  const others = [...el.querySelectorAll<HTMLElement>('.column')].filter((c) => c.dataset.list !== d.list.id)
  const x = e.clientX - r.left + el.scrollLeft
  const index = others.filter((c) => c.offsetLeft + c.offsetWidth / 2 < x).length
  const order = others.map((c) => c.dataset.list!)
  order.splice(index, 0, d.list.id)
  if (order.join() !== d.order.join()) {
    d.order = order
    d.moved = true
  }
}
function onColumnUp() {
  void endColumnDrag()
}
function onColumnCancel() {
  void endColumnDrag(true)
}
async function endColumnDrag(cancel = false) {
  endColumnPress()
  const d = colDrag.value
  if (!d) return
  colDrag.value = null
  colGhost.value = null
  if (cancel || !d.moved) return
  const i = d.order.indexOf(d.list.id)
  await placeList(d.list, i > 0 ? d.order[i - 1] : null)
}
/** Saves the new place: behind the column left of it (hidden lists in between stay where they are) */
async function placeList(l: TaskList, after: string | null) {
  try {
    await tasks.moveList(l, after)
  } catch (e) {
    notify.fail(e)
  }
}
/** Alt+←/→: one column to the left or right */
async function moveColumnBy(l: TaskList, step: number, e: KeyboardEvent) {
  const order = shown.value.map((x) => x.id)
  const i = order.indexOf(l.id)
  const j = i + step
  if (i < 0 || j < 0 || j >= order.length) return
  order.splice(i, 1)
  order.splice(j, 0, l.id)
  const head = e.currentTarget as HTMLElement
  await placeList(l, j > 0 ? order[j - 1] : null)
  await nextTick()
  head.focus()
  head.scrollIntoView({ behavior: 'smooth', inline: 'nearest', block: 'nearest' })
}
onBeforeUnmount(endColumnPress)

useShortcuts({
  a: () => newTask(),
  c: () => newTask(),
  n: () => newTask(),
})
</script>

<template>
  <v-navigation-drawer
    v-model="drawer" :temporary="smAndDown" :mobile="smAndDown" width="300" color="surface-container-low" border="0"
  >
    <div class="pa-4 pb-2">
      <v-btn
        color="primary-container" size="x-large" rounded="lg" class="create-btn" prepend-icon="mdi-plus" elevation="1"
        @click="newTask()"
      >
        {{ $t('tasks.newTask') }}
      </v-btn>
    </div>
    <TaskListList @show="showList" />
  </v-navigation-drawer>

  <v-app-bar flat color="surface" density="comfortable">
    <v-app-bar-nav-icon :title="$t('common.menu')" @click="drawer = !drawer" />
    <div class="d-flex align-center mr-6">
      <v-icon icon="mdi-checkbox-marked-circle" color="primary" size="28" class="mr-2" />
      <span :class="lgAndUp ? 'text-title-large' : 'text-title-medium'">{{ $t('tasks.title') }}</span>
    </div>
    <v-spacer />
    <v-btn icon="mdi-calendar-month-outline" :title="$t('nav.calendar')" :to="{ name: 'calendar' }" />
    <v-btn icon="mdi-account-box-multiple-outline" :title="$t('nav.contacts')" :to="{ name: 'contacts' }" />
    <AccountMenu />
  </v-app-bar>

  <v-main class="app-main">
    <div class="view-surface">
      <div ref="board" class="board" :class="{ sorting: colDrag }" data-board>
        <TransitionGroup name="reorder">
        <section
          v-for="l in columns" :key="l.id" class="column" :class="{ placeholder: colDrag?.list.id === l.id }" :data-list="l.id"
          :data-drop-list="l.id" :aria-label="l.name"
        >
          <header
            class="column-head" tabindex="0" :title="$t('tasks.dragList')" aria-keyshortcuts="Alt+ArrowLeft Alt+ArrowRight"
            @pointerdown="startColumnPress(l, $event)" @keydown.alt.left.prevent.self="moveColumnBy(l, -1, $event)"
            @keydown.alt.right.prevent.self="moveColumnBy(l, 1, $event)"
            @touchmove="colDrag && $event.preventDefault()" @contextmenu="colDrag && $event.preventDefault()"
          >
            <h2 class="text-title-medium name">{{ l.name }}</h2>
            <TaskListMenu :list="l" manage @edit="openListDialog" />
          </header>
          <TaskListBody :list-id="l.id" :empty-text="$t('tasks.emptyList')" @open="openTask" />
        </section>
        </TransitionGroup>
        <div v-if="loaded && !columns.length" class="no-columns text-body-large text-medium-emphasis">
          <v-icon icon="mdi-view-column-outline" size="56" class="mb-3" />
          <div>{{ $t('tasks.noVisibleLists') }}</div>
        </div>
        <v-btn
          v-if="columns.length" class="add-column" variant="text" rounded="lg" prepend-icon="mdi-plus"
          @click="openListDialog(null)"
        >
          {{ $t('taskList.new') }}
        </v-btn>
      </div>
    </div>
    <!-- The list being dragged, held under the pointer; its column stays empty where it goes -->
    <div
      v-if="colGhost && colDrag" class="column-ghost" aria-hidden="true"
      :style="{ left: `${colGhost.x - colGhost.dx}px`, top: `${colGhost.y - colGhost.dy}px`, width: `${colGhost.width}px` }"
    >
      <span class="text-title-medium name">{{ colDrag.list.name }}</span>
    </div>
    <v-btn
      v-if="smAndDown" class="fab" color="primary-container" size="x-large" icon="mdi-plus" rounded="lg" elevation="3"
      :title="$t('task.new')" @click="newTask()"
    />
  </v-main>

  <TaskDetails
    v-model="detailsOpen" :task-id="detailsId" @edit="editTaskOpen" @delete="deleteTask" @toggle="taskActions.toggle"
    @open="openTask"
  />
  <TaskDialog v-model="editorOpen" :task="editTask" :preset="preset" />
  <TaskListDialog v-model="listDialogOpen" :list="editList" />
</template>

<style scoped>
.board {
  display: flex; align-items: flex-start; gap: 12px; height: 100%; padding: 16px; overflow-x: auto; overflow-y: hidden;
}
.column {
  display: flex; flex-direction: column; flex: 0 0 320px; width: 320px; max-height: 100%;
  background: rgb(var(--v-theme-surface-container)); border-radius: 16px; padding-bottom: 4px;
}
.column-head {
  display: flex; align-items: center; gap: 8px; padding: 12px 4px 0 16px; border-radius: 16px 16px 0 0; cursor: grab;
  user-select: none; -webkit-touch-callout: none;
}
.column-head:focus-visible { outline: 2px solid rgb(var(--v-theme-primary)); outline-offset: -2px; }
.sorting, .sorting .column-head { cursor: grabbing; }
/* Where the dragged list goes: its column, emptied and outlined */
.column.placeholder { background: none; outline: 2px dashed rgb(var(--v-theme-primary)); outline-offset: -2px; }
.column.placeholder > * { visibility: hidden; }
.column-ghost {
  position: fixed; z-index: 2000; display: flex; align-items: center; gap: 8px; padding: 12px 16px; border-radius: 16px;
  background: rgb(var(--v-theme-surface-container-highest)); color: rgb(var(--v-theme-on-surface));
  box-shadow: 0 4px 12px rgba(0, 0, 0, .3); pointer-events: none; cursor: grabbing;
}
.column-ghost .name { flex: 1 1 auto; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; font-weight: 500; }
.reorder-move { transition: transform .2s ease; }
@media (prefers-reduced-motion: reduce) { .reorder-move { transition: none; } }
.column-head .name { flex: 1 1 auto; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; font-weight: 500; }
.no-columns {
  display: flex; flex-direction: column; align-items: center; justify-content: center; text-align: center;
  flex: 1; height: 100%; max-width: 420px; margin-inline: auto;
}
.add-column { flex: 0 0 auto; margin-top: 4px; text-transform: none; letter-spacing: .1px; }
/* Room after the last column when the board scrolls sideways */
.board::after { content: ''; flex: 0 0 4px; }
@media (max-width: 599px) {
  .board { scroll-snap-type: x mandatory; padding: 12px; }
  .column { flex-basis: calc(100vw - 48px); width: calc(100vw - 48px); scroll-snap-align: center; }
}
</style>
