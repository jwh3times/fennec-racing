# Rehearse a product import

[ADR 0001](adr/0001-one-monorepo-for-both-products.md) keeps source history in the
original repositories. [The pin file](../scripts/import-pins.json) selects one full
commit per product. These rehearsal pins do not freeze either repository.

Use Node 26 and Git with `check-attr --source` support. Use an access-controlled local
directory outside all checkouts for the rehearsal. The inventory includes every tracked
path, including material pending publication review. Keep snapshots, reports, custom
plans and logs out of commits, build contexts, uploads and public CI. Retain sensitive
evidence only in the approved private workspace.

## Create and compare

From a clean Fennec Racing checkout, set `$source` to the root of a local clone with
the pinned commit and no local Git attribute overrides. Choose `insights` for
apexracers or `overlays` for RaceEngineerOverlays. Set `$work` to an existing private
directory. Use fresh destinations for each run and a separate directory per product.

```powershell
$product = 'insights'
node scripts/import-snapshot.mjs create $product $source "$work/first"
node scripts/import-snapshot.mjs check $product $source "$work/first"
node scripts/import-snapshot.mjs create $product $source "$work/repeat"
Get-FileHash "$work/first/manifest.json", "$work/repeat/manifest.json"
```

Stop on any nonzero exit. Require matching manifest hashes. Each create performs its
own check. Check reconstructs expectations from the pin and compares the manifest,
actual bytes, Git index and effective attributes. A tree mismatch writes a separate
`drift-*.json` report beside the manifest. Keep failed output for diagnosis and start
in a new directory. Never adapt a failed snapshot.

- `manifest.json` records source path, SHA-256, mode, line endings, binary handling,
  text, EOL, diff, filter, encoding, ident and crlf attributes, destination and output digest.
  Binary classification uses the Git binary attribute or a NUL in the first 8,000 bytes.
  The check compares every included file with its expected bytes after any declared transformation.
- With empty rules, `tree/products/<product>/` contains raw committed bytes. A CRLF checkout rule can
  accompany an LF blob. No checkout filters, export rules or working-copy edits apply.
- `tree/.git` is an independent staging index and object store with no source commits
  or remotes. Use `git -C "$work/first/tree" ls-files --stage` privately to inspect
  modes. Windows uses the index for executable bits. Unix also checks the working file.
  Never copy this Git directory into Fennec Racing. Review excluded material and
  preserve the recorded modes when staging the approved product in its import ticket.

The importer accepts ordinary and executable blobs, UTF-8 paths and SHA-1 Git repositories.
Symlinks, submodules, unsafe paths and case collisions stop the rehearsal. Each Git
command has a 256 MiB output limit. Review the process before importing larger trees.

## Review exceptions

Start with empty rules and verify the untouched snapshot first. For a second pass,
make a private copy of the pin file and append its path as the final argument to
each `create`, `check` and `delta` command. In the product's `rules` array give each exception one exact source
`path`, its original `sha256` from the inventory and a specific `reason`.

| Field | Effect |
| --- | --- |
| `exclude: true` | Retains the inventory record with a null destination. Use alone. |
| `to` | Moves the file to a path relative to the product root. |
| `transform: "lf"` | Converts UTF-8 CRLF or CR to LF. Can accompany a move. |

A missing source, stale digest or changed checkout attributes blocks verification.
Review other adaptations separately after the baseline passes. Do not weaken the
manifest to accept unexplained changes.

## Reconcile later changes

Fetch the current source and compare its full commit with the rehearsal pin.

```powershell
git -C $source fetch origin main
if ($LASTEXITCODE) { throw 'Source fetch failed' }
$candidate = git -C $source rev-parse FETCH_HEAD
if ($LASTEXITCODE) { throw 'Could not resolve the fetched commit' }
node scripts/import-snapshot.mjs delta $product $source "$work/changes.json" $candidate
```

A different commit returns a failure even when its tree is identical. The new report
lists additions, deletions and changes with before and after metadata, including files
excluded by rules. A move appears as a deletion and addition. Review every change,
update the pin and re-evaluate any affected rules. Repeat delta with a fresh report
path, then create and check a fresh snapshot. Compare it with an independent repeat
before adapting the product or rerunning product builds. Keep prior evidence intact.
The final freeze and publication review require separate owner approvals.
