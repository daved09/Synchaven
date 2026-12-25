import type { APIRequestContext } from '@playwright/test'
import { berlinDate, createEvent, expect, firstId, openCalendar, test } from '../support/fixtures'

/** Creates a contact through the API and returns its ID. */
async function createContact(
  api: APIRequestContext,
  given: string,
  family: string,
  phones: { type: string; value: string }[] = [],
  emails: { type: string; value: string }[] = [],
): Promise<string> {
  const res = await api.post('/api/contacts', {
    data: {
      addressbook_id: await firstId(api, '/api/addressbooks'),
      full_name: `${given} ${family}`, prefix: '', given_name: given, additional_names: '', family_name: family,
      suffix: '', nickname: '', organization: '', department: '', title: '', phones, emails, addresses: [], urls: [],
      birthday: '', note: '', categories: [],
    },
  })
  expect(res.ok(), await res.text()).toBeTruthy()
  return (await res.json()).id
}

test.describe('contacts linked to events', () => {
  test('link a contact when creating an event and call, text or email it from the event', async ({ page, api }) => {
    const anna = await createContact(
      api, 'Anna', 'Berg',
      [{ type: 'work', value: '+49 30 1234-5' }, { type: 'mobile', value: '+49 171 555 0101' }],
      [{ type: 'home', value: 'anna@example.org' }],
    )
    await openCalendar(page)
    await page.getByRole('button', { name: /Create/ }).click()
    await page.getByRole('listitem').filter({ hasText: 'Event' }).first().click()

    const dialog = page.getByRole('dialog').filter({ hasText: 'New event' })
    await dialog.getByLabel('Title').fill('Lunch with Anna')
    await dialog.getByRole('combobox', { name: 'Contacts' }).fill('Ann')
    await page.getByRole('option', { name: /Anna Berg/ }).click()
    await expect(dialog.locator('.v-chip').filter({ hasText: 'Anna Berg' })).toBeVisible()
    await dialog.getByLabel('Title').click()
    await dialog.getByRole('button', { name: 'Save' }).click()
    await expect(page.getByText('Event created')).toBeVisible()

    await page.getByRole('button', { name: 'Lunch with Anna' }).click()
    const details = page.getByRole('dialog').filter({ hasText: 'Lunch with Anna' })
    const row = details.getByTestId('event-contact')
    await expect(row).toHaveCount(1)
    await expect(row).toContainText('Anna Berg')

    // Two numbers: the buttons offer both, text messages to the mobile number first
    await row.getByRole('button', { name: 'Call: Anna Berg' }).click()
    const callMenu = page.locator('.v-overlay--active .v-list').last()
    await expect(callMenu.getByRole('link')).toHaveCount(2)
    await expect(callMenu.getByRole('link').first()).toHaveAttribute('href', 'tel:+493012345')
    await page.keyboard.press('Escape')

    await row.getByRole('button', { name: 'Message: Anna Berg' }).click()
    const smsMenu = page.locator('.v-overlay--active .v-list').last()
    await expect(smsMenu.getByRole('link').first()).toHaveAttribute('href', 'sms:+491715550101')
    await page.keyboard.press('Escape')

    // One address: the button is the link itself
    await expect(row.getByRole('link', { name: 'Send email: Anna Berg' })).toHaveAttribute('href', 'mailto:anna@example.org')

    // The link is stored on the server
    const range = `start=${berlinDate(-40)}T00:00:00Z&end=${berlinDate(40)}T00:00:00Z`
    const events = await (await api.get(`/api/events?${range}`)).json()
    expect(events).toHaveLength(1)
    expect(events[0].contact_ids).toEqual([anna])
  })

  test('removing the contact in the dialog unlinks it; other clients keep the links', async ({ page, api }) => {
    const ben = await createContact(api, 'Ben', 'Kraus', [{ type: 'mobile', value: '0170 1234567' }])
    const ev = await createEvent(api, 'Coffee')
    const res = await api.put(`/api/events/${ev.id}`, {
      data: { ...ev, contact_ids: [ben] },
    })
    expect(res.ok(), await res.text()).toBeTruthy()

    // A client without the field (e.g. the Android app) keeps the links
    const { contact_ids: _, ...withoutContacts } = await res.json()
    const kept = await api.put(`/api/events/${ev.id}`, { data: { ...withoutContacts, title: 'Coffee break' } })
    expect((await kept.json()).contact_ids).toEqual([ben])

    // Someone else's or unknown contacts are rejected
    const bad = await api.put(`/api/events/${ev.id}`, { data: { ...withoutContacts, contact_ids: ['nobody'] } })
    expect(bad.status()).toBe(400)

    await openCalendar(page)
    await page.getByRole('button', { name: 'Coffee break' }).click()
    const details = page.getByRole('dialog').filter({ hasText: 'Coffee break' })
    const row = details.getByTestId('event-contact')
    await expect(row).toContainText('Ben Kraus')
    await expect(row.getByRole('link', { name: 'Call: Ben Kraus' })).toHaveAttribute('href', 'tel:01701234567')
    await expect(row.getByRole('link', { name: 'Message: Ben Kraus' })).toHaveAttribute('href', 'sms:01701234567')

    await details.getByTitle('Edit').click()
    const editor = page.getByRole('dialog').filter({ hasText: 'Edit event' })
    await editor.locator('.v-chip').filter({ hasText: 'Ben Kraus' }).getByRole('button').click()
    await editor.getByRole('button', { name: 'Save' }).click()
    await expect(page.getByText('Event saved')).toBeVisible()
    expect((await (await api.get(`/api/events/${ev.id}`)).json()).contact_ids).toEqual([])
  })

  test('moving one occurrence of a series keeps its reminders and contacts', async ({ page, api }) => {
    const dora = await createContact(api, 'Dora', 'Ernst')
    // The 10th is always in the shown month, with a week row below it to drag into
    const start = `${berlinDate().slice(0, 8)}10T09:00:00Z`
    const ev = await createEvent(api, 'Piano lesson', { date: start.slice(0, 10) })
    const put = await api.put(`/api/events/${ev.id}`, {
      data: { ...ev, rrule: 'FREQ=MONTHLY;COUNT=2', reminders: [15, 60], contact_ids: [dora] },
    })
    expect(put.ok(), await put.text()).toBeTruthy()

    await openCalendar(page)
    const item = page.getByRole('button', { name: 'Piano lesson' })
    const box = (await item.boundingBox())!
    const week = (await page.locator('.week').first().boundingBox())!
    await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2)
    await page.mouse.down()
    await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2 + week.height, { steps: 5 })
    await page.mouse.up()
    await page.getByRole('dialog').filter({ hasText: 'Move recurring event?' }).getByRole('button', { name: 'Move' }).click()
    await expect(page.getByText('Event moved')).toBeVisible()

    const range = `start=${berlinDate(-40)}T00:00:00Z&end=${berlinDate(80)}T00:00:00Z`
    const occurrences: { event_id: string }[] = await (await api.get(`/api/events?${range}`)).json()
    const detachedId = occurrences.find((o) => o.event_id !== ev.id)!.event_id
    const detached = await (await api.get(`/api/events/${detachedId}`)).json()
    expect(detached.rrule).toBeNull()
    expect(detached.reminders).toEqual([15, 60])
    expect(detached.contact_ids).toEqual([dora])
    const series = await (await api.get(`/api/events/${ev.id}`)).json()
    expect(series.exdates.map((d: string) => Date.parse(d))).toEqual([Date.parse(start)])
  })

  test('deleting a contact removes it from its events', async ({ api }) => {
    const carla = await createContact(api, 'Carla', 'Diaz')
    const ev = await createEvent(api, 'Dinner')
    await api.put(`/api/events/${ev.id}`, { data: { ...ev, contact_ids: [carla] } })
    expect((await api.delete(`/api/contacts/${carla}`)).ok()).toBeTruthy()
    expect((await (await api.get(`/api/events/${ev.id}`)).json()).contact_ids).toEqual([])
  })
})
