import { expect, openCalendar, test } from '../support/fixtures'

test.describe('task board', () => {
  test('one column per ticked list, tasks added in their column', async ({ page, user }) => {
    void user
    await openCalendar(page)
    await page.getByTitle('Tasks', { exact: true }).click()
    await expect(page).toHaveURL(/\/tasks$/)

    const board = page.locator('.board')
    const myTasks = board.locator('.column', { hasText: 'My tasks' })
    await expect(myTasks.getByText('No tasks yet')).toBeVisible()

    // A second list gets its own column
    await board.getByRole('button', { name: 'New task list' }).click()
    const dialog = page.getByRole('dialog').filter({ hasText: 'New task list' })
    await dialog.getByLabel('Name').fill('Household')
    await dialog.getByRole('button', { name: 'Save' }).click()
    const household = board.locator('.column', { hasText: 'Household' })
    await expect(household).toBeVisible()
    await expect(board.locator('.column-head .name')).toHaveText(['My tasks', 'Household'])

    await household.getByLabel('New task').fill('Clean windows')
    await household.getByLabel('New task').press('Enter')
    await expect(household.getByText('Clean windows')).toBeVisible()
    await expect(myTasks.getByText('Clean windows')).toBeHidden()

    // Unticking the list in the sidebar hides its column
    await page.locator('.v-navigation-drawer').locator('.v-list-item', { hasText: 'Household' }).locator('.v-checkbox-btn').click()
    await expect(household).toBeHidden()

    // Checking off in the board, and the details open on click
    await myTasks.getByLabel('New task').fill('Buy milk')
    await myTasks.getByLabel('New task').press('Enter')
    await myTasks.locator('.task', { hasText: 'Buy milk' }).locator('.name').click()
    await expect(page.getByRole('dialog').getByText('Buy milk')).toBeVisible()
    await page.keyboard.press('Escape')
    await myTasks.locator('.task', { hasText: 'Buy milk' }).getByTitle('Mark as done').click()
    await expect(myTasks.getByText('Completed (1)')).toBeVisible()
  })

  test('drag a task into another list, between its tasks, with its subtasks', async ({ page, user }) => {
    void user
    await page.goto('/tasks')
    const board = page.locator('.board')
    const myTasks = board.locator('.column', { hasText: 'My tasks' })
    await expect(myTasks).toBeVisible()
    await board.getByRole('button', { name: 'New task list' }).click()
    await page.getByRole('dialog').getByLabel('Name').fill('Household')
    await page.getByRole('dialog').getByRole('button', { name: 'Save' }).click()
    const household = board.locator('.column', { hasText: 'Household' })

    for (const [col, title] of [[myTasks, 'Laundry'], [household, 'Dishes'], [household, 'Vacuum']] as const) {
      await col.getByLabel('New task').fill(title)
      await col.getByLabel('New task').press('Enter')
      await expect(col.locator('.block', { hasText: title })).toBeVisible()
    }
    await myTasks.locator('.task', { hasText: 'Laundry' }).hover()
    await myTasks.getByTitle('Add subtask').first().click()
    await myTasks.getByLabel('New subtask').fill('Sort colours')
    await myTasks.getByLabel('New subtask').press('Enter')
    await expect(myTasks.getByText('Sort colours')).toBeVisible()
    await myTasks.getByLabel('New subtask').press('Escape')
    const titles = household.locator('.block > .task .name')
    await expect(titles).toHaveText(['Vacuum', 'Dishes'])

    // Drop Laundry between Vacuum and Dishes
    const from = await myTasks.locator('.block > .task', { hasText: 'Laundry' }).locator('.name').boundingBox()
    const dishes = await household.locator('.block', { hasText: 'Dishes' }).boundingBox()
    await page.mouse.move(from!.x + 20, from!.y + from!.height / 2)
    await page.mouse.down()
    await page.mouse.move(dishes!.x + 40, dishes!.y + 4, { steps: 15 })
    await page.mouse.up()
    await expect(titles).toHaveText(['Vacuum', 'Laundry', 'Dishes'])
    await expect(household.getByText('Sort colours')).toBeVisible()
    await expect(myTasks.getByText('No tasks yet')).toBeVisible()
    await expect(page.getByText('Moved to “Household”')).toBeVisible()
    await expect(page.getByRole('dialog')).toBeHidden()

    await page.reload()
    await expect(titles).toHaveText(['Vacuum', 'Laundry', 'Dishes'])
    await expect(household.getByText('Sort colours')).toBeVisible()
  })

  test('"Show tasks" of a list in the calendar opens the board', async ({ page, user }) => {
    void user
    await openCalendar(page)
    await expect(page.locator('.v-navigation-drawer--right')).toHaveCount(0)
    const item = page.locator('.v-navigation-drawer .v-list-item', { hasText: 'My tasks' })
    await item.hover()
    await item.locator('.item-menu').click()
    await page.locator('.v-overlay--active').getByText('Show tasks').click()
    await expect(page).toHaveURL(/\/tasks$/)
    await expect(page.locator('.board .column', { hasText: 'My tasks' })).toBeVisible()
  })
})
