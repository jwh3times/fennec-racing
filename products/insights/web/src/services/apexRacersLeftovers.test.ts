import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { clearApexRacersLeftovers } from './apexRacersLeftovers';

const deleteDatabase = vi.fn<(name: string) => void>();

beforeEach(() => {
  localStorage.clear();
  deleteDatabase.mockReset();
  vi.stubGlobal('indexedDB', { deleteDatabase });
});

afterEach(() => {
  vi.restoreAllMocks();
  vi.unstubAllGlobals();
  localStorage.clear();
});

describe('clearApexRacersLeftovers', () => {
  it('deletes the database that held the ApexRacers sign-in tokens, and no other', () => {
    clearApexRacersLeftovers();

    expect(deleteDatabase.mock.calls).toEqual([['apexracers']]);
  });

  it('removes the ApexRacers preferences and keeps a pending withdrawal and its own entries', () => {
    const kept = {
      ar_driver_withdrawal_owner: '{"operationId":"pending"}',
      fennec_insights_theme: 'dark',
      fennec_insights_sidebar_collapsed: 'true',
    };
    const old = { ar_theme: 'light', ar_sidebar_collapsed: 'false', ar_driver_invalidation: 'x' };
    for (const [key, value] of Object.entries({ ...old, ...kept }))
      localStorage.setItem(key, value);

    clearApexRacersLeftovers();

    const left = Array.from({ length: localStorage.length }, (_, i) => localStorage.key(i)!);
    expect(Object.fromEntries(left.map(key => [key, localStorage.getItem(key)]))).toEqual(kept);
  });

  it('still deletes the tokens when the browser refuses local storage', () => {
    vi.spyOn(localStorage, 'removeItem').mockImplementation(() => {
      throw new Error('denied');
    });

    expect(clearApexRacersLeftovers).not.toThrow();
    expect(deleteDatabase).toHaveBeenCalledWith('apexracers');
  });

  it('lets the app start, and clears the preferences, when the browser refuses its database', () => {
    localStorage.setItem('ar_theme', 'light');
    deleteDatabase.mockImplementation(() => {
      throw new Error('denied');
    });

    expect(clearApexRacersLeftovers).not.toThrow();
    expect(localStorage.getItem('ar_theme')).toBeNull();
  });
});
