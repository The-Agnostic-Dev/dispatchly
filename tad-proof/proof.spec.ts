import { test, expect } from '@playwright/test';

async function signIn(page) {
  await page.goto('/login');
  await page.locator('input[name=username]').fill('tolu');
  await page.locator('input[name=password]').fill('dispatch2026');
  await page.getByRole('button', { name: 'Sign in' }).click();
  await expect(page.locator('h1')).toHaveText('Dispatch board');
}

async function ensureSuleAtLimitAndAttemptExceed(page) {
  for (let i = 0; i < 3; i++) {
    await page.goto('/');
    const firstWaiting = page.locator('section[data-column=waiting] li.order-card a.ref').first();
    await expect(firstWaiting).toBeVisible();
    await firstWaiting.click();
    const riderSelect = page.locator('select[name=rider_id]');
    await expect(riderSelect).toBeVisible();
    const suleOption = page.locator('select[name=rider_id] option', { hasText: 'Sule Ibrahim' });
    const value = await suleOption.getAttribute('value');
    if (!value) throw new Error('Sule Ibrahim is not in the rider list');
    await riderSelect.selectOption(value);
    await page.getByRole('button', { name: 'Assign' }).click();
    const flash = page.locator('.flash');
    await expect(flash).toBeVisible();
    const text = await flash.innerText();
    if (text.includes('already has 2 jobs')) {
      return;
    }
  }
  throw new Error('Could not trigger a refusal for Sule Ibrahim');
}

test('Done when 1: A rider with a limit of 2 active jobs must never have more than 2 jobs assigned at any time.', async ({ page }) => {
  await signIn(page);
  await ensureSuleAtLimitAndAttemptExceed(page);
  await page.goto('/riders');
  const suleRow = page.locator('tr', { hasText: 'Sule Ibrahim' });
  const jobsCell = suleRow.locator('td').nth(3);
  await expect(jobsCell).toHaveText('2 / 2');
});

test("Done when 2: When an assignment request would exceed a rider's limit, the system must reject the request and return an error indicating the limit has been reached.", async ({ page }) => {
  await signIn(page);
  await ensureSuleAtLimitAndAttemptExceed(page);
  const flash = page.locator('.flash');
  await expect(flash).toContainText('Sule Ibrahim already has 2 jobs');
  await expect(page.locator('h1 .badge-pending')).toHaveText('Waiting for rider');
});

test('Done when 3: Any attempt that results in a rider having more than the allowed number of jobs must be recorded in an audit log, including the identity of the user or process that performed the assignment.', async ({ page }) => {
  await signIn(page);
  await ensureSuleAtLimitAndAttemptExceed(page);
  const rejectionLine = page.locator('.timeline li', { hasText: 'Limit reached: Sule Ibrahim has 2 of 2 active jobs; assignment refused.' }).first();
  await expect(rejectionLine).toContainText('by Tolulope Adebayo');
});