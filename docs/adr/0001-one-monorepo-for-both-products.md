# Both products live in one new repository, without their git history

Fennec Overlays (formerly Race Engineer Overlays) and Fennec Insights (formerly ApexRacers) move
into this repository, `jwh3times/fennec-racing`, as `products/overlays/` and
`products/insights/`, with the landing site, the brand kit and the shared docs at the root. They
share the brand, the vocabulary, the site and the way work is done. They don't share code or a
runtime: each keeps its own toolchain, dependency graph, CI, release and deployment.

The move carries each product's documentation (its docs, ADRs with their numbers, glossary,
changelog content) and the agents' memory, but not its git history. Commits, tags, releases and
pull requests stay in the two old repositories, which are archived read-only once the move has
proven itself, and whose release downloads keep working. Open issues move by `gh issue transfer`.
Each product restarts at v0.1.0, with its own tags (`overlays/vX.Y.Z` and `insights/vX.Y.Z`) and
its own changelog.

## Considered options

- **Rename both repositories in place under the brand**, joined by one board and a shared site.
  Least work, and nothing to move, but two of everything stays: two agent setups, two brand kits,
  two sets of docs and two places to look. The maintainer wants one repository.
- **Grow one of the old repositories into the monorepo.** ApexRacers' repository has the larger
  history (about 1,500 commits and 555 pull requests) and its Azure environments, which would stay
  in place. But it would bring one product's history and tags into a repository shared by both,
  while the other product's stayed behind.
- **Import both histories** with move-only commits and merges, keeping the old tags under a
  `legacy/` prefix. That keeps blame across the move, at the cost of a long rehearsal, an export
  mapping of every ref, and a repository carrying two unrelated pasts. The old repositories already
  keep that history.

## Consequences

- The shared release scripts in `jwh3times/skills` (`stamp-changelog`, `next-version`,
  `check-changelog`) assume one product and one version file. They gain multi-product support
  upstream before the cutover.
- Overlays' installer and update feed ship only from this repository. An updater moves only to a
  higher version, so one that shipped from the old repository at `0.1.x` would never see the
  restart.
- Every integration is set up again here: the Azure federated credential (its subject names the
  repository), the `production` environment and its secrets, the release App, the rulesets, CodeQL,
  Dependabot and Cloudflare's Workers Builds. The custom domains on the site's Worker stay attached
  through the reconnect.
