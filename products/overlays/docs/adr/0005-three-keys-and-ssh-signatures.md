# Promotion uses three keys, and signs downloads for `ssh-keygen`

An offline root key, the maintainer's promotion key and an online key each sign one thing in the
update feed. The promotion key also signs a description of each release's downloads, in the format
OpenSSH's `ssh-keygen -Y verify` reads. Decided on 2026-12-26 for
[#47](https://github.com/jwh3times/fennec-racing/issues/47).

- **Three keys.** The feed has to be signed again every few days so that a stale copy stops being
  believed, and only an unattended job will do that reliably. Its key therefore can't be one that
  approves releases. The root key replaces the others if they are lost, so it stays offline, in two
  places.
- **7, 90 and 365 days** for freshness, approvals and the root. Shorter times limit how long a stolen
  key or a stale feed is believed, and cost upkeep.
- **The promotion and online keys each keep a record** of what they signed last. An installed copy
  accepts metadata of a version it has seen, so a key that went on from an old copy of the feed could
  bring a withdrawn release back. The approvals also carry the highest version ever approved, and
  nothing at or below it is approved again.
- **One digest approves a release:** that of `SHA256SUMS.txt`. The package's own would leave the
  installer unnamed, and before 1.0 nothing else would notice a changed one.

## Considered options for the downloads

An installed copy trusts the feed through the root it ships with. Someone installing for the first
time has nothing yet, so they need a tool and a key from somewhere else.

- **`ssh-keygen`, chosen.** It comes with Windows 10 and 11, so there is nothing else to download and
  trust first.
- **minisign, cosign or GnuPG.** Each is made for this, but the driver would have to install it first,
  and check that download too.
- **A command in our own program.** The program is what is being checked.
- **Checksums only.** Whoever replaces the download can replace the checksums beside it.

## Consequences

- **The promotion key has two uses.** What `ssh-keygen` checks starts with a marker the feed's metadata
  can't start with, so a signature for one is never good for the other. Replacing the key means
  publishing a new `release-key.txt` as well as a new root.
- **A signed download doesn't expire.** Withdrawing a release stops updates to it, but its
  `release.json` stays valid. The website stops offering it instead.
- **The checks need Windows.** `fennec-promote` asks Windows who signed the programs.
