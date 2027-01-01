using Azure.Extensions.AspNetCore.Configuration.Secrets;
using Azure.Identity;
using Azure.Security.KeyVault.Secrets;
using Fennec.Insights.Data;
using Fennec.Insights.Ingestion;
using Aydsko.iRacingData;
using Microsoft.EntityFrameworkCore;

// Never let a mixed fixture invocation fall through to the scheduled worker.
if (args.Any(arg => arg.StartsWith("--fixture", StringComparison.OrdinalIgnoreCase)))
{
    var configuration = Host.CreateApplicationBuilder(Array.Empty<string>()).Configuration;
    string[] excluded = [
        "AZURE_KEY_VAULT_URL", "DATABASE_CONNECTION_STRING", "INGESTION_INTERVAL_MINUTES",
        "APPLICATIONINSIGHTS_CONNECTION_STRING", "ACS_CONNECTION_STRING",
        "IRACING_USERNAME", "IRACING_PASSWORD", "IRACING_CLIENT_ID", "IRACING_CLIENT_SECRET",
    ];
    if (args is not ["--fixture"] || excluded.Any(key => configuration[key] != null))
    {
        Console.Error.WriteLine("Run --fixture alone without live configuration.");
        return 2;
    }

    var active = Worker.ActiveSeasons([
        new() { SeasonId = 501, Active = true },
        new() { SeasonId = 502, Active = false },
        new() { SeasonId = 503, Active = true },
    ]);
    Console.WriteLine($"Synthetic active seasons: {string.Join(",", active.Select(s => s.SeasonId))}");
    return 0;
}

var builder = Host.CreateApplicationBuilder(args);
EvidenceOperationalLogging.Configure(builder.Logging);
builder.Services.AddSingleton<Fennec.Insights.Core.IEvidencePurposeIssuer, Fennec.Insights.Core.UnavailableEvidencePurposeIssuer>();
builder.Services.AddSingleton<Fennec.Insights.Core.IDriverOperatingControls, Fennec.Insights.Core.UnavailableDriverOperatingControls>();
builder.Services.AddScoped<DriverOperatingCollection>();

var keyVaultUrl = builder.Configuration["AZURE_KEY_VAULT_URL"];
if (!string.IsNullOrEmpty(keyVaultUrl))
{
    builder.Configuration.AddAzureKeyVault(
        new Uri(keyVaultUrl),
        new DefaultAzureCredential(),
        new HyphenToUnderscoreSecretManager());
}

// ── Database ────────────────────────────────────────────────────────────────
var connectionString =
    builder.Configuration["DATABASE_CONNECTION_STRING"]
    ?? throw new InvalidOperationException("DATABASE_CONNECTION_STRING is not set.");

builder.Services.AddScoped(_ => new Fennec.Insights.Core.IRacingDataScope(Fennec.Insights.Core.DataProvenance.Real));
builder.Services.AddDbContext<AppDbContext>(options =>
    options.UseNpgsql(connectionString, o => o.MigrationsHistoryTable("__EFMigrationsHistory", "iracing")));

// ── iRacing Data API — Password Limited OAuth flow ──────────────────────────
var irUsername = builder.Configuration["IRACING_USERNAME"]
    ?? throw new InvalidOperationException("IRACING_USERNAME is not set.");
var irPassword = builder.Configuration["IRACING_PASSWORD"]
    ?? throw new InvalidOperationException("IRACING_PASSWORD is not set.");
var irClientId = builder.Configuration["IRACING_CLIENT_ID"]
    ?? throw new InvalidOperationException("IRACING_CLIENT_ID is not set.");
var irClientSecret = builder.Configuration["IRACING_CLIENT_SECRET"]
    ?? throw new InvalidOperationException("IRACING_CLIENT_SECRET is not set.");

builder.Services.AddIRacingDataApi(options =>
    options.UsePasswordLimitedOAuth(
        userName: irUsername,
        password: irPassword,
        clientId: irClientId,
        clientSecret: irClientSecret,
        passwordIsEncoded: false,
        clientSecretIsEncoded: false));

// ── Hosted services ─────────────────────────────────────────────────────────
builder.Services.AddHostedService<Worker>();

var host = builder.Build();
host.Run();
return 0;

// Key Vault secret names use hyphens (e.g. IRACING-USERNAME); this maps them
// back to the underscore-style keys the rest of the app expects.
class HyphenToUnderscoreSecretManager : KeyVaultSecretManager
{
    public override string GetKey(KeyVaultSecret secret) =>
        secret.Name.Replace('-', '_');
}
