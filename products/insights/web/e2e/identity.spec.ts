import { expect, test, type Page } from '@playwright/test';
import { login, logout, registerNewUser, TEST_PASSWORD } from './helpers/users';

/** Everything one of the app's IndexedDB databases holds, or null when this origin has none. */
async function readDatabase(page: Page, name: string): Promise<Record<string, unknown> | null> {
  return page.evaluate(async name => {
    if (!(await indexedDB.databases()).some(database => database.name === name)) return null;
    return new Promise<Record<string, unknown>>((resolve, reject) => {
      const request = indexedDB.open(name);
      request.onerror = () => reject(request.error ?? new Error('Database failed to open'));
      request.onsuccess = () => {
        const db = request.result;
        const store = db.transaction('session', 'readonly').objectStore('session');
        const keys = store.getAllKeys();
        const values = store.getAll();
        values.onerror = () => reject(values.error ?? new Error('Database failed to read'));
        values.onsuccess = () => {
          db.close();
          resolve(
            Object.fromEntries(keys.result.map((key, i) => [key as string, values.result[i]]))
          );
        };
      };
    });
  }, name);
}

/** Leaves the session an ApexRacers page kept, under the names it used. */
async function leaveApexRacersSession(page: Page, session: Record<string, string>): Promise<void> {
  await page.evaluate(async session => {
    await new Promise<void>((resolve, reject) => {
      const request = indexedDB.open('apexracers', 1);
      request.onupgradeneeded = () => request.result.createObjectStore('session');
      request.onerror = () => reject(request.error ?? new Error('Database failed to open'));
      request.onsuccess = () => {
        const db = request.result;
        const transaction = db.transaction('session', 'readwrite');
        for (const [key, value] of Object.entries(session))
          transaction.objectStore('session').put(value, key);
        transaction.onerror = () => reject(transaction.error ?? new Error('Session write failed'));
        transaction.oncomplete = () => {
          db.close();
          resolve();
        };
      };
    });
  }, session);
}

test('a browser still holding an ApexRacers session signs in again with the same password', async ({
  page,
  browser,
  baseURL,
}) => {
  const email = await registerNewUser(page);

  // Live tokens, so only their place in storage can keep them from being used.
  const signedIn = await page.request.post('/api/auth/login', {
    data: { email, password: TEST_PASSWORD },
  });
  const { token, refreshToken } = (await signedIn.json()) as Record<string, string>;
  const left = { ar_token: token, ar_refresh_token: refreshToken };

  const returning = await browser.newContext({ baseURL });
  try {
    const visit = await returning.newPage();
    await visit.goto('/');
    await leaveApexRacersSession(visit, left);
    await visit.evaluate(() => localStorage.setItem('ar_theme', 'light'));

    await visit.goto('/dashboard');
    await expect(visit).toHaveURL(/\/login/);
    await login(visit, email, TEST_PASSWORD);

    // The new session is under the new names, and nothing ApexRacers left is still here.
    const current = await readDatabase(visit, 'fennec-insights');
    expect(Object.keys(current ?? {}).sort()).toEqual([
      'fennec_insights_refresh_token',
      'fennec_insights_token',
    ]);
    expect(Object.values(current ?? {})).not.toContain(refreshToken);
    await expect
      .poll(() =>
        visit.evaluate(async () => (await indexedDB.databases()).map(database => database.name))
      )
      .toEqual(['fennec-insights']);
    const stored = await visit.evaluate(() => Object.keys(localStorage));
    expect(stored.length).toBeGreaterThan(0);
    expect(stored.filter(key => !key.startsWith('fennec_insights_'))).toEqual([]);
    // The API runs in Development here, over plain HTTP, where a browser refuses the __Host- name.
    expect((await returning.cookies()).map(cookie => cookie.name)).toEqual([
      'fennec_insights_device',
    ]);
    // A refresh token can be spent only once, so this one was cleared without being used.
    const unspent = await visit.request.post('/api/auth/refresh', { data: { refreshToken } });
    expect(unspent.ok()).toBe(true);
  } finally {
    await returning.close();
  }
});

test('each address keeps its own session and device cookie', async ({ page, context, baseURL }) => {
  const email = await registerNewUser(page);
  const first = new URL(baseURL!);
  const second = new URL(baseURL!);
  second.hostname = first.hostname === 'localhost' ? '127.0.0.1' : 'localhost';

  // The same server under another name: nothing carries over, and the same password signs in.
  await page.goto(new URL('/dashboard', second).href);
  await expect(page).toHaveURL(new RegExp(`^${second.origin}/login`));
  expect(await readDatabase(page, 'fennec-insights')).toEqual({});
  await page.getByRole('tab', { name: 'Sign In' }).click();
  await page.getByLabel('Email Address').fill(email);
  await page.getByLabel('Password', { exact: true }).fill(TEST_PASSWORD);
  await page.getByRole('button', { name: 'Access Telemetry' }).click();
  await expect(page).toHaveURL(`${second.origin}/dashboard`);

  // Each address was given its own device, and neither cookie names a parent domain.
  const devices = (await context.cookies()).filter(c => c.name === 'fennec_insights_device');
  expect(devices.map(cookie => cookie.domain).sort()).toEqual(
    [first.hostname, second.hostname].sort()
  );
  expect(new Set(devices.map(cookie => cookie.value)).size).toBe(2);

  // Signing out of one leaves the other signed in.
  await logout(page);
  await page.goto(new URL('/dashboard', first).href);
  await expect(page.getByRole('heading', { level: 1, name: /welcome back/i })).toBeVisible();
  await expect(page).toHaveURL(`${first.origin}/dashboard`);
});
