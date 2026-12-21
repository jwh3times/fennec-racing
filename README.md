# Fennec Racing

Sim-racing tools for iRacing, under one brand:

- **Fennec Overlays**: the overlay a driver runs on Windows while racing. Formerly Race Engineer
  Overlays, developed in [jwh3times/RaceEngineerOverlays](https://github.com/jwh3times/RaceEngineerOverlays).
- **Fennec Insights**: a web app comparing a driver's weekly lap times with the whole field's.
  Formerly ApexRacers, developed in [jwh3times/apexracers](https://github.com/jwh3times/apexracers).

The [Overlays snapshot](products/overlays/README.md) builds independently on Windows.
From the root, run `node scripts/product.mjs build overlays` to build the app and CLI,
then `node scripts/product.mjs test overlays` to run the workspace tests.
For the [Insights snapshot](products/insights/README.md), run
`npm ci` in `products/insights/web/`, then `node scripts/product.mjs build insights`
and `node scripts/product.mjs test insights` from the root. See the
[import record](products/insights/IMPORT.md) for test prerequisites.

Until the cutover, this private repository holds the [decision records](docs/adr/), the
[glossary map](GLOSSARY-MAP.md), [brand asset pipeline](assets/brand/README.md),
[local homepage preview](site/README.md), [snapshot import process](docs/import-snapshots.md)
and scripts for rehearsing how each product will be versioned
and released. Each product is still built, released and deployed from its own repository.

## Contributing

Start with the [contributor guide](CONTRIBUTING.md) for ownership, setup and
commands for either product or both. For help see [Support](SUPPORT.md),
[Security](SECURITY.md) and the [code of conduct](CODE_OF_CONDUCT.md).

Licensed [AGPL-3.0-only](LICENSE), like both products. Retain the
[third-party notices](THIRD_PARTY_NOTICES.md).
