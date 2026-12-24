### Changed

- Everyone signs in again, once, with the password they already have. The app keeps its session and
  preferences under Fennec Insights names and doesn't read the ApexRacers ones, so the sidebar and
  alert choices in each browser return to their defaults. The theme comes back with the account.
- Opening the app deletes the sign-in tokens and preferences ApexRacers left in that browser.
- Account links sent before this change keep working until they expire: email confirmation, password
  reset, address change and deletion cancel. An ApexRacers server can't open links sent after it.
- A consent withdrawal that ApexRacers left unconfirmed in the browser still hides Driver data, and
  Retry sends the same operation again.
- Sign-in tokens now name `Fennec.Insights.Api` as issuer and `Fennec.Insights.Web` as audience, and
  the device cookie is `__Host-fennec_insights_device`. A server that sets `JWT_ISSUER` or
  `JWT_AUDIENCE` keeps its own values, so clear them or change them with this version.
