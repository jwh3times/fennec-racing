### Added

- Signing in opens the page you asked for while signed out, instead of always the Dashboard. So does
  cancelling a pending deletion as you sign in. Signing out yourself starts from the Dashboard again.

### Changed

- "Continue to Sign In" and the other links on the pages that account emails open now load the next
  page from the server, so a move to a new address can take you there without the link's token.
- Browsers check with the server each time a page of the app loads, so a new version or a redirect
  takes effect straight away.

### Fixed

- Confirming an email address or an address change no longer reports a link that worked as invalid
  when the browser still held a session.
