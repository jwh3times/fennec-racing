/**
 * Clears what an ApexRacers page kept in this browser. The app reads none of it, but the database
 * holds sign-in tokens, and signing out here would otherwise leave them behind.
 *
 * `ar_driver_withdrawal_*` stays: `driverDisclosure.ts` still honours a withdrawal ApexRacers left
 * unconfirmed, and clears it once it is confirmed.
 *
 * Runs on every page load. An ApexRacers tab still open holds the deletion back until it closes, so
 * a later load may be the one that finishes it.
 */
export function clearApexRacersLeftovers(): void {
  try {
    indexedDB.deleteDatabase('apexracers');
  } catch {
    // The browser refuses its database here, so this page can't clear it either.
  }
  try {
    for (const key of ['ar_theme', 'ar_sidebar_collapsed', 'ar_driver_invalidation'])
      localStorage.removeItem(key);
  } catch {
    // Storage may be unavailable; the app works without it.
  }
}
