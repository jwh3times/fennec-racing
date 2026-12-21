# Fennec Racing homepage preview

This adapts the [existing static Worker](https://github.com/jwh3times/RaceEngineerOverlays/tree/f048dee/site)
for the suite. It keeps the public asset directory, preview configuration, security
headers and installation fragments. No routes or domains are attached here.

## Run locally

Use Node 26, Windows system tar or Unix unzip, and the approved external ZIP described
in the [brand guide](../assets/brand/README.md). Set `FENNEC_BRAND_KIT` to its absolute
path. From the repository root, run the following commands.

```sh
node site/build.mjs
npx wrangler@4.176.0 dev --local --config site/wrangler.jsonc
```

Open the loopback address Wrangler prints. Build requires a fresh `site/public`
directory and refuses to write over an existing one. Move the previous generated
directory outside the checkout before rebuilding. Edit the source files in `site/`.

The build verifies the entire ZIP before extraction. It selects the dark signature,
favicon, tokens, web fonts and notices, plus the chase plate and two synthetic examples.
Keep the generated directory local. Artwork and media redistribution must be cleared
before publishing. The preview sends `noindex` and has no release API or scripts.

## Check the preview

1. At 320, 375, 768, 1024 and 1440 CSS pixels, check that both choices fit, the
   headline stays legible against the photo and neither product requires horizontal
   scrolling. Check focus outlines and the high contrast view.
2. Disable JavaScript. Tab from the skip link through navigation and both actions.
   Press Enter to reach the static example at `/insights` and the Windows guidance
   at `/download`. Interactive comparison and verified downloads follow in
   [#58](https://github.com/jwh3times/fennec-racing/issues/58) and
   [#59](https://github.com/jwh3times/fennec-racing/issues/59).
3. Open `/#install`, `/#install-title`, `/#download`, `/#checksums` and
   `/download#checksums`. Confirm each target is visible. Check image alternatives
   convey the example lap and the gap ahead without relying on color.
4. Run an accessibility scan. Check contrast over the photograph separately.
   Confirm the CSS, media and fonts load locally, `/wrangler.jsonc` returns 404 and
   no requests go to live services.
