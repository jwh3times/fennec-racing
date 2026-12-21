# Reporting a security issue

Use GitHub’s **Security → Report a vulnerability** on the affected repository
when available. During migration, the [Insights](https://github.com/jwh3times/apexracers/security)
and [Overlays](https://github.com/jwh3times/RaceEngineerOverlays/security) repositories
still publish their products. For the suite use [Fennec Racing security](https://github.com/jwh3times/fennec-racing/security).
If private reporting is unavailable, use the existing security mailbox
<security@apexracers.gg> until the new address has been verified.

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
Network access for the planned updater stays separate from the core.
The pinned Overlays release process produces unsigned binaries. Do not assume
those downloads carry a publisher signature.

Insights must enforce access checks on the server and keep identities and
credentials out of logs.
