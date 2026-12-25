### Changed

- When a consent withdrawal left in your browser can't be read, the Dashboard says so and offers to
  withdraw personal consent, which settles it and ends sharing too. Before, your Driver data stayed
  hidden there with nothing to press.

### Fixed

- Withdrawing consent now reaches the server even when your browser can't store the request. If it
  isn't confirmed, the Dashboard asks you to retry before you close or reload the page.
- Retrying an older withdrawal in one tab no longer drops a newer one from another tab, which let
  your Driver data show again.
- When several people use one page and the browser can't store withdrawals, one person's unconfirmed
  withdrawal no longer replaces another's.
