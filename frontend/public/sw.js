/* Synchaven service worker: shows reminders for events and tasks that the server sends via Web Push. */

self.addEventListener('install', () => self.skipWaiting())
self.addEventListener('activate', (event) => event.waitUntil(self.clients.claim()))

const TEXTS = {
  en: { locale: 'en-US', today: 'Today', tomorrow: 'Tomorrow', yesterday: 'Yesterday', allDay: '(all day)', due: 'Due' },
  de: { locale: 'de-DE', today: 'Heute', tomorrow: 'Morgen', yesterday: 'Gestern', allDay: '(ganztägig)', due: 'Fällig' },
}
// Language chosen by the server; older payloads have none, so the browser language decides.
let T = TEXTS.en
const pad = (n) => String(n).padStart(2, '0')
const dayKey = (d) => `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())}`

/** All-day events arrive as midnight UTC and are read as a local date. */
function localDate(iso, allDay) {
  const d = new Date(iso)
  return allDay ? new Date(d.getUTCFullYear(), d.getUTCMonth(), d.getUTCDate()) : d
}

function dayLabel(d) {
  const today = new Date()
  today.setHours(0, 0, 0, 0)
  const day = new Date(d)
  day.setHours(0, 0, 0, 0)
  const diff = Math.round((day - today) / 86400000)
  if (diff === 0) return T.today
  if (diff === 1) return T.tomorrow
  if (diff === -1) return T.yesterday
  return d.toLocaleDateString(T.locale, { weekday: 'short', day: 'numeric', month: 'short' })
}

const time = (d) => d.toLocaleTimeString(T.locale, { hour: '2-digit', minute: '2-digit' })

function describe(p) {
  const start = localDate(p.start, p.all_day)
  let when
  if (p.all_day) {
    when = `${dayLabel(start)} ${T.allDay}`
  } else {
    const end = new Date(p.end)
    const sameDay = dayKey(start) === dayKey(end)
    when = sameDay
      ? `${dayLabel(start)}, ${time(start)}–${time(end)}`
      : `${dayLabel(start)}, ${time(start)} – ${dayLabel(end)}, ${time(end)}`
  }
  return p.location ? `${when}\n${p.location}` : when
}

self.addEventListener('push', (event) => {
  let p = {}
  try {
    p = event.data ? event.data.json() : {}
  } catch {
    p = { title: 'Synchaven', body: event.data ? event.data.text() : '' }
  }
  const lang = TEXTS[p.lang] ? p.lang : self.navigator.language.startsWith('de') ? 'de' : 'en'
  // Same rule as the web UI (src/i18n.ts): the browser's variant of the language (en-GB, de-AT …)
  const variant = (self.navigator.languages ?? []).find((l) => l.split('-')[0] === lang)
  T = { ...TEXTS[lang], locale: variant ?? TEXTS[lang].locale }
  const title = p.title || 'Synchaven'
  let options
  if (p.type === 'reminder') {
    const start = localDate(p.start, p.all_day)
    options = {
      body: describe(p),
      tag: p.tag,
      timestamp: start.getTime(),
      data: { url: `/?view=day&date=${dayKey(start)}` },
    }
  } else if (p.type === 'task') {
    const due = localDate(p.due, p.all_day)
    const when = p.all_day ? `${T.due}: ${dayLabel(due)}` : `${T.due}: ${dayLabel(due)}, ${time(due)}`
    options = {
      body: p.notes ? `${when}\n${p.notes}` : when,
      tag: p.tag,
      timestamp: due.getTime(),
      data: { url: `/?view=day&date=${dayKey(due)}` },
    }
  } else {
    options = { body: p.body || '', tag: p.tag || 'synchaven', data: { url: '/' } }
  }
  options.icon = '/favicon.svg'
  options.badge = '/favicon.svg'
  event.waitUntil(self.registration.showNotification(title, options))
})

self.addEventListener('notificationclick', (event) => {
  event.notification.close()
  const url = new URL((event.notification.data && event.notification.data.url) || '/', self.location.origin).href
  event.waitUntil(
    (async () => {
      const windows = await self.clients.matchAll({ type: 'window', includeUncontrolled: true })
      const client = windows.find((c) => new URL(c.url).origin === self.location.origin)
      if (client) {
        await client.focus()
        if ('navigate' in client) await client.navigate(url).catch(() => {})
        return
      }
      await self.clients.openWindow(url)
    })(),
  )
})
