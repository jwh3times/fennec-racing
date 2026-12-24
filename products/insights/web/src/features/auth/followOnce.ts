/**
 * Each emailed link is followed once per page load, however often its page mounts. The app remounts
 * its routes when the signed-in User changes, which a browser still holding a session does when that
 * session is restored or dropped. Should that land while the link's request is in flight, a second
 * request would find the link already spent and report a link that worked as invalid or used.
 */
const followed = new Map<string, Promise<unknown>>();

/** Sends the link's request, or joins the one already following the link that `key` names. */
export function followOnce<T>(key: string, request: () => Promise<T>): Promise<T> {
  const joined = followed.get(key) as Promise<T> | undefined;
  if (joined) return joined;
  const result = request();
  followed.set(key, result);
  // A failed request is forgotten, so following the link again retries it.
  result.catch(() => followed.delete(key));
  return result;
}

/** Forgets the links followed so far. For tests, which load the page many times in one module. */
export function forgetFollowedLinks(): void {
  followed.clear();
}
