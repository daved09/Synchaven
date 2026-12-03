<script setup lang="ts">
import { t } from '@/i18n'
import { ref, watch } from 'vue'
import type { TaskList } from '@/api/types'
import { useNotifyStore } from '@/stores/notify'
import { useTasksStore } from '@/stores/tasks'

const open = defineModel<boolean>({ required: true })
const props = defineProps<{ list: TaskList | null }>()
const tasks = useTasksStore()
const notify = useNotifyStore()

const name = ref('')
const saving = ref(false)
const formRef = ref()

watch(open, (v) => {
  if (!v) return
  name.value = props.list?.name ?? ''
})

async function save() {
  const { valid } = await formRef.value.validate()
  if (!valid) return
  saving.value = true
  try {
    if (props.list) await tasks.updateList(props.list.id, { name: name.value, visible: props.list.visible })
    else await tasks.createList({ name: name.value })
    notify.info(props.list ? t('taskList.saved') : t('taskList.created'))
    open.value = false
  } catch (e) {
    notify.fail(e)
  } finally {
    saving.value = false
  }
}
</script>

<template>
  <v-dialog v-model="open" max-width="440">
    <v-card :title="list ? $t('taskList.edit') : $t('taskList.new')" color="surface-container-high">
      <v-card-text>
        <v-form ref="formRef" @submit.prevent="save">
          <v-text-field
            v-model="name" :label="$t('common.name')" autofocus maxlength="100"
            :rules="[(v: string) => !!v.trim() || $t('common.nameRequired')]"
          />
        </v-form>
      </v-card-text>
      <v-card-actions class="px-6 pb-4">
        <v-btn variant="outlined" @click="open = false">{{ $t('common.cancel') }}</v-btn>
        <v-spacer />
        <v-btn color="primary" variant="flat" :loading="saving" @click="save">{{ $t('common.save') }}</v-btn>
      </v-card-actions>
    </v-card>
  </v-dialog>
</template>
