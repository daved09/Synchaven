import { defineStore } from 'pinia'
import { ref } from 'vue'
import { ApiError } from '@/api/client'
import { t } from '@/i18n'

export interface NotifyAction {
  label: string
  run: () => void
}

export const useNotifyStore = defineStore('notify', () => {
  const show = ref(false)
  const text = ref('')
  const error = ref(false)
  /** Button next to the message (e.g. "Undo"); replaces "OK" */
  const action = ref<NotifyAction | null>(null)

  function info(msg: string, act: NotifyAction | null = null) {
    text.value = msg
    error.value = false
    action.value = act
    show.value = true
  }
  function fail(e: unknown, fallback = t('errors.generic')) {
    text.value = e instanceof ApiError || e instanceof Error ? e.message : fallback
    error.value = true
    action.value = null
    show.value = true
  }
  /** Runs the action once and closes the message */
  function runAction() {
    const a = action.value
    action.value = null
    show.value = false
    a?.run()
  }
  return { show, text, error, action, info, fail, runAction }
})
