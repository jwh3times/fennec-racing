# Insights account and URL dependencies

A hostname move should plan for a fresh sign-in. Keep account IDs, consent records and
token validation settings stable through the display-name change. This trace covers
[public ApexRacers source](https://github.com/jwh3times/apexracers/tree/a152fe3d409ddf8d43109faeef7ebdf701d623df/) only.

## Verified in source

- [Browser routes][routes] use root paths. Preserve `/`, `/terms`, `/privacy`, the
  series, cars and tracks catalog, and deep links for schedules, standings, weeks,
  strategy, percentiles and races. Signed-in paths include dashboard, my-laps,
  telemetry, profile, support and settings. Keep demo feature gates on legacy
  results and analytics and the admin guard on `/admin`. The [cloud development
  proxy][proxy] explicitly targets apexracers.gg.
- [Account mail][auth], [deletion mail][deletion] and [sign-in warnings][warnings]
  use `APP_BASE_URL`, defaulting to `https://apexracers.gg`. Preserve `/login`,
  `/forgot-password`, `/reset-password` (email, token), `/verify-email` (userId,
  token and email for address changes) and `/cancel-deletion` (request, token).
  [Sender defaults][sender], [templates][templates], [support][support] and
  [privacy contact][privacy] also carry the old brand or domain.
- [Authenticated POST][callback] `/api/auth/callback?code=…&state=…` returns 400
  for missing inputs and 501 for the [unfinished iRacing linking flow][auth].
  The [router][routes] has no OAuth landing page.
- [IndexedDB][db] database `apexracers`, store `session`, holds [access and refresh
  tokens][session] under `ar_token` and `ar_refresh_token`. Refresh posts to
  `/api/auth/refresh`. The [known-device cookie][device] is host-only
  (`__Host-apexracers_device` outside development). A new origin cannot restore
  the old database automatically and a new host loses device recognition.
- [JWT settings][jwt] default to issuer `ApexRacers.Api` and audience
  `ApexRacers.Web`. [Identity confirmation and reset tokens][dp] depend on the
  `ApexRacers` Data Protection application name and database key ring.
- [Identity][user] uses a GUID ([JWT subject][auth]) with optional iRacing customer
  ID. [Insights Driver authorization][grant] scopes grants by user, customer and
  provenance with separate `personal-v1` and `sharing-v1` consent. [Withdrawal][withdraw]
  uses the signed-in user. [Browser coordination][local] uses
  `ar_driver_withdrawal_<owner>`, `ar_driver_invalidation` and channel
  `apexracers-driver-disclosure`. These origin-local signals cannot grant access.

## Check before cutover

1. Verify DNS, TLS, SPA fallback and same-origin API routing. Test old bookmarks
   and unexpired mail across hosts with query values intact. Verify actual mail
   base URL, sender authorization, inbox forwarding and any provider redirect registrations.
2. Confirm deployed JWT settings, database continuity and key access. Exercise
   sign-in, refresh, logout, device recognition and email actions on both hosts.
3. Reconcile pending withdrawals before retiring the old origin. Test that
   revocations persist across the move and review any changed consent wording
   before deciding whether existing grants still apply.

[routes]: https://github.com/jwh3times/apexracers/blob/a152fe3d409ddf8d43109faeef7ebdf701d623df/web/src/App.tsx#L95-L155
[proxy]: https://github.com/jwh3times/apexracers/blob/a152fe3d409ddf8d43109faeef7ebdf701d623df/web/.env.cloud
[auth]: https://github.com/jwh3times/apexracers/blob/a152fe3d409ddf8d43109faeef7ebdf701d623df/src/ApexRacers.Api/Services/AuthService.cs
[deletion]: https://github.com/jwh3times/apexracers/blob/a152fe3d409ddf8d43109faeef7ebdf701d623df/src/ApexRacers.Api/Services/AccountDeletionService.cs
[warnings]: https://github.com/jwh3times/apexracers/blob/a152fe3d409ddf8d43109faeef7ebdf701d623df/src/ApexRacers.Api/Services/SignInProtection.cs
[sender]: https://github.com/jwh3times/apexracers/blob/a152fe3d409ddf8d43109faeef7ebdf701d623df/src/ApexRacers.Api/Services/Email/AcsEmailSender.cs
[templates]: https://github.com/jwh3times/apexracers/blob/a152fe3d409ddf8d43109faeef7ebdf701d623df/src/ApexRacers.Api/Services/Email/AccountEmailTemplates.cs
[support]: https://github.com/jwh3times/apexracers/blob/a152fe3d409ddf8d43109faeef7ebdf701d623df/web/src/features/profile/SupportPage.tsx
[privacy]: https://github.com/jwh3times/apexracers/blob/a152fe3d409ddf8d43109faeef7ebdf701d623df/web/src/pages/PrivacyPolicyPage.tsx
[callback]: https://github.com/jwh3times/apexracers/blob/a152fe3d409ddf8d43109faeef7ebdf701d623df/src/ApexRacers.Api/Controllers/AuthController.cs#L252-L270
[db]: https://github.com/jwh3times/apexracers/blob/a152fe3d409ddf8d43109faeef7ebdf701d623df/web/src/services/db.ts
[session]: https://github.com/jwh3times/apexracers/blob/a152fe3d409ddf8d43109faeef7ebdf701d623df/web/src/services/session.ts
[device]: https://github.com/jwh3times/apexracers/blob/a152fe3d409ddf8d43109faeef7ebdf701d623df/src/ApexRacers.Api/Services/KnownDeviceCookie.cs
[jwt]: https://github.com/jwh3times/apexracers/blob/a152fe3d409ddf8d43109faeef7ebdf701d623df/src/ApexRacers.Api/Services/JwtSettings.cs
[dp]: https://github.com/jwh3times/apexracers/blob/a152fe3d409ddf8d43109faeef7ebdf701d623df/src/ApexRacers.Api/Services/DataProtectionRegistration.cs
[user]: https://github.com/jwh3times/apexracers/blob/a152fe3d409ddf8d43109faeef7ebdf701d623df/src/ApexRacers.Data/ApplicationUser.cs
[grant]: https://github.com/jwh3times/apexracers/blob/a152fe3d409ddf8d43109faeef7ebdf701d623df/src/ApexRacers.Core/DriverAuthorization.cs
[withdraw]: https://github.com/jwh3times/apexracers/blob/a152fe3d409ddf8d43109faeef7ebdf701d623df/src/ApexRacers.Api/Controllers/DriverPrivacyController.cs
[local]: https://github.com/jwh3times/apexracers/blob/a152fe3d409ddf8d43109faeef7ebdf701d623df/web/src/services/driverDisclosure.ts
