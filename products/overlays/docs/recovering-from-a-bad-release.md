# Recovering from a bad release

What the maintainer does when a promoted release turns out to be unsafe, or a key is stolen or lost.
[Promoting a release](promoting-a-release.md) explains the keys, the feed and `fennec-promote`.
`node packaging/check-recovery.mjs` rehearses all of this on one PC with throwaway keys.

Installed copies keep working through every step here. At worst they stop updating for a while.

## A bad release

1. **Suspend the feed** if you need time to decide. Stop the job that publishes it, then take
   `metadata/timestamp.json` off the server, and out of any cache in front of it. Copies confirm an
   approval each time they start, so this stops every install, downloaded ones included. To resume,
   put the file back, or publish again if it has expired.
2. **Withdraw the version,** then publish and copy the feed to the server. That also ends a
   suspension.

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
   other. Every copy gets it, from whichever version it is on.

## Replacing the root or a key

Do this offline, with the feed's current folder and the root key. The root has to be replaced before
its 365 days are over, even if no key changes. `fennec-promote check` prints the date.

```bash
fennec-promote change-root --feed feed --root root.json --root-key E:/root.key
```

Add what changes:

- **The online key:** `--online-key new-online.key.pub`
- **The promotion key:** `--promotion-key new-promotion.key.pub --reference release-key.txt`
- **The root key:** `--new-root-key E:/new-root.key --backup F:/new-root.key`. The new root is signed
  with the old key too, which is why copies follow it.

Then:

1. Replace `root.json` with the file it names, such as `feed/metadata/2.root.json`, and commit it as
   `products/overlays/data/root.json`. Keep the old one until you have finished. New releases have to
   ship the new one.
2. If the promotion key changed, publish the new `release-key.txt` wherever
   [Verifying a download](verifying-a-download.md) says it is, and sign the approvals again:

   ```bash
   fennec-promote renew --feed feed --root root.json --key new-promotion.key \
     --previous-root old-root.json
   ```

3. Publish the feed with the online key now in use.

A new key has no record of what it signed last, so its first command refuses and prints the line to
save. Save it only once you know that your feed is the one on the server.

## A stolen key

Suspend the feed first. Replace the key as above, and every other key that was kept with it.

- **Online:** the thief can hide newer approvals or bring back an older set until it lapses, but can't
  approve anything.
- **Promotion:** the thief can approve anything, but copies only see it if the thief can also publish.
  Run `fennec-promote check` on what the server has, and withdraw what you didn't approve. Drivers who
  trust the old `release-key.txt` could be fooled by a download the thief signed, so say publicly that
  it was replaced.
- **Root:** the thief can name keys of their own. Replace every key, the root's too. A copy that has
  already followed the thief's root never comes back by itself. Its driver has to run the installer
  of a release that ships the new root, which then counts whatever the copy believed before.

Replacing the online key also undoes version numbers the thief ran up so that nothing newer would be
believed.

## A lost root key

If one of the two copies is left, copy it again, or replace the key as above. With both gone, nobody
can sign the next root, so start a new one that takes the old one's place:

```bash
fennec-promote make-root --feed feed --replaces root.json --root-key E:/new-root.key \
  --backup F:/new-root.key --promotion-key promotion.key.pub --online-key online.key.pub \
  --reference release-key.txt
```

It skips a version number on purpose, so that installed copies stay on the old root and don't stumble
over one they can't check. Never fill the gap.

1. Commit the new root as `products/overlays/data/root.json`, and promote a release that ships it.
   Copies on the old root update to it, and believe the new root from then on.
2. Do it well before the old root lapses. A copy that hasn't updated by then has to be reinstalled.
3. Keep the promotion and online keys until then. The old root can't name others, so replacing either
   cuts off every copy that still depends on it.
4. Downloads from before then never follow the new root, so they can't be offered again.

## Signing the last good release again

Its `release.json` is signed with the promotion key of its day. After that key has been replaced,
promote the same files again with the new key. This works only while the version is still approved,
and it changes none of the files drivers download.

```bash
fennec-promote promote 0.2.0 --release release --feed feed --root root.json \
  --key new-promotion.key --approve <the SHA-256 of SHA256SUMS.txt>
```

Attach the new `release.json`, `release.json.sig` and `INSTALL.md` to the release, then publish the
feed.

It ships the root of its day, and gets from that to the newest one through the feed. That is safe
unless the root key was stolen: until then a new install believes the old key. In that case promote a
new version instead.
