import { render, screen, waitFor } from '@testing-library/react';
import { MemoryRouter } from 'react-router';
import { describe, it, expect, vi, beforeEach } from 'vitest';
import VerifyEmailPage from './VerifyEmailPage';
import { forgetFollowedLinks } from './followOnce';
import { api } from '../../services/api';

vi.mock('../../services/api', async importOriginal => {
  const { mockApiModule } = await import('../../test/apiMock');
  return mockApiModule(importOriginal);
});

function renderAt(search: string) {
  return render(
    <MemoryRouter initialEntries={[`/verify-email${search}`]}>
      <VerifyEmailPage />
    </MemoryRouter>
  );
}

describe('VerifyEmailPage', () => {
  beforeEach(() => {
    vi.clearAllMocks();
    forgetFollowedLinks();
  });

  it('confirms the change and shows success', async () => {
    (api.confirmEmailChange as ReturnType<typeof vi.fn>).mockResolvedValue(undefined);
    renderAt('?userId=u1&email=new@example.com&token=tok');
    await waitFor(() =>
      expect(api.confirmEmailChange).toHaveBeenCalledWith('u1', 'new@example.com', 'tok')
    );
    expect(await screen.findByText(/email.*updated/i)).toBeInTheDocument();
  });

  it('shows an error for an invalid link (missing params)', () => {
    renderAt('');
    expect(screen.getByText(/invalid or has expired/i)).toBeInTheDocument();
    expect(api.confirmEmailChange).not.toHaveBeenCalled();
    expect(api.confirmEmail).not.toHaveBeenCalled();
  });

  it('shows an error when confirmation fails', async () => {
    (api.confirmEmailChange as ReturnType<typeof vi.fn>).mockRejectedValue(new Error('expired'));
    renderAt('?userId=u1&email=new@example.com&token=bad');
    expect(await screen.findByText(/expired/i)).toBeInTheDocument();
  });

  // ── New-account confirmation ─────────────────────────────────────────────
  //
  // The same page serves both emailed links. A change link names the address it is moving to; a
  // new-account link has no address to move, only the account it activates.

  it('confirms a new account when the link carries no target address', async () => {
    (api.confirmEmail as ReturnType<typeof vi.fn>).mockResolvedValue(undefined);
    renderAt('?userId=u1&token=tok');

    await waitFor(() => expect(api.confirmEmail).toHaveBeenCalledWith('u1', 'tok'));
    expect(api.confirmEmailChange).not.toHaveBeenCalled();
    expect(await screen.findByText(/your account is active/i)).toBeInTheDocument();
    expect(screen.getByRole('link', { name: /continue to sign in/i })).toBeInTheDocument();
  });

  it('titles itself for the account it is confirming, not for an email change', async () => {
    (api.confirmEmail as ReturnType<typeof vi.fn>).mockResolvedValue(undefined);
    renderAt('?userId=u1&token=tok');
    expect(
      await screen.findByRole('heading', { level: 1, name: /confirm your email/i })
    ).toBeInTheDocument();
  });

  it('sends a failed new-account confirmation back to sign in, not to settings', async () => {
    (api.confirmEmail as ReturnType<typeof vi.fn>).mockRejectedValue(new Error('link expired'));
    renderAt('?userId=u1&token=stale');

    expect(await screen.findByText(/link expired/i)).toBeInTheDocument();
    // Settings is behind the sign-in this person cannot complete yet.
    const back = screen.getByRole('link', { name: /back to sign in/i });
    expect(back).toHaveAttribute('href', '/login');
  });

  it.each([
    ['a newer token', '?userId=u1&email=a@example.com&token=newer'],
    ['another address', '?userId=u1&email=b@example.com&token=tok'],
    ['another User', '?userId=u2&email=a@example.com&token=tok'],
  ])('follows a second link with %s as its own', async (_, second) => {
    const request = vi.spyOn(api, 'confirmEmailChange').mockReset().mockResolvedValue(undefined);

    renderAt('?userId=u1&email=a@example.com&token=tok').unmount();
    renderAt(second);

    expect(await screen.findByText(/email.*updated/i)).toBeInTheDocument();
    expect(request).toHaveBeenCalledTimes(2);
  });

  // The app remounts its routes when the signed-in User changes, which a browser that still holds a
  // session does just after the page opens. The API refuses a request that overlaps the first, so a
  // second one would report a link that worked as invalid.
  it.each([
    ['confirmEmail', '?userId=u1&token=tok', /your account is active/i],
    ['confirmEmailChange', '?userId=u1&email=new@example.com&token=tok', /email.*updated/i],
  ] as const)('follows the link once when the page remounts: %s', async (call, search, done) => {
    let succeed!: () => void;
    const request = vi
      .spyOn(api, call)
      .mockReset()
      .mockReturnValueOnce(new Promise<void>(resolve => (succeed = resolve)))
      .mockRejectedValue(new Error('Invalid or expired link.'));

    const first = renderAt(search);
    await waitFor(() => expect(request).toHaveBeenCalled());
    first.unmount();
    renderAt(search);
    succeed();

    expect(await screen.findByText(done)).toBeInTheDocument();
    expect(request).toHaveBeenCalledTimes(1);
  });
});
