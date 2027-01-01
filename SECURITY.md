# Reporting a security issue

Use GitHub’s **Security → Report a vulnerability** on the affected repository
when available. During migration, the [Insights](https://github.com/jwh3times/apexracers/security)
and [Overlays](https://github.com/jwh3times/RaceEngineerOverlays/security) repositories
still publish their products. For the suite, or if the private form is unavailable,
email <security@fennecracing.com>.

Keep details out of public issues, discussions, commits and pull requests. Include
the affected product, version, impact and minimal steps using synthetic data.
Never send passwords, tokens, personal records or telemetry. Report exposed
credentials without using them or quoting their values.

## Scope and response

The maintainer handles reports for current main and the current released or
deployed versions. There is no commitment to backport fixes to older builds.
Include demonstrable impacts on the site, delivery tooling, updates, widgets,
clients, APIs, authentication, ingestion, uploads, storage or deployment. Report
issues confined to iRacing or another supplier directly to that supplier.

Expect acknowledgement within three business days, initial assessment within
seven business days and updates during remediation. We aim to ship a fix within
90 days. Coordinate disclosure with the maintainer and say whether you want
credit or anonymity. Follow up privately if a response is late.

## Safe handling

Work locally on accounts and data you control. Never test against production,
other people's accounts or third-party systems. Stop and report unexpected
access to personal data immediately. Avoid disruption, social engineering and
automated traffic against public services. Keep findings confidential until
remediation and agreed disclosure. We consider good-faith research that follows
this policy authorized and will not pursue or support legal action for it.

Treat shared memory, session text, telemetry files and uploads as untrusted.
Overlays must validate lengths and offsets before copying data. Reject
truncated recordings and sanitize session text before using it in filenames.
The Overlays core opens no network sockets and needs no elevation or account.
The app's only network access is its updater, which reads the signed update feed
and never runs during a session.
The pinned Overlays release process produces unsigned binaries. Do not assume
those downloads carry a publisher signature.

Insights must enforce access checks on the server and keep identities and
credentials out of logs.

## Repository control rehearsal

Run from the root with Python 3 and PyYAML 6.0.3. The checker has no GitHub write path.
Use a disposable environment to install the parser with `python -m pip install PyYAML==6.0.3`.

- Run `python -B scripts/security.py check` and
  `python -B -m unittest discover -s scripts -p test_security.py`. The tests exercise
  synthetic settings and the actual PR and Dependabot configuration.
- Run `python -B scripts/security.py plan <release-app-id>` to print the intended settings.
  Use a synthetic positive ID for rehearsal. For review use the independently verified
  GitHub App ID, distinct from its installation ID and the GitHub Actions integration.
- Capture a **separate** normalized settings snapshot outside the checkout. Use the
  plan's keys and array order. Read each [ruleset](https://docs.github.com/en/rest/repos/rules)
  in full with admin access so bypass actors are visible. Retain every actor, exclusion,
  ref and rule. Remove server metadata such as URLs, IDs of rulesets and timestamps.
  Record the three environments' branch policies and admin bypass settings, Actions
  defaults, repository auto-merge setting and scanning evidence as shown by the plan.
  Run `python -B scripts/security.py verify <release-app-id> <snapshot.json>`.
  Investigate any mismatch. Comparing a plan to itself proves nothing about GitHub.
  The plan covers production, release and signing. Check the optional
  [Insights rehearsal environment](docs/agents/releases.md#isolated-insights-deployment)
  separately before enabling it.

## Live verification at cutover

The maintainer verifies the following in isolation first, then against effective settings
immediately after approved publication, before enabling delivery. Record results, evidence
links and exceptions privately. Stop on missing access, exposure or a failed check.

1. Inspect active and inherited rules. Require a PR into main, resolved threads and a
   current **Unified CI** from GitHub Actions. In a disposable repository demonstrate
   that a stale head, failing check, unresolved thread and direct user push are blocked.
   There is no general reviewer-count requirement. Keep auto-merge and Actions PR approval
   disabled. A maintainer who starts a [delivery run](docs/agents/merging.md#delivery-runs)
   authorizes it to merge only its own eligible PRs. For all other PRs, require explicit
   maintainer authorization naming the PRs before `/land` merges them. This includes
   grouped dependency updates, which use `/dependabot` for review. This is a
   maintainer decision, separate from GitHub's approving-review count. Check installed
   Apps and repository workflows for automatic merge paths as well.
2. Install the dedicated release App only on the intended repository with minimum contents
   access. Only its release job may obtain a short-lived token. Verify the App can write a
   release commit and create product tags. In isolation prove neither App nor maintainer
   can force-push or delete main, move or delete either product's tag, and ordinary actors
   cannot create product tags. Keep the two history rulesets free of bypass actors.
3. Configure separate production, release and signing environments. Select only the
   **branch** main in each and disable admin bypass. Keep credentials scoped to their
   own environment. Never expose them through repository secrets. For future privileged
   jobs allow only push or manual dispatch events and set the job condition
   `if: github.ref == 'refs/heads/main'` before entering the matching named environment.
   Use synthetic markers to prove feature branches, tags,
   PRs (including base-context PR events) and cross-environment requests are denied.
   Verify the actual OIDC issuer, audience, subject, immutable repository and owner IDs,
   workflow identity, environment and ref against the intended Azure trust policy before
   handover. Never log a token. The local model cannot establish hosted enforcement.
4. Confirm Dependabot alerts, secret scanning with push protection and CodeQL default
   setup are enabled. Check fresh results for each supported language and inspect the
   dependency graph. Verify a synthetic PR reaches the redacted Gitleaks check, Cargo,
   npm and transitive NuGet audits and the Insights Driver Privacy Contract evidence
   collector on applicable changes. Demonstrate a failed audit or missing evidence
   fails Unified CI. Review any findings through the private reporting route.
5. Inspect Dependabot jobs for Actions, Cargo, NuGet, npm, Docker and Compose. Verify
   daily scheduling at 05:00 America/New_York and grouped version and security updates
   per ecosystem. The configuration takes effect on the default branch. Confirm the
   first scheduled job and review its PRs individually.
