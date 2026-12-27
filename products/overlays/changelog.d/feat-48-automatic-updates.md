### Added

- Fennec Overlays updates itself. It looks for a newer version when it starts and every four hours,
  downloads it in the background, and installs it the next time you start the app, which then reopens
  as the new version. Only versions approved for release are installed. There is no update feed before
  the launch, so for now the menu says **This copy can't update itself**.
- Updates never run while iRacing is connected, or for 30 seconds after it disconnects. A session that
  starts stops a check or a download, and an update that is waiting installs at a later start.
- The icon's menu has **Check for updates**, and **Check automatically**, which turns the automatic
  checks off. That choice is kept in `updates.toml`, in your settings folder.
- Without a connection, or when an update fails, the version you have keeps working. The log says what
  happened, and a version that didn't install isn't tried again until you check for updates yourself.
- The installer, the ZIP and the update package carry `THIRD-PARTY-NOTICES.txt`, with the licenses of
  the libraries the programs are built with.

### Changed

- `fennec-promote` refuses a release with no recorded pass of `packaging/check-update.mjs`, and one
  whose copies couldn't update later because they read another feed or trust another root.
