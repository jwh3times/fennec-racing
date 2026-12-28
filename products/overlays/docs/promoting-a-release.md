# Promoting a release

Every release starts as a prerelease that nobody is offered. Promoting one approves the exact files
you tested, without rebuilding them. `fennec-promote` does the checking and signing. It never
builds, uploads or reaches the network. Build it from `products/overlays/` with
`cargo build --release --locked -p fennec-promote`, which makes `target/release/fennec-promote.exe`.

No real key or feed exists yet. Until the launch, use throwaway keys, as
`node packaging/check-promotion.mjs` does.

## The keys

| Key | Signs | Lasts | Where it is kept |
| --- | --- | --- | --- |
| Root | Which keys to believe | 365 days | Offline, in two places. Never on a PC that builds, or with the feed's host |
| Promotion | Approvals and each release's `release.json` | 90 days | With the maintainer. Never in CI |
| Online | That the approvals are still current | 7 days | With the job that republishes the feed, and nothing else |

- **Protect the files.** A private key isn't encrypted, so keep it on an encrypted drive or in the
  secret store. `make-key` refuses to write inside a Git checkout.
- **Keep a key's record with it.** `promotion.key.last` and `online.key.last` say what each key signed
  last, so that it refuses to go on from an old copy of the feed. The record isn't secret. If one is
  lost, the next command says how to make it again, after you check that this is your newest feed.
- **When something lapses,** installed copies keep working and stop updating until it is signed
  again. `fennec-promote check` prints all three dates.
- **When a key is stolen or lost,** follow
  [Recovering from a bad release](recovering-from-a-bad-release.md).

## Starting a feed

Once, for the feed's whole life. Do the root's steps on a PC that is offline.

1. Make the promotion and online keys where they will be used, and take only their `.pub` files to
   the offline PC:

   ```bash
   fennec-promote make-key promotion.key
   fennec-promote make-key online.key
   ```

2. On the offline PC, make the root key, copy it to a second drive, and sign the root with both
   drives connected. It refuses if the second copy is missing or different.

   ```bash
   fennec-promote make-key E:/root.key
   cp E:/root.key F:/root.key
   fennec-promote make-root --feed feed --root-key E:/root.key --backup F:/root.key \
     --promotion-key promotion.key.pub --online-key online.key.pub --reference release-key.txt
   ```

3. Store the two drives in different places. Take away `feed/`, `release-key.txt` and a copy of
   `feed/metadata/1.root.json` named `root.json`.
4. Publish `release-key.txt` in the places [Verifying a download](verifying-a-download.md) names.
   Commit `root.json` as `products/overlays/data/root.json`: `packaging/pack.mjs` ships it with the
   app. A build without it can't update itself, so it can't be promoted.

The root has to be [replaced](recovering-from-a-bad-release.md#replacing-the-root-or-a-key) within its
365 days, and before then if a key changes.

## Promoting

1. Download the prerelease's installer, ZIP, `.nupkg` and `SHA256SUMS.txt` into one folder, and test
   those files. On the PC you tested on, compare `Get-FileHash *` with `SHA256SUMS.txt`, then note the
   digest of `SHA256SUMS.txt` itself. It stands for all three files.

   Part of the test is `node packaging/check-update.mjs`, with the four files in
   `target/packaging/release/` of a checkout whose `VERSION` is the release's. It needs
   `update-rehearsal` from a release build, and the .NET SDK with `dotnet tool restore` run in
   `packaging/`. It won't start while Fennec Overlays is installed or iRacing runs. When it passes it
   leaves `UPDATE-CHECK.txt`, which has to stay with the files. `fennec-promote` doesn't check
   the [performance budget](ARCHITECTURE.md#performance-budget), which a release has to meet too.
2. Get the feed's current folder from the server. An old copy could bring back a withdrawn release,
   so the key refuses one.
3. Approve those files by that digest. Without `--approve` nothing is signed.

   ```bash
   fennec-promote promote 0.2.0 --release release --feed feed --root root.json \
     --key promotion.key --approve <the SHA-256 of SHA256SUMS.txt>
   ```

   It refuses unless:

   - the checksums match these three files and list no others;
   - `UPDATE-CHECK.txt` says that updating passed with these files;
   - the app in them reads the real feed and believes `root.json`, so that it can be updated later.
     A release approved before the root was replaced may still ship the root of its day, unless that
     root's key was [lost](recovering-from-a-bad-release.md#a-lost-root-key);
   - `root.json` is the feed's newest root;
   - the package's own manifest gives this product, version, channel, system and architecture;
   - the installer and the ZIP hold this same build;
   - the version is higher than every one ever approved, withdrawn ones included;
   - the feed is the one the key signed last, or newer;
   - from 1.0, `--publisher "<name>"` is given, and Windows says that name signed every program,
     with a timestamp. Before 1.0 it warns that the release is unsigned.

4. Attach the new `release.json`, `release.json.sig` and `INSTALL.md` to the release, and put
   `INSTALL.md`'s text in its notes.
5. Publish the feed, as below.
6. Keep both folders. After a theft yours is the only feed you can trust, and the release's folder
   lets you [offer it again](recovering-from-a-bad-release.md#signing-the-last-good-release-again).

If it stops part way, run the same command again. That also mends a damaged package in the feed.

## Publishing the feed

Where the online key is, with the feed's current folder:

```bash
fennec-promote publish --feed feed --root root.json --key online.key
```

It reads the result as an installed copy would, every package included, and changes nothing if one
would refuse it. Then copy the folder to the server in this order, so nobody sees a half-made feed:

1. `targets/`
2. `metadata/`, except `timestamp.json`
3. `metadata/timestamp.json`

Leave older files on the server: a copy may be reading them. Only after
[a theft](recovering-from-a-bad-release.md#a-stolen-key) delete what isn't yours. Only `targets/` and `metadata/` belong
there. The installer and the ZIP are the website's.

Publish again at least every 7 days, whether or not anything changed. Nothing does that by itself yet:
[#117](https://github.com/jwh3times/fennec-racing/issues/117) adds a job for it, which has to exist
before the first promotion and keep the key's record between runs.

`fennec-promote check --feed feed --root root.json` says what a feed's folder approves, and needs no
key.

## Withdrawing and renewing

Both start from the feed's current folder, as promoting does.

```bash
fennec-promote withdraw 0.2.0 --feed feed --root root.json --key promotion.key
fennec-promote renew --feed feed --root root.json --key promotion.key
```

Publish afterwards. Withdrawing stops further installs. It doesn't change a copy that already
updated, or take back a signed `release.json`, so take the downloads down as well.
[Recovering from a bad release](recovering-from-a-bad-release.md) has the rest. Promoting, withdrawing and renewing each let every
remaining approval last 90 days from then.
