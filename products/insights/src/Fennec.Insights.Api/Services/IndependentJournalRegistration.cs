using System.Text.RegularExpressions;
using Fennec.Insights.Core;
using Fennec.Insights.Data;
using Fennec.Insights.Data.IndependentJournal;
using Azure.Core;
using Azure.Storage.Blobs;

namespace Fennec.Insights.Api.Services;

public enum IndependentJournalState { NotConfigured, Incomplete, Configured }

/// <summary>Where the independent journal lives and the material that protects it.</summary>
public sealed record IndependentJournalOptions(Uri Endpoint, string EnforcementContainer, string HistoryContainer,
    IndependentJournalSettings Settings);

/// <summary>The outcome of reading the journal settings. <see cref="Problems"/> names settings,
/// never their values.</summary>
public sealed record IndependentJournalBinding(IndependentJournalState State, IndependentJournalOptions? Options,
    IReadOnlyList<string> Problems);

/// <summary>
/// Selects the production independent journal from configuration, or keeps the unavailable
/// adapters. Only a complete, valid set of settings selects the blob adapter; anything missing or
/// malformed closes affected Driver scopes rather than falling back to primary-database state.
/// No setting can select a synthetic adapter. Only the API host resolves the journal.
/// </summary>
public static partial class IndependentJournalRegistration
{
    public const string EndpointSetting = "INDEPENDENT_JOURNAL_ENDPOINT";
    public const string EnforcementContainerSetting = "INDEPENDENT_JOURNAL_ENFORCEMENT_CONTAINER";
    public const string HistoryContainerSetting = "INDEPENDENT_JOURNAL_HISTORY_CONTAINER";
    public const string NameHmacSetting = "INDEPENDENT_JOURNAL_NAME_HMAC";
    public const string PayloadAesSetting = "INDEPENDENT_JOURNAL_PAYLOAD_AES";
    public const string TrustedEpochSetting = "INDEPENDENT_JOURNAL_TRUSTED_EPOCH";
    public const string WriteGenesisSetting = "INDEPENDENT_JOURNAL_WRITE_GENESIS";

    /// <summary>The format of new records: <c>apexracers</c> (the default) or <c>fennec</c>. Choosing
    /// <c>fennec</c> is one-way: an ApexRacers build refuses whatever depends on a record written in
    /// it, so it is set only when no such build will be restored.</summary>
    public const string RecordFormatSetting = "INDEPENDENT_JOURNAL_RECORD_FORMAT";

    private static readonly string[] Required =
        [EndpointSetting, EnforcementContainerSetting, HistoryContainerSetting, NameHmacSetting, PayloadAesSetting, TrustedEpochSetting];

    public static IndependentJournalBinding Bind(IConfiguration configuration)
    {
        string? Value(string name) => configuration[name] is { Length: > 0 } v ? v.Trim() : null;
        if (Required.Append(WriteGenesisSetting).Append(RecordFormatSetting).All(name => Value(name) is null))
            return new(IndependentJournalState.NotConfigured, null, []);

        var problems = Required.Where(name => Value(name) is null).ToList();
        Uri? endpoint = null;
        if (Value(EndpointSetting) is { } rawEndpoint
            && (!Uri.TryCreate(rawEndpoint, UriKind.Absolute, out endpoint) || endpoint.Scheme != Uri.UriSchemeHttps))
            problems.Add(EndpointSetting);
        foreach (var name in new[] { EnforcementContainerSetting, HistoryContainerSetting })
            if (Value(name) is { } container && !ContainerName().IsMatch(container)) problems.Add(name);
        if (Value(EnforcementContainerSetting) is { } enforcementContainer && enforcementContainer == Value(HistoryContainerSetting))
            problems.Add(HistoryContainerSetting);
        var nameHmac = DecodeThirtyTwoBytes(Value(NameHmacSetting));
        var payloadAes = DecodeThirtyTwoBytes(Value(PayloadAesSetting));
        if (Value(NameHmacSetting) is not null && nameHmac is null) problems.Add(NameHmacSetting);
        var reusesNameHmac = nameHmac is not null && payloadAes is not null && nameHmac.AsSpan().SequenceEqual(payloadAes);
        if (Value(PayloadAesSetting) is not null && (payloadAes is null || reusesNameHmac)) problems.Add(PayloadAesSetting);
        var epoch = Guid.Empty;
        if (Value(TrustedEpochSetting) is { } rawEpoch && (!Guid.TryParse(rawEpoch, out epoch) || epoch == Guid.Empty))
            problems.Add(TrustedEpochSetting);
        var writeGenesis = false;
        if (Value(WriteGenesisSetting) is { } rawGenesis && !bool.TryParse(rawGenesis, out writeGenesis))
            problems.Add(WriteGenesisSetting);
        JournalRecordFormat? writeFormat = Value(RecordFormatSetting)?.ToLowerInvariant() switch
        {
            null or "apexracers" => JournalRecordFormat.ApexRacers,
            "fennec" => JournalRecordFormat.Fennec,
            _ => null,
        };
        if (writeFormat is null) problems.Add(RecordFormatSetting);

        if (problems.Count > 0) return new(IndependentJournalState.Incomplete, null, problems.Distinct().ToList());
        return new(IndependentJournalState.Configured, new(endpoint!, Value(EnforcementContainerSetting)!, Value(HistoryContainerSetting)!,
            new IndependentJournalSettings(nameHmac!, payloadAes!, epoch, writeGenesis, writeFormat!.Value)), []);
    }

    public static void Register(IServiceCollection services, IndependentJournalBinding binding, TokenCredential credential)
    {
        if (binding is not { State: IndependentJournalState.Configured, Options: { } options })
        {
            services.AddSingleton<IDriverEnforcementJournal, UnavailableDriverEnforcementJournal>();
            services.AddSingleton<IPublicationHistoryAuthority, UnavailablePublicationHistory>();
            services.AddSingleton<IFieldExclusionJournal, UnavailableFieldExclusionJournal>();
            return;
        }
        services.AddSingleton(sp =>
        {
            var account = new BlobServiceClient(options.Endpoint, credential);
            return new BlobDriverJournal(account.GetBlobContainerClient(options.EnforcementContainer),
                account.GetBlobContainerClient(options.HistoryContainer), options.Settings, sp.GetRequiredService<TimeProvider>());
        });
        // One instance answers all three: the Driver stores apply history checks only when the journal
        // they hold is also the history authority, and Field Exclusions share its trust anchor.
        services.AddSingleton<IDriverEnforcementJournal>(sp => sp.GetRequiredService<BlobDriverJournal>());
        services.AddSingleton<IPublicationHistoryAuthority>(sp => sp.GetRequiredService<BlobDriverJournal>());
        services.AddSingleton<IFieldExclusionJournal>(sp => sp.GetRequiredService<BlobDriverJournal>());
    }

    /// <summary>The base64 of exactly 32 bytes, or null.</summary>
    private static byte[]? DecodeThirtyTwoBytes(string? value)
    {
        if (value is null) return null;
        var buffer = new byte[32];
        return Convert.TryFromBase64String(value, buffer, out var written) && written == 32 && value.Length == 44 ? buffer : null;
    }

    [GeneratedRegex("^(?=.{3,63}$)[a-z0-9]+(-[a-z0-9]+)*$")]
    private static partial Regex ContainerName();
}
