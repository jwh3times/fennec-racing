import { fireEvent, render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import type { ComponentType } from 'react';
import { MemoryRouter } from 'react-router';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import CancelDeletionPage from './CancelDeletionPage';
import { forgetFollowedLinks } from './followOnce';
import ForgotPasswordPage from './ForgotPasswordPage';
import ResetPasswordPage from './ResetPasswordPage';
import VerifyEmailPage from './VerifyEmailPage';
import { api } from '../../services/api';

vi.mock('../../services/api', async importOriginal => {
  const { mockApiModule } = await import('../../test/apiMock');
  return mockApiModule(importOriginal);
});

function renderAt(Page: ComponentType, address: string) {
  render(
    <MemoryRouter initialEntries={[address]}>
      <Page />
    </MemoryRouter>
  );
}

/** Clicks the link and reports whether the browser was left to load its address. */
function loadsItsAddress(link: HTMLElement): boolean {
  let left = false;
  const settle = (event: Event) => {
    left = !event.defaultPrevented;
    event.preventDefault(); // jsdom can't navigate
  };
  document.addEventListener('click', settle, { once: true });
  fireEvent.click(link);
  return left;
}

/**
 * The old address keeps serving these pages after the domain switch, for links already emailed.
 * A link the router handled would keep the reader inside the app at the old address; loading it
 * lets the redirect there send them to the new one (fennec-racing#52).
 */
describe('a link leaving a page an email opens', () => {
  beforeEach(() => {
    vi.resetAllMocks();
    forgetFollowedLinks();
  });

  it.each([
    ['an incomplete reset', ResetPasswordPage, '/reset-password', /request a new link/i],
    ['an unused reset', ResetPasswordPage, '/reset-password?email=a@b.c&token=t', /back to sign/i],
    ['an incomplete verification', VerifyEmailPage, '/verify-email', /back to sign in/i],
    ['an incomplete change', VerifyEmailPage, '/verify-email?email=a@b.c', /back to settings/i],
    ['an incomplete cancellation', CancelDeletionPage, '/cancel-deletion', /back to sign in/i],
    ['a sign-in protection notice', ForgotPasswordPage, '/forgot-password', /back to sign in/i],
  ])('is loaded from the server after %s', (_, Page, address, name) => {
    renderAt(Page, address);
    expect(loadsItsAddress(screen.getByRole('link', { name }))).toBe(true);
  });

  it('is loaded from the server once a reset is done', async () => {
    vi.mocked(api.resetPassword).mockResolvedValue(undefined);
    const user = userEvent.setup();
    renderAt(ResetPasswordPage, '/reset-password?email=a@b.c&token=t');
    await user.type(screen.getByLabelText(/new password/i), 'NewPass99');
    await user.type(screen.getByLabelText(/confirm password/i), 'NewPass99');
    await user.click(screen.getByRole('button', { name: /reset password/i }));

    const link = await screen.findByRole('link', { name: /continue to sign in/i });
    expect(loadsItsAddress(link)).toBe(true);
  });

  it('is loaded from the server once an address is confirmed', async () => {
    vi.mocked(api.confirmEmail).mockResolvedValue(undefined);
    renderAt(VerifyEmailPage, '/verify-email?userId=u1&token=t');

    const link = await screen.findByRole('link', { name: /continue to sign in/i });
    expect(loadsItsAddress(link)).toBe(true);
  });
});
