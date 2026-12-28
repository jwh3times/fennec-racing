# Recovering from a bad release

What the maintainer does when a promoted release turns out to be unsafe, or a key is stolen or lost.
[Promoting a release](promoting-a-release.md) explains the keys, the feed and `fennec-promote`.
`node packaging/check-recovery.mjs` rehearses most of this on one PC with throwaway keys. The tests of
`fennec-promote` and `crates/update` cover the thefts.

Installed copies keep working through every step here. At worst they stop updating for a while.

## A bad release

1. **Suspend the feed** if you need time to decide. Stop the job that publishes it, then take
   `metadata/timestamp.json` off the server, and out of any cache in front of it. Copies confirm an
   approval each time they start, so this stops every install, downloaded ones included. To resume,
   put the file back, or publish again if it has expired. Then start the job again.
2. **Withdraw the version,** then publish and copy the feed to the server. That also ends a
   suspension, so start the job again if you stopped it.

   ```bash
   fennec-promote withdraw 0.3.0 --feed feed --root root.json --key promotion.key
   ```

   Copies that only downloaded it delete it. Copies that installed it stay on it, because nothing
   ever installs a lower version by itself.
3. **Offer the last good version again.** Take the bad version's downloads down and point the website
   back at the last good release. Its `release.json` is still signed and its files haven't changed.
   If the promotion key has been replaced since, [sign it again](#signing-the-last-good-release-again).
4. **Tell drivers** how to go back by hand: the README's
   [going back to an older version](../README.md#going-back-to-an-older-version).
5. **Promote a fixed version with a higher number** than the bad one. `fennec-promote` refuses any
   other. Every copy that checks for updates gets it, from whichever version it is on.

## Replacing the root or a key

The root has to be replaced before its 365 days are over, even if no key changes.
`fennec-promote check` prints the date. After a theft, read [A stolen key](#a-stolen-key) first: it
changes which feed you start from.

Do this offline, with the feed's current folder and the root key. Make any new key with `make-key`
first, as in [Starting a feed](promoting-a-release.md#starting-a-feed). A new root key has to be on
two drives before it can be used.

```bash
fennec-promote change-root --feed feed --root root.json --root-key E:/root.key
```

Add what changes:

- **The online key:** `--online-key new-online.key.pub`
- **The promotion key:** `--promotion-key new-promotion.key.pub --reference release-key.txt`
- **The root key:** `--new-root-key E:/new-root.key --backup F:/new-root.key`. The new root is signed
  with the old key too, which is why copies follow it.

Then:

1. Keep the old `root.json` as `old-root.json`. Replace it with the file the command names, such as
   `feed/metadata/2.root.json`, and commit that as `products/overlays/data/root.json`. New releases
   have to ship it.
2. If the promotion key changed, publish the new `release-key.txt` wherever
   [Verifying a download](verifying-a-download.md) says it is, with the fingerprint `change-root`
   printed, and have the new key sign what is approved:

   ```bash
   fennec-promote renew --feed feed --root root.json --key new-promotion.key \
     --previous-root old-root.json
   ```

   It signs nothing yet. It lists the approved packages and the highest version ever approved, and
   prints the digest to approve them by. That digest is also in the old key's `promotion.key.last`.
   If it differs, somebody else has used the key, or this isn't your newest feed. If it is right, run
   the command again with `--approve <digest>`.
3. Publish the feed with the online key now in use. A new online key has no record of what it signed
   last, so the first time it refuses and prints the line to save beside the key, as
   `new-online.key.last`. Save it only if this is your newest feed and nobody else can have changed it.

If `renew` stopped part way, run it again. If it then says that the new key's record is missing, the
approvals are signed, and the line it prints is the record to save.

## A stolen key

Assume that the thief has changed the feed on the server.

1. **Suspend the feed,** and stop the job that publishes it.
2. **Start from your own copy of the feed,** the folder you last promoted or withdrew from, never the
   server's. If you have none, download the server's and delete every `metadata/<number>.root.json`
   above the root in `data/root.json`. The next steps show whether the rest is yours.
3. **Replace the keys** as above, all in one `change-root`, but publish only in step 5:
   - The promotion or the online key was stolen: replace both. The new online key is what lets copies
     take your feed again, though the thief may have published higher version numbers.
   - The root key was stolen: replace all three.
4. **Read what `renew` lists** before you approve it. Every digest has to be in the `SHA256SUMS.txt` of
   a release you promoted, no withdrawn version may be there, and the highest version has to be yours.
   If the list is wrong, this isn't your newest feed. Find that, rather than withdrawing what the
   thief added: a version number they ran up can't be taken back.
5. **Delete every file on the server** in `metadata/` and `targets/` that isn't in your folder, then
   publish, and start the job again with the new online key. A root the thief left there stops every
   copy that reaches it, new installs included.

What the thief could do, and who else has to act:

- **Online:** hide newer approvals, or bring back an older set until it lapses. They can't approve
  anything.
- **Promotion:** approve anything, though copies only see it if the thief can also publish. Drivers who
  trust the old `release-key.txt` could be fooled by a download the thief signed, so say publicly that
  it was replaced.
- **Root:** name keys of their own. A copy that has already followed the thief's root never comes back
  by itself. Its driver has to run the installer of a release that ships your new root. From then on
  the copy believes that root, whatever it believed before.

## A lost root key

If one of the two copies is left, copy it again, or replace the key as above. With both gone, nobody
can sign the next root, so start a new one that takes the old one's place. Make the new root key with
`make-key` and copy it to the second drive first.

```bash
fennec-promote make-root --feed feed --replaces root.json --root-key E:/new-root.key \
  --backup F:/new-root.key --promotion-key promotion.key.pub --online-key online.key.pub \
  --reference release-key.txt
```

It skips a version number on purpose, so that installed copies stay on the old root and don't stumble
over one they can't check. Never fill the gap.

1. Replace your `root.json` with the new root, the highest-numbered `<number>.root.json` in
   `feed/metadata/`. Commit that as `products/overlays/data/root.json`, and promote a release that ships
   it. Copies on the old root update to it, and believe the new root from then on.
2. Do it well before the old root lapses. A copy that hasn't updated by then has to be reinstalled.
3. Keep the promotion and online keys until then. The old root can't name others, so replacing either
   cuts off every copy that still depends on it.
4. Downloads from before then never follow the new root, so they can't be offered again.

## Signing the last good release again

Its `release.json` is signed with the promotion key of its day. After that key has been replaced,
promote the same files again with the new key. This works only while the version is still approved,
and it changes none of the files drivers download.

Use the folder it was promoted from. If you only have the downloads, `UPDATE-CHECK.txt` is missing:
run `check-update.mjs` on them again, as in [Promoting](promoting-a-release.md#promoting). From 1.0
add `--publisher`, as then.

```bash
fennec-promote promote 0.2.0 --release release --feed feed --root root.json \
  --key new-promotion.key --approve <the SHA-256 of SHA256SUMS.txt>
```

Attach the new `release.json`, `release.json.sig` and `INSTALL.md` to the release, then publish the
feed.

It ships the root of its day, and gets from that to the newest one through the feed. That is safe
unless the root key was stolen: until then a new install believes the old key. In that case promote a
new version instead.
