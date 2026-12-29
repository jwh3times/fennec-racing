import { expect, test, type BrowserContext, type Page, type Request } from '@playwright/test';
import { waitForEmailedLink } from './helpers/mail';
import { registerNewUser, RESET_PASSWORD, TEST_PASSWORD, uniqueEmail } from './helpers/users';

/**
 * Returning Users across the domain switch (fennec-racing#52). One server answers at two addresses:
 * the suite's own stands for the old one and its twin for the new one. The routing planned in
 * fennec-racing#61 is stood in for below: at the old address, a page an email opens and the API are
 * served as they are, and every other page is redirected with its path and query. Only page loads
 * are redirected: the pages left at the old address still need their scripts and styles from it.
 */
const EMAILED_PAGES = ['/reset-password', '/verify-email', '/cancel-deletion', '/forgot-password'];

function addresses(baseURL: string | undefined) {
  const old = new URL(baseURL!);
  const next = new URL(baseURL!);
  next.hostname = old.hostname === 'localhost' ? '127.0.0.1' : 'localhost';
  return { old: old.origin, next: next.origin };
}

/** Starts redirecting, and returns the requests the browser then sends to the new address. */
async function switchDomains(context: BrowserContext, { old, next }: ReturnType<typeof addresses>) {
  const sent: Request[] = [];
  context.on('request', request => {
    if (new URL(request.url()).origin === next) sent.push(request);
  });
  await context.route(
    url => url.origin === old,
    async (route, request) => {
      const url = new URL(request.url());
      if (request.resourceType() !== 'document' || EMAILED_PAGES.includes(url.pathname))
        return route.continue();
      return route.fulfill({
        status: 302,
        headers: { location: next + url.pathname + url.search },
      });
    }
  );
  return sent;
}

async function submitSignIn(page: Page, email: string, password = TEST_PASSWORD) {
  await page.getByLabel('Email Address').fill(email);
  await page.getByLabel('Password', { exact: true }).fill(password);
  await page.getByRole('button', { name: 'Access Telemetry' }).click();
}

/** Asks for the account's deletion the way Settings does. */
async function requestDeletion(page: Page, email: string) {
  const signedIn = await page.request.post('/api/auth/login', {
    data: { email, password: TEST_PASSWORD },
  });
  const { token } = (await signedIn.json()) as { token: string };
  const requested = await page.request.post('/api/auth/request-deletion', {
    headers: { Authorization: `Bearer ${token}` },
    data: { currentPassword: TEST_PASSWORD, confirmEmail: email },
  });
  expect(requested.ok()).toBe(true);
}

test('an old bookmark opens its page once an active User signs in at the new address', async ({
  page,
  browser,
  baseURL,
}) => {
  const email = await registerNewUser(page);
  const { old, next } = addresses(baseURL);
  const returning = await browser.newContext({ baseURL });
  try {
    await switchDomains(returning, { old, next });
    const visit = await returning.newPage();
    await visit.goto(`${old}/support?topic=laps`);
    await expect(visit).toHaveURL(`${next}/login`);

    // Reloading the sign-in page doesn't lose it, and a refused password doesn't either.
    await visit.reload();
    await submitSignIn(visit, email, 'WrongPass123');
    await expect(visit.getByText('Invalid email or password.')).toBeVisible();
    await submitSignIn(visit, email);

    await expect(visit).toHaveURL(`${next}/support?topic=laps`);
    await expect(visit.getByRole('heading', { level: 1 })).toBeVisible();

    // Signing out on purpose forgets the page.
    await visit.goto(`${next}/settings`);
    await visit.getByRole('button', { name: 'Disconnect' }).click();
    await expect(visit).toHaveURL(`${next}/login`);
    await submitSignIn(visit, email);
    await expect(visit).toHaveURL(`${next}/dashboard`);
  } finally {
    await returning.close();
  }
});

test('a locked User is refused at the new address, whatever page they asked for', async ({
  page,
  browser,
  baseURL,
}) => {
  const email = await registerNewUser(page);
  const { old, next } = addresses(baseURL);
  const returning = await browser.newContext({ baseURL });
  try {
    await switchDomains(returning, { old, next });
    const visit = await returning.newPage();
    for (let attempt = 0; attempt < 5; attempt++)
      await visit.request.post(`${next}/api/auth/login`, {
        data: { email, password: 'WrongPass123' },
      });

    await visit.goto(`${old}/settings`);
    await submitSignIn(visit, email);

    await expect(visit.getByText('Invalid email or password.')).toBeVisible();
    await expect(visit).toHaveURL(`${next}/login`);
  } finally {
    await returning.close();
  }
});

