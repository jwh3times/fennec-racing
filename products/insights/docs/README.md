# Fennec Insights documentation

This directory contains public, contributor-safe project documentation.

## Public docs

| File | Purpose |
| --- | --- |
| [features.md](features.md) | Product capabilities and user-facing workflows. |
| [roadmap.md](roadmap.md) | High-level project status and planned work. |
| [content-security-policy.md](content-security-policy.md) | Browser resource policy, asset audit, and Development API-reference exceptions. |
| [ingestion-deployment.md](ingestion-deployment.md) | Image deployment pause restoration, exact revision/image cleanup, verification and platform limits. |
| [research/iracing-terms-2026-09-30.md](research/iracing-terms-2026-09-30.md) | Dated research on iRacing's third-party terms and an audit of ApexRacers' Driver identity exposure. |
| [research/iracing-data-permissions-2026-10-01.md](research/iracing-data-permissions-2026-10-01.md) | Historical public-source review separating access, identity proof, disclosure consent and processing permission; its open questions record the 2026-10-01 planning frontier. |
| [DriverDisclosure.prototype.html](../web/src/features/racing/DriverDisclosure.prototype.html) | Historical 2026-10-01 synthetic disclosure exploration; open the standalone HTML locally. Its illustrative row model is superseded by the accepted architecture and is not deployed enforcement. |
| [research/seeder-mapped-preparation.md](research/seeder-mapped-preparation.md) | Mapped-only Demo preparation capability, preserved derivative/source fences and measured full-input seeding observations. |
| [research/seeder-tracking-cost.md](research/seeder-tracking-cost.md) | Measured Demo cache tracking cost, completed-graph release boundary, preserved pending-write semantics and original benchmark outcomes. |
| [research/percentile-history-readers.md](research/percentile-history-readers.md) | Discovered immutable history snapshots, coherent weekly analytics, current-source/catalog witnesses and controlled protected Personal dispatch; no Real activation or inherited catalog approval. |
| [research/percentile-history-refresh.md](research/percentile-history-refresh.md) | Shared authorized batch production, source/catalog commit checks, classified replacement/removal and measured PostgreSQL evidence; coherent reader and controlled Personal dispatch implementation is documented separately. |
| [research/percentile-history-storage.md](research/percentile-history-storage.md) | Forward-only legacy/classified storage separation, typed producer and fresh Demo seed classification, copy fences and synthetic migration/restore evidence; shared refresh is documented separately; coherent readers are documented separately. |
| [research/percentile-history-contracts.md](research/percentile-history-contracts.md) | Implemented canonical selection, owner snapshot and pure contribution contracts with focused synthetic evidence; storage cutover is documented separately; shared refresh is documented separately; coherent readers are documented separately. |
| [design/percentile-history-ownership.md](design/percentile-history-ownership.md) | Historical synthetic Percentile Rank history assessment and implementation alternatives; its five policies were subsequently accepted in ADR 0007; contracts and storage cutover exist, with shared refresh implemented and controlled coherent readers documented separately. |
| [design/driver-disclosure-ownership.md](design/driver-disclosure-ownership.md) | Accepted Driver authorization, publication, and copy-lifecycle architecture, with interfaces and implementation proof obligations; distinct from implemented behavior. |
| [design/driver-acceptance-and-rollout.md](design/driver-acceptance-and-rollout.md) | Accepted scenario/evidence matrix, implementation readiness, migration safeguards, and staged pilot/expansion gates; validation remains to be executed. |
| [design/driver-implementation-handoff.md](design/driver-implementation-handoff.md) | Bounded implementation slices, evidence prerequisites, and links to their authoritative work briefs. |
| [research/driver-publication-coordination-2026-10-02.md](research/driver-publication-coordination-2026-10-02.md) | Primary-source technical review of cross-instance withdrawal and HTTP response-dispatch coordination. |
| [research/driver-browser-validity.md](research/driver-browser-validity.md) | Bounded browser reads, own-User withdrawal, no-store behavior and reproducible built-SPA synthetic evidence. |
| [research/driver-migration-restore.md](research/driver-migration-restore.md) | Actual legacy binary/migration and physical snapshot restore rehearsals, database and role rename rollback, independent current enforcement/history, original clocks, useful recovery and production limits. |
| [research/driver-publication-drain-rehearsal.md](research/driver-publication-drain-rehearsal.md) | Executable two-process Kestrel/PostgreSQL transport rehearsal, failure outcomes, reproduction commands and limits of its synthetic evidence. |
| [research/driver-lifecycle-admission-spine.md](research/driver-lifecycle-admission-spine.md) | Implemented journal-first lifecycle, protected-writer admission, legacy route fences and forward-only schema boundary, with synthetic evidence and remaining integration limits. |
| [research/driver-copy-writer-inventory.md](research/driver-copy-writer-inventory.md) | Participating evidence writers, durable purpose/generation/source fences, historical collection and synthetic cleanup evidence, with controlled cutover and deployed retention limits. |
| [research/private-upload-lifecycle.md](research/private-upload-lifecycle.md) | Verified synthetic upload attribution, dormant recovery and User-wide deletion, typed source/derivative fences, protected owner HTTP evidence and remaining real/backup limits. |
| [research/whole-cohort-publication-candidates.md](research/whole-cohort-publication-candidates.md) | Versioned synthetic whole-cohort catalog candidate, fixed joint bands, audience/owner review variants and adversarial risk obligations; actual catalog admission and dispatch remain separate. |
| [research/driver-scoped-references.md](research/driver-scoped-references.md) | Controlled synthetic opaque reference discovery/detail/comparison/Follow, protected dispatch, retention fences and remaining rollout limits. |
| [research/driver-operating-admission.md](research/driver-operating-admission.md) | Controlled pilot/stage admission, shared operating budgets, safety recovery, participating API/background paths and unverified live prerequisites. |
| [research/independent-journal-adapter.md](research/independent-journal-adapter.md) | Production enforcement journal and publication history over write-once blob storage: record layout, the two record formats and their one-way switch, hashed names and encrypted payloads, uncertain writes, conservative fold, fail-closed reads, settings and emulator evidence. |
| [research/atomic-publication-reservations.md](research/atomic-publication-reservations.md) | Controlled composition reservations, independently reconciled disclosure history, protected dispatch and scoped verification evidence. |
| [research/driver-publication-safety-2026-10-02.md](research/driver-publication-safety-2026-10-02.md) | Primary-source review of coarsening, linkage, and repeated-release risks, with candidate publication algorithms. |
| [Integrated Driver privacy contract](research/driver-privacy-contract.md) | Synthetic required-check execution, complete matrix evidence, admitted catalog receipt and explicit live/deployed limits. |
| [CI duration investigation](research/ci-duration-investigation.md) | Comparable CI timings, local fixture/coverage probes, ranked optimization proposals and required evidence safeguards. |
| [Backend fixture cost investigation](research/backend-fixture-cost.md) | Matched full-suite Linux coverage timings, instrumented fixture phases, sampled resources and explicit attribution/provenance limits. |
| [Backend coverage shard prototype](research/backend-coverage-shard-prototype.md) | Rejected two-shard coverage feasibility findings, retained evidence and the coverage-preservation prerequisite; production CI remains unchanged. |
| [Backend coverage preservation](research/backend-coverage-merge-preservation.md) | Local full-suite preservation with one supported live collector, original cleanup failures and remaining hosted topology obligations; production CI remains unchanged. |
| [Shared live backend coverage experiment](research/backend-shared-collector-experiment.md) | Hosted matched-pair evaluation of two test processes inside one live collector, retained original outcomes and adoption limits; production CI remains unchanged. |
| [Shared-collector backend shard isolation](research/backend-shared-shard-isolation.md) | Audited PostgreSQL, process, artifact and temporary-resource boundaries, concrete cleanup ownership and hosted acceptance requirements. |
| [Async backend coverage drift](research/backend-async-coverage-drift.md) | Focused diagnosis of the rejected shared-collector coverage observations and separate follow-up cleanup provenance; no topology adoption. |
| [Shared delegate-cache attribution](research/backend-async-coverage-attribution.md) | Same-binary controls, compiler IL/PDB mapping and an independent reduction attributing current projection observations to a shared delegate cache; historical and adoption limits remain. |
| [CI duration tooling](research/ci-duration-tooling.md) | Official-source scheduling, coverage, artifact reuse and required-check aggregation constraints. |
| [../README.md](../README.md) | Local setup and common development commands. |
| [../../../CONTRIBUTING.md](../../../CONTRIBUTING.md) | Contribution workflow and quality gates. |
| [../../../SECURITY.md](../../../SECURITY.md) | Vulnerability reporting policy. |
| [../CHANGELOG.md](../CHANGELOG.md) | Public release notes. |
| [../GLOSSARY.md](../GLOSSARY.md) | Domain-language glossary — canonical terms (e.g. Series/Season, the Race Session/Split/Subsession hierarchy, User/Driver identity, Venue/Track, Race Lap/Uploaded Lap evidence, Percentile Rank/Top Share) shared across the product and its docs. |
| [adr/0007-percentile-history-is-scoped-by-evidence-selection.md](adr/0007-percentile-history-is-scoped-by-evidence-selection.md) | Accepted selection-scoped history, canonical selection, chronology, missing-evidence and transition policies; contracts and storage cutover exist, with shared refresh implemented and controlled coherent readers documented separately. |
| [adr/0008-stamp-changelog-on-tag.md](adr/0008-stamp-changelog-on-tag.md) | Changelog sections are stamped from per-branch `changelog.d/` fragments when `version.yml` tags each merge, instead of predicted at ship time. |
| [adr/0009-retired-upload-session-types-stay-in-policy-v1.md](adr/0009-retired-upload-session-types-stay-in-policy-v1.md) | Accepted decision (#193) to retire the Uploaded Lap types `TimeTrial` and `LoneQualify` in place rather than bump the selection policy to version 2: the decision keeps their enum numbers and their place in version 1's reviewed mask, and has writers stop producing them and new requests naming them refused. |
| [adr/0010-drivers-without-an-account-get-field-exclusion.md](adr/0010-drivers-without-an-account-get-field-exclusion.md) | Accepted decision (#593) that a Driver without an account can request a Field Exclusion: their Race Laps leave every Field while the retained official evidence stays; adding one needs no proof, lifting one needs a Verified Identity, and anonymisation or erasure were rejected in its place. |
| [adr/](adr/) | Architecture decision records — why a structural decision was made and what alternative was rejected, not just what shipped. |

## Working in the suite

See [product guidance](../AGENTS.md), [verification](agents/verification.md)
and [the suite workflow](../../../docs/agents/dev-flow.md). For acquisition,
mapped caches and synthetic seeding read [Demo acquisition evidence](research/demo-acquisition-provenance.md).
