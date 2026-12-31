# Fennec Racing homepage preview

This adapts the [existing static Worker](https://github.com/jwh3times/RaceEngineerOverlays/tree/f048dee/site)
for the suite. It keeps the public asset directory, preview configuration, security
headers and installation fragments. No routes or domains are attached here.

## Check without the ZIP

From the repository root, run `node site/build.mjs --check` with Node 26 to
repeat the [pull request check](../CONTRIBUTING.md#pull-request-checks).
It renders pages in memory, checks local links and fragments, reads `_headers`
and checks declared brand assets against the manifest. It leaves `site/public/`
untouched. Use the full preview below to verify the media and layout.

## Run locally

Use Node 26, Windows system tar or Unix unzip, and the approved external ZIP described
in the [brand guide](../assets/brand/README.md). Set `FENNEC_BRAND_KIT` to its absolute
path. From the repository root, run the following commands.

```sh
node site/build.mjs
npx wrangler@4.176.0 dev --local --config site/wrangler.jsonc
```

Open the loopback address Wrangler prints. The build creates `site/public/` and
refuses to write over an existing directory. Move the previous generated directory
outside the checkout before rebuilding. Edit `site/layout.html` for shared navigation
and the footer. The other HTML files in `site/` supply each page's main content.

The build verifies the entire ZIP before extraction. It selects the dark signature,
favicon, tokens, web fonts and notices, the chase plate and two synthetic examples.
Keep the generated directory local. Artwork and media redistribution must be cleared
before publishing. The preview sends `noindex` and has no release API or scripts.

## Preview a promoted release

The default preview shows the installation guide without offering a release.
For a local rehearsal, use the [isolated publication checkout](../docs/agents/releases.md#isolated-publication)
and throwaway keys. Keep the last working preview available while checking the candidate.

1. Select the exact promoted Overlays tag with the `downloads` command in that guide.
2. Set `FENNEC_RELEASE_KEY` to the absolute path of the same independently obtained
   public `release-key.txt`. Run `node site/build.mjs --check`, then build as above.
   Both commands recheck the signature and all three files with the selected tag.
   They need Git and OpenSSH with `ssh-keygen -Y verify`.
3. Inspect the two temporary redirects in `site/public/_redirects` used by
   `/overlays`. Each should point to the matching direct link in `/download`.
   Check the generated SHA-256 list against the signed description. Keep the HTML,
   redirects, signed files, key and checksums together as one build. The local
   checks cannot confirm availability on GitHub. Don't follow synthetic URLs.
4. To roll back, select the earlier approved tag and repeat both checks and the build.
   After a key change, use the [newly signed description](../products/overlays/docs/recovering-from-a-bad-release.md#signing-the-last-good-release-again)
   and current public key. Retain the original installer, ZIP and package.
   If selection or building fails, keep serving the last good build. The update
   feed has its own recovery procedure.

## Rehearse a site release and rollback

Keep production publishers disabled in the rehearsal. Use a disposable checkout,
the approved kit and the signed selection above. Run the two commands below
from the root with the same independent key.

```sh
node site/build.mjs --candidate --check
node site/build.mjs --candidate
```

The second command creates `site/candidate/` and fails if it already exists.
Move each completed candidate outside the checkout before rebuilding. Keep
these indexable builds local, separate from the `site/public/` preview
Wrangler serves. The six public pages have HTTPS canonical links. The 404
keeps its noindex directive and has no canonical URL. The preview also sends
noindex in HTTP headers. Allow crawlers to read that directive. Never submit
a preview URL to a search engine.

1. Record the last working site revision, Worker version, domain bindings,
   release tag and verified file hashes privately. Retain the entire build.
   Keep the independent key reference and approval history outside the output.
2. Change only the site revision and rebuild with the same signed release.
   Compare both download locations and proof files. Restore the prior site
   revision and rebuild with the same selection. Check the previous content
   returns. To roll back downloads independently, keep the new site revision,
   select the earlier signed release and rebuild. Compare the redirects,
   direct links and checksums together. Never repoint the desktop update feed.
3. Run `node --test scripts/ci.test.mjs scripts/release-isolation.test.mjs`.
   The fixtures exercise path selection, failed verification and signed
   rollback. They cannot verify a hosted build trigger.

## Check an isolated Workers Builds project

Before uploading assets, confirm redistribution rights and restrict preview
access. Use a separate Worker without live routes, domains, production tokens
or a production deploy command. Confirm the preview name matches the isolated
project. Keep the existing Worker and its domain attachments in place.

- Use the repository root, Node 26 and `node site/build.mjs --require-downloads`.
  This keeps preview noindex protections and requires a signed selection. Supply verified
  inputs through the isolated build environment. Stop if any required input is
  missing. Do not include the private companion or archive in published assets.
- Include `site/**`, `assets/brand/**`, `scripts/brand.mjs`,
  `scripts/rehearsal.mjs` and `products/overlays/packaging/packages.mjs` in
  watch paths. Exclude Markdown. Confirm a site edit starts a preview and a
  docs-only or unrelated product edit does not. Check actual build history.
- Exercise the previous and candidate revisions on the isolated Worker.
  Verify the rollback using HTTP, then compare live domain bindings and
  deployment IDs with the baseline. Record evidence privately.
- Verify valid TLS for the apex and www hostnames. Rehearse a host redirect
  at the zone level from www to the HTTPS apex. Preserve public paths and
  query strings. Check for a single hop and avoid forwarding account tokens.
  [Static asset redirects](https://developers.cloudflare.com/workers/static-assets/redirects/)
  cannot implement a domain-level redirect.
- Fetch `/robots.txt`, `/sitemap.xml`, the favicon and the Open Graph chase photo.
  Keep all campaign exports offline and separate from site output. Check the
  suite card at 1280 × 640 and the Overlays card at 1200 × 630 in the kit.
  Inspect the square and story cuts in the kit at 1080 × 1080 and 1080 × 1920.
  Check that logos, headings and example data remain visible at placement size.
  Verify ownership and retained verification records in the webmaster dashboards.
  Only after publication, confirm the canonical pages are indexable, submit
  the apex sitemap and inspect the selected canonical URLs.

## Check the preview

1. At 320, 375, 768, 1024 and 1440 CSS pixels, check that both choices fit, the
   headline stays legible against the photo and neither product requires horizontal
   scrolling. Check focus outlines and the high contrast view.
2. Disable JavaScript. Tab from the skip link through navigation and both actions.
   Press Enter to reach the lap comparison at `/insights` and the Windows guidance
   at `/download`. Check Relative at `/overlays`. With a selected release, check
   keyboard focus and both download destinations on each page at every width.
3. On `/insights`, tab to the selected lap and use the arrow keys to try all three
   times. From fastest to slowest, the chart marker should move right and the
   result should show 92, 68 and 30 of 100 drivers beaten, respectively.
   Tab to the sign-in link without opening the live dashboard.
4. Open `/#install`, `/#install-title`, `/#download`, `/#checksums` and
   `/download#checksums`. Confirm each target is visible. Check image alternatives
   convey the example lap and the gap ahead without relying on color.
5. Run an accessibility scan. Check contrast over the photograph separately.
   Confirm the CSS, media and fonts load locally, `/wrangler.jsonc` returns 404 and
   no requests go to live services.
6. Follow both product help links and every question at `/support#faq`.
   Check an unknown nested URL returns HTTP 404 with working links to migration,
   the FAQ and private help. Inspect mail destinations without sending messages.

## Support launch checks

The maintainer owns all escalations. Repeat the following checks before
publication. Record results and dates privately.

- At fennecracing.com, test inbound delivery and replies for support (setup and
  accounts), privacy (consent and deletion), security (vulnerabilities) and
  conduct (community reports). Use synthetic messages and verify only the
  intended recipient receives each. Confirm automated mail from noreply reaches
  a test inbox and directs questions to support.
- Send separate synthetic tests through each legacy address. Verify forwarding
  to the corresponding monitored inbox, check for duplicates and loops, and
  confirm the maintainer monitors delivery failures after the switch.
- Verify access as a reporter to both product choices in both issue forms and
  to GitHub’s private vulnerability reporting form. Keep the private email
  fallback in [Security](../SECURITY.md). Never submit test reports publicly.
- When the suite is public, verify its private vulnerability form as a reporter
  before linking it. Keep email as a fallback. Check that the directory and
  [support policy](../SUPPORT.md) agree with the security and conduct contacts.
