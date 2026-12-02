import type { Page } from '@playwright/test'
import { createEvent, expect, firstId, openCalendar, test } from '../support/fixtures'

/** The web UI checks for changes every few seconds and when the device goes back online – trigger it right away */
async function checkNow(page: Page) {
  await page.evaluate(() => window.dispatchEvent(new Event('online')))
}

test.describe('changes from other devices', () => {
  test('events and tasks show up in the calendar without reloading the page', async ({ page, api }) => {
    await openCalendar(page)
    // Marks this page load: it must survive until the end
    await page.evaluate(() => ((window as unknown as { marker: boolean }).marker = true))

    // Made "elsewhere" (as the app or a CardDAV client would) through the API
    await createEvent(api, 'Dentist from the phone')
    const res = await api.post('/api/tasks', {
      data: { list_id: await firstId(api, '/api/task-lists'), title: 'Task from the phone', notes: '', due: null, all_day: true },
    })
    expect(res.ok(), await res.text()).toBeTruthy()

    await expect(async () => {
      await checkNow(page)
      await expect(page.getByText('Dentist from the phone').first()).toBeVisible({ timeout: 1000 })
    }).toPass()
    await page.getByTitle('Tasks', { exact: true }).click()
    await expect(page.locator('.v-navigation-drawer--right').getByText('Task from the phone')).toBeVisible()

    expect(await page.evaluate(() => (window as unknown as { marker?: boolean }).marker)).toBe(true)
  })

  test('contacts show up without reloading the page', async ({ page, api }) => {
    await page.goto('/contacts')
    await expect(page.getByText('No contacts yet')).toBeVisible()
    await page.evaluate(() => ((window as unknown as { marker: boolean }).marker = true))

    const book = await firstId(api, '/api/addressbooks')
    const vcf = ['BEGIN:VCARD', 'VERSION:3.0', 'N:Hamilton;Margaret;;;', 'FN:Margaret Hamilton', 'END:VCARD', ''].join('\r\n')
    const res = await api.post(`/api/addressbooks/${book}/import`, { data: vcf, headers: { 'Content-Type': 'text/vcard' } })
    expect(res.ok(), await res.text()).toBeTruthy()

    await expect(async () => {
      await checkNow(page)
      await expect(page.getByRole('main').getByText('Margaret Hamilton').first()).toBeVisible({ timeout: 1000 })
    }).toPass()
    expect(await page.evaluate(() => (window as unknown as { marker?: boolean }).marker)).toBe(true)
  })

  test('nothing is reloaded while nothing changes', async ({ page, user }) => {
    void user
    await openCalendar(page)
    const loads: string[] = []
    page.on('request', (r) => {
      if (/\/api\/(events|tasks|calendars)\b/.test(r.url())) loads.push(r.url())
    })
    const checked = page.waitForResponse((r) => r.url().endsWith('/api/changes'))
    await checkNow(page)
    await checked
    await page.waitForTimeout(500)
    expect(loads).toEqual([])
  })
})
