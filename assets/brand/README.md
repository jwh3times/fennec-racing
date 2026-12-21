# Fennec Racing brand assets

Use Identity 2.0 B2 Pursuit, the revised dark-tile edition. [The manifest](kit.json)
pins the SHA-256 from [decision #8](https://github.com/jwh3times/fennec-racing/issues/8)
and the hash of each of the 135 files in the bundle. Treat a change to these hashes
as a new kit review. Never refresh them to make a failed check pass.

The manifest's `consumers` list selects [pull request checks](../../CONTRIBUTING.md#pull-request-checks)
for brand changes. Include each job that uses the kit (`site`, `insights` or
`overlays`). An empty list or unknown job fails the check.

## Build and verify

Keep the original ZIP and both working directories outside the checkout. In PowerShell
from the repository root, set `FENNEC_BRAND_KIT` to the full path of the approved ZIP.
Use Node 26 and Windows system tar (or unzip on macOS and Linux).

```powershell
$work = Join-Path $env:TEMP ([guid]::NewGuid().ToString())
New-Item -ItemType Directory -Path $work
node scripts/brand.mjs --import "$env:FENNEC_BRAND_KIT" "$work/source"
node scripts/brand.mjs --build "$work/source" "$work/bundle"
node scripts/brand.mjs --check "$work/bundle"
node --test assets/brand/verify.mjs
```

Import checks the archive before extraction, verifies the selected files and writes
131 inputs. Build copies only those inputs, packs three Windows ICOs from the PNG cuts
and renders `tokens.css` from `tokens.json`. Both commands require a new destination.
Check compares a complete bundle to the manifest without needing the ZIP. It exits
nonzero for changed, extra or missing files. The final test builds twice in temporary
storage, compares every byte and deliberately corrupts copies to exercise the checks.

## What to consume

- Use `Pursuit.svg` and the outlined signatures in `identity/` for the suite. Use
  `icons/master/`, cyan `icons/insights/` and lime `icons/overlays/` for the matching
  apps and site. Keep the dark tile. Use the 16 and 20 pixel cuts for small icons.
  Each `favicon.ico` contains 11 sizes from 16 to 256 pixels.
- Use `tokens.json` for native colors and `tokens.css` for web themes. Keep the UI
  glyphs in `ui/` distinct from the app icons.
- Ship each WOFF2 with its adjacent unmodified `OFL.txt` copyright and license notice.
  Barlow Condensed, DM Mono and Inter retain the [SIL Open Font License 1.1](https://openfontlicense.org/open-font-license-official-text/).
  System fonts such as Bahnschrift and Segoe UI are local references only.

## Redistribution review

The supplied kit has font licenses but no explicit redistribution grant for the custom
artwork. Keep the master, signatures, tiles, UI glyphs and tokens out of Git and public
builds until the owner confirms rights and terms for both public source and product use.
Passing the hash check establishes provenance only. Keep the guide, campaign material,
private working files and original archive separate even after clearance.
