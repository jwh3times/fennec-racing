import { afterEach, describe, expect, it, vi } from 'vitest';
import { createDriverDisclosure } from './driverDisclosure';

afterEach(() => {
  localStorage.clear();
  vi.restoreAllMocks();
  vi.unstubAllGlobals();
});

describe('Driver display withdrawal veto', () => {
  it('persists only a pending veto across reload and never restores display from that marker', () => {
    const first = createDriverDisclosure();
    first.setOwner('synthetic-user');
    first.beginWithdrawal('aaaaaaaa-3760-4000-8000-000000000001', 'personal');
    expect(first.canRead()).toBe(false);
    const reloaded = createDriverDisclosure();
    reloaded.setOwner('synthetic-user');
    expect(reloaded.canRead()).toBe(false);
    expect(reloaded.pendingWithdrawal()).toEqual({
      operationId: 'aaaaaaaa-3760-4000-8000-000000000001',
      scope: 'personal',
    });
    reloaded.finishWithdrawal('aaaaaaaa-3760-4000-8000-000000000001');
    expect(reloaded.pendingWithdrawal()).toBeNull();
    // Removing a veto permits a new protected request, never reuse of previously delivered data.
    expect(reloaded.canRead()).toBe(true);
  });

  it('honours a withdrawal ApexRacers left pending on this address until that one is confirmed', () => {
    const pending = { operationId: 'aaaaaaaa-3760-4000-8000-000000000002', scope: 'sharing' };
    localStorage.setItem('ar_driver_withdrawal_synthetic-user', JSON.stringify(pending));

    const other = createDriverDisclosure();
    other.setOwner('another-user');
    expect(other.canRead()).toBe(true);

    const disclosure = createDriverDisclosure();
    disclosure.setOwner('synthetic-user');
    expect(disclosure.canRead()).toBe(false);
    expect(disclosure.pendingWithdrawal()).toEqual(pending);

    // Confirming some other operation settles nothing.
    disclosure.finishWithdrawal('aaaaaaaa-3760-4000-8000-000000000003');
    expect(disclosure.canRead()).toBe(false);

    // The retry sends the original operation again, so it is recorded under the current name too.
    disclosure.beginWithdrawal(pending.operationId, 'sharing');
    expect(disclosure.canRead()).toBe(false);
    disclosure.finishWithdrawal(pending.operationId);
    const reloaded = createDriverDisclosure();
    reloaded.setOwner('synthetic-user');
    expect(reloaded.canRead()).toBe(true);
    expect(reloaded.pendingWithdrawal()).toBeNull();
  });

  it('keeps an ApexRacers withdrawal pending when a different one is confirmed', () => {
    const pending = { operationId: 'aaaaaaaa-3760-4000-8000-000000000004', scope: 'personal' };
    const disclosure = createDriverDisclosure();
    disclosure.setOwner('synthetic-user');
    disclosure.beginWithdrawal('aaaaaaaa-3760-4000-8000-000000000005', 'sharing');
    // An ApexRacers page still open in another tab starts its own.
    localStorage.setItem('ar_driver_withdrawal_synthetic-user', JSON.stringify(pending));

    disclosure.finishWithdrawal('aaaaaaaa-3760-4000-8000-000000000005');
    expect(disclosure.canRead()).toBe(false);
    expect(disclosure.pendingWithdrawal()).toEqual(pending);
  });

  it('retries its own pending withdrawal before the one ApexRacers left', () => {
    const own = { operationId: 'aaaaaaaa-3760-4000-8000-000000000008', scope: 'personal' };
    const left = { operationId: 'aaaaaaaa-3760-4000-8000-000000000009', scope: 'sharing' };
    localStorage.setItem('ar_driver_withdrawal_synthetic-user', JSON.stringify(left));
    localStorage.setItem('fennec_insights_driver_withdrawal_synthetic-user', JSON.stringify(own));
    const disclosure = createDriverDisclosure();
    disclosure.setOwner('synthetic-user');
    expect(disclosure.pendingWithdrawal()).toEqual(own);

    disclosure.finishWithdrawal(own.operationId);
    expect(disclosure.pendingWithdrawal()).toEqual(left);
    expect(disclosure.canRead()).toBe(false);
  });

  it('records a withdrawal under the current name only', () => {
    const disclosure = createDriverDisclosure();
    disclosure.setOwner('synthetic-user');
    disclosure.beginWithdrawal('aaaaaaaa-3760-4000-8000-000000000010', 'personal');
    expect(localStorage.getItem('fennec_insights_driver_withdrawal_synthetic-user')).not.toBeNull();
    expect(localStorage.getItem('ar_driver_withdrawal_synthetic-user')).toBeNull();
  });

  it('withholds display when what ApexRacers left cannot be read', () => {
    localStorage.setItem('ar_driver_withdrawal_synthetic-user', '{');
    const disclosure = createDriverDisclosure();
    disclosure.setOwner('synthetic-user');
    expect(disclosure.canRead()).toBe(false);
    expect(disclosure.pendingWithdrawal()).toBeNull();

    // A withdrawal confirmed since then settles it, or display would never come back.
    const operationId = 'aaaaaaaa-3760-4000-8000-000000000007';
    disclosure.beginWithdrawal(operationId, 'personal');
    disclosure.finishWithdrawal(operationId);
    expect(disclosure.canRead()).toBe(true);
  });

  it.each([
    'fennec_insights_driver_withdrawal_synthetic-user',
    'ar_driver_withdrawal_synthetic-user',
  ])('pauses display as soon as another tab records a withdrawal as %s', key => {
    const disclosure = createDriverDisclosure();
    disclosure.setOwner('synthetic-user');
    const events: string[] = [];
    const unsubscribe = disclosure.subscribe(event => events.push(event));
    localStorage.setItem(
      key,
      JSON.stringify({ operationId: 'aaaaaaaa-3760-4000-8000-000000000006', scope: 'personal' })
    );
    window.dispatchEvent(new StorageEvent('storage', { key }));
    unsubscribe();
    expect(events).toEqual(['pause']);
  });

  it('signals other tabs through storage under the current name', () => {
    const key = 'fennec_insights_driver_invalidation';
    const disclosure = createDriverDisclosure();
    disclosure.setOwner('synthetic-user');
    localStorage.clear();
    disclosure.invalidate();
    expect(localStorage.getItem(key)).not.toBeNull();

    const events: string[] = [];
    const unsubscribe = disclosure.subscribe(event => events.push(event));
    window.dispatchEvent(new StorageEvent('storage', { key }));
    window.dispatchEvent(new StorageEvent('storage', { key: 'unrelated' }));
    unsubscribe();
    expect(events).toEqual(['revalidate']);
  });

  it('listens to other tabs on the current channel', () => {
    const channels: { name: string; onmessage?: (event: { data: string }) => void }[] = [];
    vi.stubGlobal(
      'BroadcastChannel',
      class {
        onmessage?: (event: { data: string }) => void;
        name: string;
        constructor(name: string) {
          this.name = name;
          channels.push(this);
        }
        postMessage() {}
        close() {}
      }
    );
    const disclosure = createDriverDisclosure();
    disclosure.setOwner('synthetic-user');
    const events: string[] = [];
    const unsubscribe = disclosure.subscribe(event => events.push(event));
    expect(channels.map(channel => channel.name)).toEqual(['fennec-insights-driver-disclosure']);
    channels[0].onmessage?.({ data: 'invalidate' });
    unsubscribe();
    expect(events).toEqual(['revalidate']);
  });

  it('keeps a withdrawal that could not be stored until that one is confirmed', () => {
    const disclosure = createDriverDisclosure();
    disclosure.setOwner('synthetic-user');
    vi.spyOn(localStorage, 'setItem').mockImplementation(() => {
      throw new Error('Storage is full');
    });
    const operationId = 'aaaaaaaa-3760-4000-8000-000000000013';
    expect(() => disclosure.beginWithdrawal(operationId, 'personal')).toThrow('Storage is full');

    disclosure.finishWithdrawal('aaaaaaaa-3760-4000-8000-000000000014');
    expect(disclosure.canRead()).toBe(false);
    disclosure.finishWithdrawal(operationId);
    expect(disclosure.canRead()).toBe(true);
  });
});
