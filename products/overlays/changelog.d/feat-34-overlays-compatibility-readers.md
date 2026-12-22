### Changed

- `reo record` writes `.fennec-tape` files, both for a live recording and when it converts a tape.
  Builds from before this one can't read them.
- `.reo-tape` recordings still play, jump and convert, and are never changed. To repair one that was
  cut off mid-recording, convert it with `reo record --tape <tape>`, which writes a new
  `.fennec-tape` and leaves the original alone.

### Fixed

- Playing or converting a tape that has an index reports a block whose type marker is damaged,
  instead of leaving out what it held without a word.