test('a pending deletion keeps its date at the new address, and cancelling opens the page asked for', async ({
  page,
  browser,
  baseURL,
}) => {
  const email = await registerNewUser(page);
  await requestDeletion(page, email);
  const { old, next } = addresses(baseURL);
  const returning = await browser.newContext({ baseURL });
  try {
    await switchDomains(returning, { old, next });
    const visit = await returning.newPage();

    // The server names the date, so signing in at each address must show the same one.
    const told = await page.request.post('/api/auth/login', {
      data: { email, password: TEST_PASSWORD },
    });
    expect(told.status()).toBe(409);
    const { message } = (await told.json()) as { message: string };

    await visit.goto(`${old}/support`);
    await submitSignIn(visit, email);
    await expect(visit.getByText(message)).toBeVisible();
    await visit.getByRole('button', { name: 'Back to sign in' }).click();
    await submitSignIn(visit, email);
    await expect(visit.getByText(message)).toBeVisible();

    await visit.getByRole('button', { name: 'Cancel deletion' }).click();
    await expect(visit).toHaveURL(`${next}/support`);
  } finally {
    await returning.close();
  }
});

test('emailed actions finish at the old address, then sign-in moves without their tokens', async ({
  page,
  browser,
  baseURL,
}) => {
  const { old, next } = addresses(baseURL);

  // Everything is asked for before the switch.
  const joining = uniqueEmail();
  await page.request.post('/api/auth/register', {
    data: { email: joining, password: TEST_PASSWORD },
  });
  const confirm = await waitForEmailedLink(joining, /confirm your apexracers email/i);

  const email = await registerNewUser(page);
  const moved = uniqueEmail();
  const signedIn = await page.request.post('/api/auth/login', {
    data: { email, password: TEST_PASSWORD },
  });
  const { token } = (await signedIn.json()) as { token: string };
  await page.request.post('/api/auth/request-email-change', {
    headers: { Authorization: `Bearer ${token}` },
    data: { newEmail: moved, currentPassword: TEST_PASSWORD },
  });
  const change = await waitForEmailedLink(moved, /confirm your new apexracers email/i);

  const forgetful = await registerNewUser(page);
  await page.request.post('/api/auth/forgot-password', { data: { email: forgetful } });
  const reset = await waitForEmailedLink(forgetful, /reset your apexracers password/i);

  const leaving = await registerNewUser(page);
  await requestDeletion(page, leaving);
  const cancel = await waitForEmailedLink(leaving, /scheduled for deletion/i);

  const actions: {
    link: URL;
    act: (visit: Page) => Promise<void>;
    done: RegExp;
    email: string;
    password?: string;
  }[] = [
    { link: confirm, act: async () => {}, done: /your account is active/i, email: joining },
    { link: change, act: async () => {}, done: /has been updated to/i, email: moved },
    {
      link: reset,
      act: async visit => {
        await visit.getByLabel('New Password').fill(RESET_PASSWORD);
        await visit.getByLabel('Confirm Password').fill(RESET_PASSWORD);
        await visit.getByRole('button', { name: 'Reset Password' }).click();
      },
      done: /your password has been reset/i,
      email: forgetful,
      password: RESET_PASSWORD,
    },
    {
      link: cancel,
      act: visit => visit.getByRole('button', { name: 'Keep my account' }).click(),
      done: /the deletion is cancelled/i,
      email: leaving,
    },
  ];

  for (const { link, act, done, email, password } of actions) {
    await test.step(link.pathname, async () => {
      const reader = await browser.newContext({ baseURL });
      try {
        const sent = await switchDomains(reader, { old, next });
        const visit = await reader.newPage();
        await visit.goto(old + link.pathname + link.search);
        await act(visit);
        await expect(visit.getByText(done)).toBeVisible();
        expect(new URL(visit.url()).origin).toBe(old);

        await visit.getByRole('link', { name: 'Continue to Sign In' }).click();
        await expect(visit).toHaveURL(`${next}/login`);
        await submitSignIn(visit, email, password);
        await expect(visit).toHaveURL(`${next}/dashboard`);

        const secret = link.searchParams.get('token')!;
        const headers = await Promise.all(sent.map(request => request.allHeaders()));
        // The new address learns which site the User came from, and nothing more.
        expect(headers[0].referer).toBe(`${old}/`);
        const everything = sent.map(
          (request, i) => `${request.url()} ${JSON.stringify(headers[i])} ${request.postData()}`
        );
        for (const form of [secret, encodeURIComponent(secret)])
          expect(everything.filter(request => request.includes(form))).toEqual([]);
      } finally {
        await reader.close();
      }
    });
  }
});
