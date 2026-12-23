### Changed

- The solution, projects, namespaces and program files are now named `Fennec.Insights` instead of
  `ApexRacers`. Build and run commands need the new paths, such as `Fennec.Insights.sln` and
  `src/Fennec.Insights.Api`. Accounts, stored records and sign-in are unaffected.
- The API reports itself to Application Insights as `Fennec.Insights.Api`, so queries and alerts that
  filter on the old service name or on `ApexRacers` log categories need updating.
- The response header that names the selected Driver evidence is now
  `X-Fennec-Insights-Driver-Evidence-Namespace`, and the API reference is titled Fennec Insights API.
- The local database and its user are now both `fennec_insights`. A local database volume from before
  this change keeps the old names; the README explains how to keep using it or start fresh.
