import { test, expect } from '@playwright/test';

const PASSWORD = 'dispatch2026';

async function signIn(page: any, username: string) {
  await page.goto('/login');
  await page.getByLabel('Username').fill(username);
  await page.getByLabel('Password').fill(PASSWORD);
  await page.getByRole('button', { name: 'Sign in' }).click();
  await expect(page.getByRole('button', { name: 'Sign out' })).toBeVisible();
}

async function signOut(page: any) {
  await page.getByRole('button', { name: 'Sign out' }).click();
  await expect(page.getByRole('button', { name: 'Sign in' })).toBeVisible();
}

async function createAssignedDelivery(page: any, customer: string) {
  await signIn(page, 'tolu');
  await page.goto('/orders/new');
  await page.getByLabel('Merchant name').fill('Done When Merchant');
  await page.getByLabel('Merchant phone').fill('08031234567');
  await page.getByLabel('Pickup area').selectOption({ label: 'Yaba' });
  await page.getByLabel('Pickup address').fill('1 Test Street');
  await page.getByLabel('Customer name').fill(customer);
  await page.getByLabel('Customer phone').fill('08031234568');
  await page.getByLabel('Drop-off area').selectOption({ label: 'Surulere' });
  await page.getByLabel('Drop-off address').fill('2 Test Street');
  await page.getByLabel('Distance (km, from the map)').fill('4.5');
  await page.getByRole('button', { name: 'Create order' }).click();

  await expect(page.locator('.flash-success', { hasText: 'created. It is now waiting for a rider.' })).toBeVisible();
  const id = new URL(page.url()).pathname.split('/').pop();
  if (!id) throw new Error('created order id missing');
  const h1 = await page.locator('h1').innerText();
  const reference = h1.match(/DL-[0-9]+/)?.[0];
  if (!reference) throw new Error('created order reference missing');

  const rider = page.getByLabel('Rider');
  const chidi = await rider.locator('option', { hasText: 'Chidi Okeke' }).getAttribute('value');
  if (!chidi) throw new Error('Chidi option missing');
  await rider.selectOption(chidi);
  await page.getByRole('button', { name: 'Assign' }).click();
  await expect(page.locator('.flash-success', { hasText: 'Assigned to Chidi Okeke. We have texted them.' })).toBeVisible();

  await signOut(page);
  return { id, reference };
}

async function deliverAsChidi(page: any, customer: string) {
  await signIn(page, 'chidi');
  const job = page.locator('li.job', { hasText: customer });
  await expect(job).toBeVisible();
  await job.getByRole('button', { name: 'Delivered' }).click();
  const flash = page.locator('.flash-success');
  await expect(flash).toBeVisible();
  return flash;
}

test(`Done when 1: When a rider presses the Delivered button for an order, a green confirmation message is shown and the order status is updated to Delivered in the database.`, async ({ page }) => {
  const customer = 'Done When 1 Customer';
  const { id, reference } = await createAssignedDelivery(page, customer);
  const flash = await deliverAsChidi(page, customer);
  await expect(flash).toContainText(`${reference} marked as delivered.`);
  await signOut(page);
  await signIn(page, 'tolu');
  await page.goto(`/orders/${id}`);
  await expect(page.locator('h1 .badge-delivered')).toHaveText('Delivered');
});

test(`Done when 2: After a successful delivery confirmation, the order no longer appears in the rider's current jobs list.`, async ({ page }) => {
  const customer = 'Done When 2 Customer';
  const { reference } = await createAssignedDelivery(page, customer);
  const flash = await deliverAsChidi(page, customer);
  await expect(flash).toContainText(`${reference} marked as delivered.`);
  await expect(page.locator('li.job', { hasText: customer })).toHaveCount(0);
});

test(`Done when 3: The dispatcher's view of the same order shows the status as Delivered, not Assigned.`, async ({ page }) => {
  const customer = 'Done When 3 Customer';
  const { id, reference } = await createAssignedDelivery(page, customer);
  const flash = await deliverAsChidi(page, customer);
  await expect(flash).toContainText(`${reference} marked as delivered.`);
  await signOut(page);
  await signIn(page, 'tolu');
  await page.goto(`/orders/${id}`);
  await expect(page.locator('h1 .badge-delivered')).toHaveText('Delivered');
  await expect(page.locator('h1 .badge-assigned')).toHaveCount(0);
});

test(`Done when 4: The green confirmation message persists until the rider navigates away, indicating the action was recorded.`, async ({ page }) => {
  const customer = 'Done When 4 Customer';
  const { reference } = await createAssignedDelivery(page, customer);
  const flash = await deliverAsChidi(page, customer);
  await expect(flash).toContainText(`${reference} marked as delivered.`);
  await expect(flash).toBeVisible();
  await page.getByRole('link', { name: 'My jobs' }).click();
  await expect(page.locator('.flash-success')).toHaveCount(0);
});
