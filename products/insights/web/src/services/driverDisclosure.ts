import { flushSync } from 'react-dom';

type DisplayEvent = 'pause' | 'revalidate';
export type WithdrawalScope = 'personal' | 'sharing';
export type PendingWithdrawal = { operationId: string; scope: WithdrawalScope };
const InvalidationKey = 'fennec_insights_driver_invalidation';
const WithdrawalKey = 'fennec_insights_driver_withdrawal_';
/** Where ApexRacers kept the same record. The new build first runs at the address ApexRacers used,
 * so a withdrawal it left unconfirmed there must still hide Driver data and be retried with its
 * original operation ID (fennec-racing#38). Read and cleared, never written. */
const ApexRacersWithdrawalKey = 'ar_driver_withdrawal_';

function readWithdrawal(key: string): PendingWithdrawal | null | 'uncertain' {
  try {
    const value = localStorage.getItem(key);
    if (!value) return null;
    const parsed: unknown = JSON.parse(value);
    if (typeof parsed !== 'object' || parsed === null) return 'uncertain';
    const record = parsed as Record<string, unknown>;
    return typeof record.operationId === 'string' &&
      /^[a-f0-9]{8}(-[a-f0-9]{4}){3}-[a-f0-9]{12}$/i.test(record.operationId) &&
      (record.scope === 'personal' || record.scope === 'sharing')
      ? { operationId: record.operationId, scope: record.scope }
      : 'uncertain';
  } catch {
    return 'uncertain';
  }
}

/** Browser lifecycle signals can only discard display and ask the protected endpoint again.
 * Neither another tab nor a local event grants authorization or carries Driver data. */
export function createDriverDisclosure() {
  const listeners = new Set<(event: DisplayEvent) => void>();
  let offline = false;
  let owner: string | null = null;
  // One per User: several can use the same page, and storage may have refused to keep theirs.
  const memoryPending = new Map<string, PendingWithdrawal>();
  let channel: BroadcastChannel | undefined;
  const keys = () => [WithdrawalKey + owner, ApexRacersWithdrawalKey + owner];
  const pending = (): PendingWithdrawal | null | 'uncertain' => {
    if (!owner) return null;
    const remembered = memoryPending.get(owner);
    if (remembered) return remembered;
    const [current, apexRacers] = keys().map(readWithdrawal);
    return current ?? apexRacers;
  };
  const connected = () =>
    !offline && navigator.onLine && document.visibilityState !== 'hidden' && pending() === null;
  const emit = (event: DisplayEvent) =>
    flushSync(() => {
      for (const listener of listeners) listener(event);
    });
  const pause = () => emit('pause');
  const revalidate = () => emit(connected() ? 'revalidate' : 'pause');
  const disconnect = () => {
    offline = true;
    pause();
  };
  const reconnect = () => {
    offline = false;
    revalidate();
  };
  const resume = () => {
    offline = !navigator.onLine;
    revalidate();
  };
  const storage = (event: Event) => {
    const changed = (event as StorageEvent).key;
    if (
      changed === null ||
      changed === InvalidationKey ||
      changed?.startsWith(WithdrawalKey) ||
      changed?.startsWith(ApexRacersWithdrawalKey)
    )
      revalidate();
  };
  const broadcast = () => {
    channel?.postMessage('invalidate');
    try {
      localStorage.setItem(InvalidationKey, crypto.randomUUID());
    } catch {
      /* A lost signal cannot grant access. */
    }
  };
  const events: [EventTarget, string, (event: Event) => void][] = [
    [window, 'offline', disconnect],
    [window, 'online', reconnect],
    [window, 'focus', resume],
    [window, 'pagehide', pause],
    [window, 'pageshow', resume],
    [document, 'visibilitychange', resume],
    [window, 'storage', storage],
  ];
  return {
    canRead: connected,
    invalidate() {
      revalidate();
      broadcast();
    },
    setOwner(current: string | null) {
      owner = current;
      revalidate();
      broadcast();
    },
    pendingWithdrawal(): PendingWithdrawal | null {
      const value = pending();
      return value === 'uncertain' ? null : value;
    },
    /** Whether a withdrawal was left here that can't be read, so neither its operation ID nor its
     * scope is known. It may have been a personal one, so only a personal one settles it. */
    hasUnreadableWithdrawal: () => pending() === 'uncertain',
    /** Closes display for a withdrawal about to be sent. Returns whether this browser would still
     * know of it after a reload. If not, it is known only to this page, and must still be sent. */
    beginWithdrawal(operationId: string, scope: WithdrawalScope): boolean {
      if (!owner) throw new Error('Sign in before withdrawing Driver consent.');
      if (scope !== 'personal' && pending() === 'uncertain')
        throw new Error('Only a personal withdrawal settles one that cannot be read.');
      const operation = { operationId, scope };
      memoryPending.set(owner, operation);
      pause();
      broadcast();
      const stored = readWithdrawal(WithdrawalKey + owner);
      // Another tab may have left a different one since this page last looked. It stays.
      if (stored === null || stored === 'uncertain') {
        try {
          localStorage.setItem(WithdrawalKey + owner, JSON.stringify(operation));
          broadcast();
        } catch {
          /* The page's own record keeps display closed, and the server can still be told. */
        }
      }
      return keys()
        .map(readWithdrawal)
        .some(kept => kept !== null && kept !== 'uncertain' && kept.operationId === operationId);
    },
    finishWithdrawal(operationId: string) {
      const value = pending();
      if (!owner || value === null || value === 'uncertain' || value.operationId !== operationId)
        return;
      for (const key of keys()) {
        const stored = readWithdrawal(key);
        if (
          stored === 'uncertain' ? value.scope === 'personal' : stored?.operationId === operationId
        )
          localStorage.removeItem(key);
      }
      memoryPending.delete(owner);
      revalidate();
      broadcast();
    },
    subscribe(listener: (event: DisplayEvent) => void) {
      if (!listeners.size) {
        for (const [target, event, handler] of events) target.addEventListener(event, handler);
        if (typeof window.BroadcastChannel !== 'undefined') {
          channel = new window.BroadcastChannel('fennec-insights-driver-disclosure');
          channel.onmessage = event => {
            if (event.data === 'invalidate') revalidate();
          };
        }
      }
      listeners.add(listener);
      return () => {
        listeners.delete(listener);
        if (!listeners.size) {
          for (const [target, event, handler] of events) target.removeEventListener(event, handler);
          channel?.close();
          channel = undefined;
        }
      };
    },
  };
}

export const driverDisclosure = createDriverDisclosure();
