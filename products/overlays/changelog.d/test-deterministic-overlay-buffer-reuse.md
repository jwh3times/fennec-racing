### Fixed

- The Overlays test for session buffer reuse now controls when the parser takes a revision.
  This prevents intermittent allocation failures caused by thread scheduling.
