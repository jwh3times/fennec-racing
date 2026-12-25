import { act, fireEvent, render, screen, waitFor } from '@testing-library/react';
import { afterEach, expect, it, vi } from 'vitest';
import { api } from '../services/api';
import { driverDisclosure } from '../services/driverDisclosure';
import { PersonalDriverCard } from './DriverDisclosure';

afterEach(() => {
  localStorage.clear();
  driverDisclosure.setOwner(null);
  vi.restoreAllMocks();
});

/** The server's answer once it has recorded a withdrawal. */
const confirmed: typeof api.withdrawDriver = operation =>
  Promise.resolve({
    ...operation,
    withdrawalRecorded: true,
    writersDrained: true,
    originalLossAt: '2026-10-08T00:00:00Z',
    liveErasureVerified: false,
    backupExpiryVerified: false,
  });

it('clears the own Driver before durable withdrawal resolves and reports no erasure claim', async () => {
  driverDisclosure.setOwner('aaaaaaaa-3760-4000-8000-000000000001');
  vi.spyOn(api, 'getScopedDriverPersonal').mockResolvedValue({
    driverName: 'Authorized Driver',
    officialBestLapSeconds: 89.9,
    iRating: 1500,
    provenance: 'synthetic',
  });
  let complete!: (value: Awaited<ReturnType<typeof api.withdrawDriver>>) => void;
  const withdrawal = vi.spyOn(api, 'withdrawDriver').mockImplementation(
    () =>
      new Promise(resolve => {
        complete = resolve;
      })
  );
  render(<PersonalDriverCard />);
  await screen.findByText('Authorized Driver');
  fireEvent.click(screen.getByRole('button', { name: 'Withdraw personal consent' }));
  expect(screen.queryByText('Authorized Driver')).not.toBeInTheDocument();
  const request = withdrawal.mock.calls[0][0];
  vi.spyOn(api, 'getScopedDriverPersonal').mockRejectedValue(new Error('unavailable'));
  await act(() => {
    complete({
      ...request,
      withdrawalRecorded: true,
      writersDrained: false,
      originalLossAt: '2026-10-08T00:00:00Z',
      liveErasureVerified: false,
      backupExpiryVerified: false,
    });
    return Promise.resolve();
  });
  await waitFor(() => expect(screen.getByRole('status')).toHaveTextContent('Withdrawal recorded'));
  expect(screen.getByRole('status')).toHaveTextContent(
    'Live erasure and backup expiry have not been verified'
  );
  expect(screen.queryByText('Authorized Driver')).not.toBeInTheDocument();
});

it('offers the withdrawal ApexRacers left once its own is confirmed', async () => {
  const owner = 'aaaaaaaa-3760-4000-8000-000000000001';
  const own = { operationId: 'aaaaaaaa-3760-4000-8000-000000000011', scope: 'personal' };
  const left = { operationId: 'aaaaaaaa-3760-4000-8000-000000000012', scope: 'sharing' };
  localStorage.setItem('fennec_insights_driver_withdrawal_' + owner, JSON.stringify(own));
  localStorage.setItem('ar_driver_withdrawal_' + owner, JSON.stringify(left));
  driverDisclosure.setOwner(owner);
  vi.spyOn(api, 'getScopedDriverPersonal').mockRejectedValue(new Error('unavailable'));
  const withdrawal = vi.spyOn(api, 'withdrawDriver').mockImplementation(confirmed);
  render(<PersonalDriverCard />);

  fireEvent.click(screen.getByRole('button', { name: 'Retry withdrawal' }));
  await waitFor(() => expect(screen.getByRole('status')).toHaveTextContent('Withdrawal recorded'));
  fireEvent.click(screen.getByRole('button', { name: 'Retry withdrawal' }));
  await waitFor(() =>
    expect(screen.queryByRole('button', { name: 'Retry withdrawal' })).not.toBeInTheDocument()
  );

  expect(withdrawal.mock.calls.map(([operation]) => operation)).toEqual([own, left]);
  expect(driverDisclosure.canRead()).toBe(true);
});

