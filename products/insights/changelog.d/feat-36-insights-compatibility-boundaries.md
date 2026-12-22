### Added

- The independent journal has a second record format that carries the Fennec Insights identity. The
  server always reads both formats and never changes a stored record. New records stay in the
  ApexRacers format until an operator sets `INDEPENDENT_JOURNAL_RECORD_FORMAT` to `fennec`. That
  can't be undone: an ApexRacers server refuses whatever depends on a record in the new format.
