### Added

- A way to check a download before you run it, using only what comes with Windows. Each promoted
  release will come with a signed description of its files and an `INSTALL.md` with the commands.
  Those also say whether the release is signed for Windows, which releases before 1.0 aren't.
- `fennec-promote`, the maintainer's tool for approving a tested prerelease without rebuilding it. It
  checks the exact files that were tested, signs the approval and keeps the update feed. No release
  has been promoted yet, and Fennec Overlays doesn't update itself yet.
