# Fennec Insights icons

The standard build and Linux visual baselines use an original cyan F on a dark tile.
The `insights/` directory provides browser icons at 16 and 32 pixels, the Apple
touch icon at 180 pixels and installed app icons at 192 and 512 pixels.

## Local kit preview

Set `FENNEC_BRAND_KIT` to the approved external ZIP. From the web directory run
`npm run build`, then `node preview-brand.mjs` and `npm run preview`.
The preview script verifies the archive digest before copying only the five
Insights cuts into `dist/insights/`. Rebuilding resets the icons.

Keep this preview local while redistribution clearance is pending. Do not publish
its output or use it to refresh the visual baselines.
