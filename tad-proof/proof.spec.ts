import { test, expect } from '@playwright/test';

test("Done when 1: When a new order is created with a distance that falls in the 10‑20 km band after the tariff update, the order fee is 1,500 Naira.", async ({ page }) => {
  await page.goto('/login');
  await page.getByLabel('Username').fill('kemi');
  await page.getByLabel('Password').fill('dispatch2026');
  await page.getByRole('button', { name: 'Sign in' }).click();

  await page.goto('/settings/tariff');
  const bandRow = page.locator('tr', { hasText: '10 to 20 km' });
  await bandRow.locator('input').fill('1500');
  await page.getByRole('button', { name: 'Save band fees' }).click();
  await expect(page.locator('.flash')).toContainText('Distance band fees saved.');

  await page.goto('/orders/new');
  await page.getByLabel('Merchant name').fill("Ronke's Closet");
  await page.getByLabel('Merchant phone').fill('08023341190');
  await page.selectOption('select[name="pickup_area_id"]', { label: 'Yaba' });
  await page.getByLabel('Pickup address').fill('14 Herbert Macaulay Way');
  await page.getByLabel('Customer name').fill('Band Fee Customer One');
  await page.getByLabel('Customer phone').fill('08031234567');
  await page.selectOption('select[name="dropoff_area_id"]', { label: 'Surulere' });
  await page.getByLabel('Drop-off address').fill('22 Bode Thomas St');
  await page.getByLabel('Distance (km, from the map)').fill('15');
  await page.getByRole('button', { name: 'Create order' }).click();
  await expect(page.locator('.flash')).toContainText('created');

  const distanceLine = page.locator('[data-testid="fee"] tr', { hasText: 'Distance' });
  await expect(distanceLine).toContainText('Distance (15.0 km)');
  await expect(distanceLine).toContainText('₦1,500.00');
  await expect(distanceLine).not.toContainText('₦1,200.00');
});

test("Done when 2: The order summary page displays a fee of 1,500 Naira for such new orders.", async ({ page }) => {
  await page.goto('/login');
  await page.getByLabel('Username').fill('kemi');
  await page.getByLabel('Password').fill('dispatch2026');
  await page.getByRole('button', { name: 'Sign in' }).click();

  await page.goto('/settings/tariff');
  const bandRow = page.locator('tr', { hasText: '10 to 20 km' });
  await bandRow.locator('input').fill('1500');
  await page.getByRole('button', { name: 'Save band fees' }).click();
  await expect(page.locator('.flash')).toContainText('Distance band fees saved.');

  await page.goto('/orders/new');
  await page.getByLabel('Merchant name').fill("Ronke's Closet");
  await page.getByLabel('Merchant phone').fill('08023341190');
  await page.selectOption('select[name="pickup_area_id"]', { label: 'Yaba' });
  await page.getByLabel('Pickup address').fill('14 Herbert Macaulay Way');
  await page.getByLabel('Customer name').fill('Band Fee Customer Two');
  await page.getByLabel('Customer phone').fill('08031234567');
  await page.selectOption('select[name="dropoff_area_id"]', { label: 'Surulere' });
  await page.getByLabel('Drop-off address').fill('22 Bode Thomas St');
  await page.getByLabel('Distance (km, from the map)').fill('15');
  await page.getByRole('button', { name: 'Create order' }).click();
  await expect(page.locator('.flash')).toContainText('created');

  const feeCard = page.locator('[data-testid="fee"]');
  await expect(feeCard).toContainText('₦1,500.00');
  const total = page.locator('[data-testid="fee"] [data-fee-total]');
  await expect(total).toHaveAttribute('data-fee-total', '330000');
  await expect(total).toContainText('₦3,300.00');
});
