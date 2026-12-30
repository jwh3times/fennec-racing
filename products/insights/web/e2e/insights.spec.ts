import { expect, test } from '@playwright/test';
import { auditA11y } from './helpers/a11y';
import { registerNewUser } from './helpers/users';

test('keyboard comparison in the synthetic Race Week across screen sizes', async ({ page }) => {
  test.skip(!process.env.E2E_DEMO, 'Requires the synthetic catalog');
  await registerNewUser(page);
  for (const [width, colorScheme] of [
    [360, 'light'],
    [1280, 'dark'],
  ] as const) {
    await page.setViewportSize({ width, height: 740 });
    await page.emulateMedia({ colorScheme });
    await page.goto('/series/9900/weeks/1');
    await expect(page.getByText('Demo data', { exact: true })).toBeVisible();
    const car = page.getByRole('link', { name: 'Apex GT3 Falcon' });
    await expect(car).toBeVisible();
    expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBe(width);
    await expect(page.locator('html')).toHaveClass(/theme-auto/);
    await expect(page.getByRole('button', { name: 'Best lap' })).toHaveAttribute(
      'aria-pressed',
      'true'
    );
    await auditA11y(page);
    await car.focus();
    await page.keyboard.press('Enter');
    await expect(page).toHaveURL(/\/series\/9900\/weeks\/1\/cars\/9911\/percentile$/);
    await expect(page.getByText('Lap time distribution')).toBeVisible();
    await expect(page.getByText('Field best', { exact: true })).toBeVisible();
    expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBe(width);
    await auditA11y(page);
  }
});
