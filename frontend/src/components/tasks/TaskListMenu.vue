<script setup lang="ts">
import { computed } from 'vue'
import { t as tr } from '@/i18n'
import type { TaskList, TaskSortBy } from '@/api/types'
import { useTaskActions } from '@/composables/taskActions'
import { useNotifyStore } from '@/stores/notify'
import { useTasksStore } from '@/stores/tasks'

/** "⋮" menu of a task list: sort order, delete completed tasks and – with `manage` – edit or delete the list */
const props = defineProps<{ list: TaskList; manage?: boolean }>()
const emit = defineEmits<{ edit: [list: TaskList] }>()
const tasks = useTasksStore()
const notify = useNotifyStore()
const { removeList } = useTaskActions()

const manual = computed(() => props.list.sort_by !== 'due')
const hasCompleted = computed(() => tasks.tasks.some((t) => t.list_id === props.list.id && t.completed))

async function setSortBy(sortBy: TaskSortBy) {
  if (props.list.sort_by === sortBy) return
  try {
    await tasks.setSortBy(props.list, sortBy)
  } catch (e) {
    notify.fail(e)
  }
}
async function clearCompleted() {
  try {
    const n = await tasks.clearCompleted(props.list.id)
    notify.info(tr('tasks.completedDeleted', n))
  } catch (e) {
    notify.fail(e)
  }
}
</script>

<template>
  <v-menu location="bottom end">
    <template #activator="{ props: p }">
      <v-btn v-bind="p" icon="mdi-dots-vertical" size="small" variant="text" :title="$t('common.moreActions')" />
    </template>
    <v-list density="compact" rounded="lg">
      <v-list-subheader>{{ $t('tasks.sortBy') }}</v-list-subheader>
      <v-list-item
        :title="$t('tasks.sortManual')" :active="manual" :prepend-icon="manual ? 'mdi-check' : 'mdi-blank'"
        @click="setSortBy('manual')"
      />
      <v-list-item
        :title="$t('tasks.sortDue')" :active="!manual" :prepend-icon="manual ? 'mdi-blank' : 'mdi-check'"
        @click="setSortBy('due')"
      />
      <v-divider class="my-1" />
      <template v-if="manage">
        <v-list-item prepend-icon="mdi-pencil-outline" :title="$t('taskList.edit')" @click="emit('edit', list)" />
      </template>
      <v-list-item
        prepend-icon="mdi-delete-sweep-outline" :title="$t('tasks.deleteCompleted')" :disabled="!hasCompleted"
        @click="clearCompleted"
      />
      <v-list-item
        v-if="manage && tasks.lists.length > 1" prepend-icon="mdi-delete-outline" :title="$t('tasks.deleteList')"
        base-color="error" @click="removeList(list)"
      />
    </v-list>
  </v-menu>
</template>
