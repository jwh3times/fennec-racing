### Changed

- The overlay app is now `fennec-overlays.exe` instead of `reo-app.exe`, and the developer CLI is
  `fennec-cli.exe` instead of `reo.exe`. Type `fennec-cli` wherever you typed `reo`:
  `reo record --tape <tape>`, for example, is now `fennec-cli record --tape <tape>`.
- The notification-area icon and the app's messages say Fennec Overlays. The log is now
  `fennec-overlays.log`, with the previous run's in `fennec-overlays.1.log`, in the same folder as
  before.
- Your layout and theme are still read from `%APPDATA%\reo\`. Because both apps use that folder,
  Fennec Overlays doesn't start while Race Engineer Overlays is running.
