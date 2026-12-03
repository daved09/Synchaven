<script setup lang="ts">
import { computed, nextTick, onMounted, ref } from 'vue'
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

const columns = computed(() => tasks.lists.filter((l) => l.visible))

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
      <div ref="board" class="board" data-board>
        <section
          v-for="l in columns" :key="l.id" class="column" :data-list="l.id" :data-drop-list="l.id" :aria-label="l.name"
          :style="{ '--list-color': l.color }"
        >
          <header class="column-head">
            <span class="dot" />
            <h2 class="text-title-medium name">{{ l.name }}</h2>
            <TaskListMenu :list="l" manage @edit="openListDialog" />
          </header>
          <TaskListBody :list-id="l.id" :empty-text="$t('tasks.emptyList')" @open="openTask" />
        </section>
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
.column-head { display: flex; align-items: center; gap: 8px; padding: 12px 4px 0 16px; }
.column-head .name { flex: 1 1 auto; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; font-weight: 500; }
.dot { width: 12px; height: 12px; border-radius: 6px; flex: 0 0 12px; background: var(--list-color); }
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
