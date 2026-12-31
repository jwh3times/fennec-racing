### Changed

- The Insights migration rehearsal now restores a PostgreSQL backup into a new database,
  checks the data and schema against the original, and verifies that account and consent
  changes made after recovery survive rollback.
