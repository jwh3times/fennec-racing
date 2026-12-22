### Added

- Fennec Overlays comes as an installer and as a portable ZIP. The installer is for your Windows
  account only and needs no administrator rights or sign-in. Neither needs anything else installed.
- The first time it starts, Fennec Overlays copies your layout and theme from Race Engineer
  Overlays. It never changes the old files, and never replaces a file you already have in the new
  folder. If it can't read one of them, it uses the default for that one, says why in its log, and
  tries again each time it starts until you fix the old file or add your own.

### Changed

- Your layout and theme are now in `%APPDATA%\Fennec Racing\Overlays\`, and the log is in
  `%LOCALAPPDATA%\Fennec Racing\Overlays\logs\`. Both were in folders named `reo`, which Fennec
  Overlays no longer writes to. Uninstalling leaves the new folders in place.
- Fennec Overlays and Race Engineer Overlays still don't run at the same time: whichever starts
  second closes.
