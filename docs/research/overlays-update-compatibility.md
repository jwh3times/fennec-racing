# Can Fennec Overlays authorize a Velopack update with TUF?

**Conditionally yes for full packages.** Overlays can authorize a download and repeat the
decision on restart. Velopack 1.2.161 passes a file path to a separate updater. The APIs
alone cannot establish that it opens the same bytes Overlays approved. Treat that handoff
as a release gate. This is a source review only, with no implementation or signing.

## Proposed integration

1. Use the Rust client [tough 0.24.1, released 8 December 2026](https://github.com/awslabs/tough/releases/tag/tough-v0.24.1).
   Ship a trusted root, configure a persistent [RepositoryLoader datastore](https://docs.rs/tough/0.24.1/tough/struct.RepositoryLoader.html)
   across upgrades and retain safe expiration checks. Publish the channel feed and final
   full `.nupkg` as TUF targets. Require the expected package ID, channel, Windows
   architecture, newer version, exact filename, byte length and SHA-256 to agree with
   authenticated metadata. Reject missing or ambiguous matches.
2. Finish both asynchronous [read_target streams](https://docs.rs/tough/0.24.1/tough/struct.Repository.html#method.read_target)
   successfully in private staging before using their contents. Digest failure can arrive
   at the end. Give [UpdateManager::new](https://docs.rs/velopack/1.2.161/velopack/struct.UpdateManager.html#method.new)
   a synchronous [UpdateSource](https://github.com/velopack/velopack/blob/1.2.161/src/lib-rust/src/sources/mod.rs#L23-L32)
   that returns only the approved full entry from `get_release_feed` and checks the
   staged copy at the requested destination before `download_release_entry` succeeds.
3. [download_updates](https://github.com/velopack/velopack/blob/1.2.161/src/lib-rust/src/manager.rs#L405-L477)
   skips existing destinations and can extract Windows Update.exe before returning.
   Validate cached files independently. Exclude delta entries entirely. The
   [strategy and patch path](https://github.com/velopack/velopack/blob/1.2.161/src/lib-rust/src/manager.rs#L352-L535)
   can reconstruct a package locally or fall back to full. Delta checks alone cannot
   establish byte identity with the signed full target. Reconsider only with authorized
   inputs and a check of the reconstructed full bytes before extraction.
4. Set [set_auto_apply_on_startup(false)](https://docs.rs/velopack/1.2.161/velopack/struct.VelopackApp.html#method.set_auto_apply_on_startup)
   before the first `run`. Otherwise [startup](https://github.com/velopack/velopack/blob/1.2.161/src/lib-rust/src/app.rs#L162-L194)
   can apply a local package automatically. Treat `get_update_pending_restart` as discovery.
   On every apply, including after a cold start, refresh trust and recheck the exact local
   package against the authorized target. Defer if refresh fails. Pass only that asset to
   [apply_updates_and_restart](https://github.com/velopack/velopack/blob/1.2.161/src/lib-rust/src/manager.rs#L563-L670).

## Windows rehearsal still required

- Trace a packaged upgrade through immediate restart and a deferred launch after interruption.
  Confirm the authorized length and digest match at staging, updater extraction and
  [installer consumption](https://github.com/velopack/velopack/blob/1.2.161/src/bins/src/commands/apply.rs#L24-L53).
  Demonstrate how the package stays unchanged across process exit until the updater opens it.
  If that cannot be guaranteed, require verification inside the installer before use.
- Confirm a stale or mismatched cache, missing target, expired or rolled-back metadata,
  offline restart and partial download leave the installed version usable without applying.
  Verify persisted trust survives restart and a subsequent valid full update succeeds.
