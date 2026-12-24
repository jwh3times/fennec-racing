import type { Location } from 'react-router';

const DEFAULT_DESTINATION = '/dashboard';

/** What the sign-in guards leave in the history entry for the sign-in page. */
export interface SignInState {
  destination: string;
}

/**
 * Remembers the page a signed-out User asked for. It travels in the history entry rather than the
 * address, so no link can choose where sign-in leads, and the page never appears in a URL or log.
 */
export function rememberDestination({ pathname, search, hash }: Location): SignInState {
  return { destination: pathname + search + hash };
}

/** Where sign-in leads: the remembered page, or the Dashboard when there is none. */
export function signInDestination(state: unknown): string {
  return (state as SignInState | null)?.destination ?? DEFAULT_DESTINATION;
}
