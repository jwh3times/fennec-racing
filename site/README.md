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
favicon, tokens, web fonts and notices, plus the chase plate and two synthetic examples.
Keep the generated directory local. Artwork and media redistribution must be cleared
before publishing. The preview sends `noindex` and has no release API or scripts.

## Check the preview

1. At 320, 375, 768, 1024 and 1440 CSS pixels, check that both choices fit, the
   headline stays legible against the photo and neither product requires horizontal
   scrolling. Check focus outlines and the high contrast view.
2. Disable JavaScript. Tab from the skip link through navigation and both actions.
   Press Enter to reach the lap comparison at `/insights` and the Windows guidance
   at `/download`. The preview serves no installer or portable ZIP.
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
