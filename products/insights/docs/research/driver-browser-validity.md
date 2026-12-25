# Bounded Driver browser display

Public #376 implements BROWSER-01–03 at browser resource, actual protected HTTP and built-SPA
seams. This is synthetic implementation evidence, not Real authorization or a complete rollout
gate. Ordinary startup retains unavailable proof/catalog adapters, and the journal stays unavailable
unless [configured](independent-journal-adapter.md).

`useDriverResource` owns every sensitive page read: selection changes discard the old resource
before rendering; current protected reads repeat every 15 seconds; both wall and monotonic clocks
cap display at 30 seconds from check **start**. A delayed response cannot renew that deadline.
Expiry is irreversible for that snapshot, including a subsequent wall-clock rollback. Old success
and error generations cannot publish, and failure cannot substitute an old-data fallback.
HTTP refresh retries remain bound to the request's original session owner, so a withdrawal
cannot replay under a different User after a cross-tab session change.

Offline, hidden, pagehide, focus, pageshow, reconnection and session-owner changes invalidate
display. Resumption checks current browser connectivity even when a suspended page missed its
online event. Cross-tab signals contain only an invalidation signal. A pending own-User withdrawal
stores only its operation UUID and personal/sharing scope, keyed by User; it is a veto, never
permission or a Driver-data cache. Reload keeps the display closed until the original operation
is confirmed, apart from the exceptions in
[finishing an interrupted withdrawal](#finishing-an-interrupted-withdrawal). All application HTTP reads request `no-store`; sensitive server successes and
denials also use `Cache-Control: no-store`.

The Dashboard's protected personal card and Compare's consented shared card use the existing
owned publication executor, original source receipt, exact synthetic catalog review and combined
release accounting. Neither Customer ID nor name resolves a shared reference. A selection retains
only its opaque reference; names and results come from bounded reads. Ordinary startup cannot
select the test catalog. Authenticated withdrawal resolves the caller's own stored association,
replays the same operation against its original association and uses the independent journal-first
authorization transition. Sharing loss retains personal access. Completion reports durable intent
and writer drain separately; live erasure and backup expiry remain unverified. Delivered/exported
bytes are outside recall guarantees.

## Finishing an interrupted withdrawal

Added for [suite issue #53](https://github.com/jwh3times/fennec-racing/issues/53).

- **The original operation is sent again.** A retry carries the operation ID and scope the browser
  stored, and either host can answer it. Once it is recorded, the server refuses that ID under the
  other scope or for another User. A withdrawal that already finished returns its original time and leaves consent
  given since then alone.
- **The server hides what it knows was withdrawn.** Once the journal holds the withdrawal, every host
  denies the affected scope, even if the database hasn't applied it. A request that never reached the
  journal is known only to the browser that made it.
- **A record that can't be read** may have been a personal withdrawal, so display stays closed and
  only a confirmed personal withdrawal, which ends sharing too, settles it. The Dashboard says so and
  offers that one. Before this change it offered nothing, and a sharing withdrawal cleared the record.
- **When browser storage refuses the record**, the withdrawal is still sent. The page remembers it
  until it is confirmed, but a reload forgets it, so an unconfirmed one asks the User to retry before
  closing or reloading. Before this change it was never sent, however often the User retried.
- **Two tabs** can hold different withdrawals. Retrying an older one leaves the newer one stored, so
  display stays closed until that one is confirmed too.
- **Users sharing a browser** each keep their own record, including one held only by the page.
- **Browser storage belongs to one address.** After the domain switch the new address can't see a
  withdrawal left unconfirmed at the old one. If the server recorded it, it is in force at both. If
  it never arrived, the new address still shows the data and the User has to withdraw there. There
  is no recovery path between the addresses: the
  [decision](https://github.com/jwh3times/fennec-racing/issues/22#issuecomment-7893822450) allows
  leaving it out only once a private check, made just before the switch, shows that no real consent
  or real User's unfinished withdrawal exists. If that can't be shown, the switch waits.

`DriverWithdrawalRecoveryHttpTests` covers the server, `driverDisclosure.test.ts` and
`DriverDisclosure.test.tsx` the browser record, and the last three cases of
`privacy-e2e/driver-disclosure.spec.ts` the two addresses and two Users. All records are synthetic.

## Reproduce

Docker, .NET from `global.json`, Node and the pinned frontend dependencies are required:

```bash
dotnet test --project src/Fennec.Insights.Tests/Fennec.Insights.Tests.csproj --configuration Release --filter-namespace Fennec.Insights.Tests.References
cd web
npm ci
npm run test
npm run lint
npm run build
npx playwright install chromium
npx playwright test --config playwright.privacy.config.ts
```

The dedicated test executable bootstraps PostgreSQL 18, actual migrations, two protected Kestrel
processes on independent host incarnations, separate primary/history databases, and the built
`web/dist` SPA. The bounded browser template is explicitly `controlled-browser-template-v1`,
separate from #375's `controlled-reference-template-v1` review. Both use exact fabricated scope,
source, receipt and schema values; neither is general catalog admission. A third process uses
**ordinary API startup**, its own database and `Seeder --ci --demo`, with service/provider/cloud
credentials disabled, to prove useful Demo without Real authorization. All fixtures use loopback;
test-mode flags exist only in the Tests executable.

Built-browser cases cover two actual pages, a held before-journal withdrawal (immediate own-User
clearing while a direct API probe still succeeds), delayed first and replacement reads, obsolete
success, exact deadline expiry, offline/reconnect, focus/pagehide/pageshow, source uncertainty,
reload/pending retry, current shared references and private Follows, sharing-only loss preserving
personal access, real no-store headers, useful Demo profile/progression and
[interrupted withdrawals](#finishing-an-interrupted-withdrawal) across two addresses and two Users.
Resource/rendered tests add stale error, selection replacement, clock rollback, a
missed-online-event recovery and withdrawal records the browser can't read or store.
The E2E workflow runs this separate configuration after ordinary E2E; this does not promote E2E
to a required privacy gate or complete #380.

Application validity is bounded when JavaScript is executing. A fully frozen browser/OS cannot
erase already-painted pixels while no code runs; resumption discards state before fresh display.
These checks establish neither production backup lifetime nor removal outside application control.

Local verification on 2026-10-08 passed 59 Reference HTTP cases, all 814 frontend tests,
all six built-SPA cases, production build, Oxlint, whole-web Prettier, generated-agent parity
and whitespace checks. The two new personal/withdrawal HTTP cases passed again after the
final service review. Combined local validation for #376/#377 subsequently passed all 1,294
Release backend cases with 96.03% line / 87.88% branch coverage; the final migration chain also
passed all six built-SPA cases. The validation record is in
`docs/research/driver-migration-restore.md`. Production/pilot and #380 acceptance remain separate.
