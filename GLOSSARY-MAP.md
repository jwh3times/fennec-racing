# Glossary Map

Fennec Racing has two products, each with its own language. Until the cutover, each glossary lives
in its product's own repository; afterwards, at `products/overlays/GLOSSARY.md` and
`products/insights/GLOSSARY.md`.

## Contexts

- [Fennec Overlays](https://github.com/jwh3times/RaceEngineerOverlays/blob/main/GLOSSARY.md): the
  overlay a driver runs on Windows while racing, its widgets, layouts and themes, and the sims it
  reads from
- [Fennec Insights](https://github.com/jwh3times/apexracers/blob/main/CONTEXT.md): the web app
  comparing a driver's weekly lap times with the whole field's, its Users, Drivers and their
  consent

## Relationships

- **Overlays ↔ Insights**: none in code. The products share no data, sign-in or runtime
  ([ADR 0001](docs/adr/0001-one-monorepo-for-both-products.md)). A later link would go through one
  Fennec Racing account, which Overlays never requires
  ([ADR 0002](docs/adr/0002-overlays-never-requires-an-account.md)).
- **Driver means different things.** In Overlays, the Driver is the person racing with the overlay,
  and everyone else on track is another driver. In Insights, a Driver is anyone with an iRacing
  racing identity, and someone holding an account is a User. Say which product's sense you mean.
