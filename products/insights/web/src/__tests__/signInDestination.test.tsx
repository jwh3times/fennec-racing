import { act, render, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import App from '../App';
import { AccountPendingDeletionError, api, type AuthResult } from '../services/api';
import { session } from '../services/session';

vi.mock('../services/api', async importOriginal => {
  const { mockApiModule } = await import('../test/apiMock');
  return mockApiModule(importOriginal);
});

vi.mock('../services/db', () => ({
  dbGet: vi.fn<(key: string) => Promise<unknown>>().mockResolvedValue(undefined),
  dbSet: vi.fn<(key: string, value: unknown) => Promise<void>>().mockResolvedValue(undefined),
  dbRemove: vi.fn<(key: string) => Promise<void>>().mockResolvedValue(undefined),
}));

const claims = { sub: 'u1', name: 'Returning', email: 'returning@example.com', role: 'Standard' };
const signedIn: AuthResult = {
  token: `h.${btoa(JSON.stringify(claims))}.s`,
  refreshToken: 'refresh',
  userId: 'u1',
  displayName: 'Returning',
};

const address = () => window.location.pathname + window.location.search + window.location.hash;

/** Opens the app the way a bookmark does: a fresh history entry with nothing remembered. */
function open(path: string) {
  window.history.pushState(null, '', path);
  render(<App />);
}

async function signIn() {
  const user = userEvent.setup();
  await user.type(await screen.findByLabelText(/email address/i), 'returning@example.com');
  await user.type(screen.getByLabelText(/^password$/i), 'Pass1234');
  await user.click(screen.getByRole('button', { name: /access telemetry/i }));
  return user;
}

describe('the page a signed-out User asked for', () => {
  beforeEach(() => {
    // Pages load nothing here: only the address is under test.
    for (const call of Object.values(api))
      vi.mocked(call).mockReturnValue(new Promise<never>(() => {}));
    vi.mocked(api.getFeatureFlags).mockResolvedValue([]);
    vi.mocked(api.login).mockResolvedValue(signedIn);
    vi.mocked(api.revokeToken).mockResolvedValue(undefined);
  });

  afterEach(async () => {
    await act(() => session.clear());
  });

  it('opens after sign-in with its query and fragment', async () => {
    open('/support?topic=laps#contact');
    await waitFor(() => expect(address()).toBe('/login'));

    await signIn();

    await waitFor(() => expect(address()).toBe('/support?topic=laps#contact'));
  });

  it('opens after cancelling a pending deletion', async () => {
    vi.mocked(api.login).mockRejectedValue(
      new AccountPendingDeletionError('Scheduled for deletion.', '2026-12-31T09:30:00Z')
    );
    vi.mocked(api.cancelAccountDeletion).mockResolvedValue(signedIn);
    open('/support?topic=laps');

    const user = await signIn();
    await user.click(await screen.findByRole('button', { name: /cancel deletion/i }));

    await waitFor(() => expect(address()).toBe('/support?topic=laps'));
  });

  it('is forgotten by someone who signs out there on purpose', async () => {
    open('/settings');
    const user = await signIn();
    await user.click(await screen.findByRole('button', { name: /disconnect/i }));
    await waitFor(() => expect(address()).toBe('/login'));

    await signIn();

    await waitFor(() => expect(address()).toBe('/dashboard'));
  });

  it('is forgotten by someone who signs out after asking for deletion there', async () => {
    vi.mocked(api.requestAccountDeletion).mockResolvedValue({
      deletionDueAt: '2026-12-31T09:30:00Z',
    });
    open('/settings');
    const user = await signIn();
    await user.click(await screen.findByRole('button', { name: /delete account…/i }));
    const dialog = within(screen.getByRole('dialog'));
    await user.type(dialog.getByLabelText(/current password/i), 'Pass1234');
    await user.type(dialog.getByLabelText(/to confirm/i), 'returning@example.com');
    await user.click(dialog.getByRole('button', { name: /delete/i }));
    await user.click(await screen.findByRole('button', { name: 'Sign out' }));
    await waitFor(() => expect(address()).toBe('/login'));

    await signIn();

    await waitFor(() => expect(address()).toBe('/dashboard'));
  });

  it('cannot be chosen by the link that opened sign-in', async () => {
    open('/login?returnTo=//elsewhere.example&destination=//elsewhere.example');

    await signIn();

    await waitFor(() => expect(address()).toBe('/dashboard'));
  });
});