it('offers a personal withdrawal when the one left in this browser cannot be read', async () => {
  const owner = 'aaaaaaaa-3760-4000-8000-000000000001';
  localStorage.setItem('fennec_insights_driver_withdrawal_' + owner, '{');
  driverDisclosure.setOwner(owner);
  const read = vi.spyOn(api, 'getScopedDriverPersonal').mockRejectedValue(new Error('unavailable'));
  const withdrawal = vi
    .spyOn(api, 'withdrawDriver')
    .mockRejectedValueOnce(new Error('connection lost'))
    .mockImplementation(confirmed);
  render(<PersonalDriverCard />);

  expect(screen.getByRole('status')).toHaveTextContent('could not be read');
  expect(read).not.toHaveBeenCalled();
  // The record may have been a personal withdrawal, so a sharing one alone isn't offered.
  expect(
    screen.queryByRole('button', { name: 'Withdraw sharing consent' })
  ).not.toBeInTheDocument();

  fireEvent.click(screen.getByRole('button', { name: 'Withdraw personal consent' }));
  await waitFor(() => expect(screen.getByRole('status')).toHaveTextContent('not been confirmed'));
  // From here there is a readable operation to retry.
  expect(screen.getByRole('status')).not.toHaveTextContent('could not be read');
  fireEvent.click(screen.getByRole('button', { name: 'Retry withdrawal' }));
  await waitFor(() => expect(screen.getByRole('status')).toHaveTextContent('Withdrawal recorded'));

  const [first, second] = withdrawal.mock.calls.map(([operation]) => operation);
  expect(first.scope).toBe('personal');
  expect(second).toEqual(first);
  expect(screen.queryByRole('button')).not.toBeInTheDocument();
  expect(driverDisclosure.canRead()).toBe(true);
});

it('still offers a personal withdrawal when an unreadable one is left after its own', async () => {
  const owner = 'aaaaaaaa-3760-4000-8000-000000000001';
  const own = { operationId: 'aaaaaaaa-3760-4000-8000-000000000021', scope: 'sharing' };
  localStorage.setItem('fennec_insights_driver_withdrawal_' + owner, JSON.stringify(own));
  localStorage.setItem('ar_driver_withdrawal_' + owner, '{');
  driverDisclosure.setOwner(owner);
  vi.spyOn(api, 'getScopedDriverPersonal').mockRejectedValue(new Error('unavailable'));
  vi.spyOn(api, 'withdrawDriver').mockImplementation(confirmed);
  render(<PersonalDriverCard />);

  fireEvent.click(screen.getByRole('button', { name: 'Retry withdrawal' }));
  await waitFor(() => expect(screen.getByRole('status')).toHaveTextContent('could not be read'));
  expect(screen.getByRole('status')).toHaveTextContent('Withdrawal recorded');
  expect(screen.getByRole('button')).toHaveTextContent('Withdraw personal consent');
});

it('sends a withdrawal the browser could not store, and says to finish it on this page', async () => {
  driverDisclosure.setOwner('aaaaaaaa-3760-4000-8000-000000000001');
  vi.spyOn(api, 'getScopedDriverPersonal').mockResolvedValue({
    driverName: 'Authorized Driver',
    officialBestLapSeconds: 89.9,
    iRating: 1500,
    provenance: 'synthetic',
  });
  vi.spyOn(localStorage, 'setItem').mockImplementation(() => {
    throw new Error('Storage is full');
  });
  const withdrawal = vi
    .spyOn(api, 'withdrawDriver')
    .mockRejectedValueOnce(new Error('connection lost'))
    .mockImplementation(confirmed);
  render(<PersonalDriverCard />);
  await screen.findByText('Authorized Driver');

  fireEvent.click(screen.getByRole('button', { name: 'Withdraw sharing consent' }));
  await waitFor(() =>
    expect(screen.getByRole('status')).toHaveTextContent('before you close or reload this page')
  );
  expect(screen.queryByText('Authorized Driver')).not.toBeInTheDocument();
  fireEvent.click(screen.getByRole('button', { name: 'Retry withdrawal' }));
  await waitFor(() => expect(screen.getByRole('status')).toHaveTextContent('Withdrawal recorded'));

  expect(withdrawal).toHaveBeenCalledTimes(2);
  expect(withdrawal.mock.calls[1]).toEqual(withdrawal.mock.calls[0]);
});
