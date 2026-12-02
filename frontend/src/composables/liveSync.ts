import { onMounted, onUnmounted } from 'vue'
import { api, writesPending } from '@/api/client'

/** How often to look for changes while the page is visible */
const POLL_MS = 15_000

/**
 * Keeps the data of a view up to date without reloading the page: asks the server for its change counter
 * every few seconds while the page is visible (and right away when it becomes visible again or the device
 * goes back online) and calls `refresh` when the counter has moved – after changes from the app, CardDAV,
 * subscribed calendars or another browser tab.
 */
export function useLiveSync(refresh: () => Promise<unknown>) {
  let known: number | null = null
  let timer: ReturnType<typeof setTimeout> | undefined
  let running = false
  let stopped = false

  async function check() {
    if (running || stopped || document.visibilityState !== 'visible') return
    running = true
    try {
      const { rev } = await api.changes()
      // Wait for own changes to finish: the reload would otherwise show a state in between
      if (known !== null && rev !== known && !writesPending()) {
        await refresh()
        known = rev
      } else if (known === null) {
        known = rev
      }
    } catch {
      // offline or server restarting – try again with the next check
    } finally {
      running = false
      schedule()
    }
  }
  function schedule() {
    clearTimeout(timer)
    if (!stopped && document.visibilityState === 'visible') timer = setTimeout(check, POLL_MS)
  }
  function onVisible() {
    if (document.visibilityState === 'visible') check()
    else clearTimeout(timer)
  }

  onMounted(() => {
    document.addEventListener('visibilitychange', onVisible)
    window.addEventListener('online', check)
    check()
  })
  onUnmounted(() => {
    stopped = true
    clearTimeout(timer)
    document.removeEventListener('visibilitychange', onVisible)
    window.removeEventListener('online', check)
  })
}
