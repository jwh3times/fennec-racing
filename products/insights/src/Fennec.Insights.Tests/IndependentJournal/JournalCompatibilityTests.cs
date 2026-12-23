using System.Reflection;
using System.Security.Cryptography;
using System.Text;
using System.Text.Json;
using Fennec.Insights.Core;
using Fennec.Insights.Data.IndependentJournal;
using Fennec.Insights.Tests.Helpers;
using Azure.Storage.Blobs;
using Xunit;

namespace Fennec.Insights.Tests.IndependentJournal;

/// <summary>
/// The journal across the change of identity (fennec-racing#36). <c>apexracers-journal-v1.json</c> is
/// a whole journal written by the ApexRacers adapter before this change, from fabricated identities
/// and fixed keys. It is frozen: never regenerate it. The names in this file are literals on purpose,
/// so renaming the product can't change what counts as an ApexRacers or a Fennec record.
/// </summary>
public sealed class JournalCompatibilityTests(AzuriteFixture storage) : IClassFixture<AzuriteFixture>
{
    private static readonly DateTimeOffset Loss = new(2026, 11, 6, 12, 0, 0, TimeSpan.Zero);
    private static readonly byte[] Naming = [.. Enumerable.Range(1, 32).Select(i => (byte)i)];
    private static readonly byte[] Sealing = [.. Enumerable.Range(101, 32).Select(i => (byte)i)];
    private static readonly DriverScope Withdrawn = new(Id(10), 4242, DataProvenance.Real);
    private static readonly DriverLifecycleIntent PersonalWithdrawal =
        new(Id(21), Id(30), Withdrawn, DriverLifecycleKind.WithdrawPersonal, Loss.AddHours(1));
    private static readonly DriverLifecycleIntent Deletion =
        new(Id(22), Id(31), new(Id(11), 4243, DataProvenance.Real), DriverLifecycleKind.DeleteUser, Loss.AddHours(2));
    private static readonly DriverScope NewScope = new(Id(70), 4245, DataProvenance.Real);

    private static CancellationToken Ct => TestContext.Current.CancellationToken;
    private static Guid Id(int n) => new($"36000000-0000-4000-8000-{n:D12}");

    [Theory]
    [InlineData(JournalRecordFormat.ApexRacers)]
    [InlineData(JournalRecordFormat.Fennec)]
    public async Task An_ApexRacers_journal_reads_whole_whichever_format_is_written(JournalRecordFormat writes)
    {
        var (journal, _) = await ApexRacersJournalAsync(writes);

        await AssertApexRacersFactsAsync(journal);
        var exclusion = Assert.Single((await journal.ReadFieldExclusionsAsync(Ct)).Active);
        Assert.Equal(FieldExclusionRecord.Apply(Id(40), 5001, Loss.AddDays(-1), Loss), exclusion);
        Assert.Equal([1L, 2L, 3L], (await journal.ReadAsync(Ct)).Releases.Select(r => r.Sequence));
    }

    [Fact]
    public async Task New_records_stay_in_the_ApexRacers_format_until_the_Fennec_format_is_chosen()
    {
        var (journal, containers) = await ApexRacersJournalAsync(writes: null);
        var before = await BlobsAsync(containers);

        await AppendOneOfEachAsync(journal);

        // A rolled-back ApexRacers build must still be able to open everything.
        var added = await AddedAsync(containers, before);
        Assert.Equal(10, added.Count);
        Assert.All(added, blob => OpenIndependently(blob, version: 1, associated: blob.Name));
    }

    [Fact]
    public async Task Fennec_records_join_an_ApexRacers_journal_without_changing_it()
    {
        var (journal, containers) = await ApexRacersJournalAsync(JournalRecordFormat.Fennec);
        var before = await BlobsAsync(containers);

        await AppendOneOfEachAsync(journal);

        var added = await AddedAsync(containers, before);
        Assert.Equal(10, added.Count);
        Assert.All(added, blob => OpenIndependently(blob, version: 2, associated: "fennec-insights-journal:v2:" + blob.Name));

        // A build that still writes ApexRacers records reads the mixed journal, old facts and new.
        var reader = Open(containers, JournalRecordFormat.ApexRacers);
        await AssertApexRacersFactsAsync(reader);
        var state = await reader.ReadAsync(NewScope, Ct);
        Assert.Equal((true, 4L), (state.Available, state.MinimumRevision));
        Assert.Equal(DriverLifecycleKind.Unlink, Assert.Single(state.PendingIntents).Kind);
        Assert.Equal([5001L, 5003L], (await reader.ReadFieldExclusionsAsync(Ct)).Active.Select(e => e.CustomerId));
        var release = (await reader.ReadAsync(Ct)).Releases[3];
        Assert.Equal((4L, true, true, false), (release.Sequence, release.DispatchStarted, release.Terminal, release.ProvenUnsent));
    }

    [Fact]
    public async Task Retrying_an_ApexRacers_operation_confirms_the_original_record()
    {
        var (journal, containers) = await ApexRacersJournalAsync(JournalRecordFormat.Fennec);
        var before = await BlobsAsync(containers);

        Assert.Equal(PersonalWithdrawal, await journal.AppendAsync(PersonalWithdrawal with { OriginalLossAt = Loss.AddDays(9) }, Ct));
        var exclusion = FieldExclusionRecord.Apply(Id(40), 5001, Loss.AddDays(-1), Loss);
        Assert.Equal(exclusion, await journal.AppendFieldExclusionAsync(exclusion with { RecordedAt = Loss.AddDays(9) }, Ct));

        Assert.Empty(await AddedAsync(containers, before));
    }

    [Fact]
    public async Task A_new_journal_takes_the_identity_of_the_format_it_is_provisioned_with()
    {
        var apexRacers = await storage.CreateContainersAsync(Ct);
        var fennec = await storage.CreateContainersAsync(Ct);
        Assert.True((await Open(apexRacers, null, writeGenesis: true).ReadAsync(Ct)).Available);
        Assert.True((await Open(fennec, JournalRecordFormat.Fennec, writeGenesis: true).ReadAsync(Ct)).Available);

        Assert.Equal(Fixture().History["genesis"], (await BlobsAsync(apexRacers))["history/genesis"]);
        using var genesis = JsonDocument.Parse(Convert.FromBase64String((await BlobsAsync(fennec))["history/genesis"]));
        Assert.Equal(2, genesis.RootElement.GetProperty("Version").GetInt32());
        Assert.Equal(Id(1), genesis.RootElement.GetProperty("Epoch").GetGuid());
        Assert.Equal(Sha256("fennec-insights-journal-naming:", Naming), genesis.RootElement.GetProperty("NamingFingerprint").GetString());
        Assert.Equal(Sha256("fennec-insights-journal-sealing:", Sealing), genesis.RootElement.GetProperty("SealingFingerprint").GetString());

        // Either anchor is trusted, whichever format this process writes, but only for these keys.
        Assert.True((await Open(fennec, JournalRecordFormat.ApexRacers).ReadAsync(Ct)).Available);
        var otherKeys = new IndependentJournalSettings(RandomNumberGenerator.GetBytes(32), Sealing, Id(1));
        Assert.False((await new BlobDriverJournal(fennec.Enforcement, fennec.History, otherKeys, TimeProvider.System).ReadAsync(Ct)).Available);
    }

    [Fact]
    public async Task A_Fennec_record_relabelled_as_an_ApexRacers_one_is_unreadable()
    {
        var (journal, containers) = await ApexRacersJournalAsync(JournalRecordFormat.Fennec);
        var before = await BlobsAsync(containers);
        await journal.AppendFieldExclusionAsync(FieldExclusionRecord.Apply(Id(80), 5003, Loss, Loss), Ct);
        var record = (await AddedAsync(containers, before)).Single(b => b.Name.StartsWith("field-exclusions/", StringComparison.Ordinal));
        Assert.True((await journal.ReadFieldExclusionsAsync(Ct)).Available);

        record.Content[0] = 1;
        await containers.Enforcement.GetBlobClient(record.Name).UploadAsync(BinaryData.FromBytes(record.Content), overwrite: true, Ct);

        Assert.False((await journal.ReadFieldExclusionsAsync(Ct)).Available);
    }

    [Theory]
    [InlineData(0)]
    [InlineData(3)]
    public async Task A_record_in_a_format_this_build_does_not_know_is_unreadable(byte format)
    {
        var (journal, containers) = await ApexRacersJournalAsync(JournalRecordFormat.Fennec);
        Assert.True((await journal.ReadFieldExclusionsAsync(Ct)).Available);
        var name = (await BlobDriverJournalTests.NamesAsync(containers.Enforcement, "field-exclusions/"))[0];
        var blob = containers.Enforcement.GetBlobClient(name);
        var content = (await blob.DownloadContentAsync(Ct)).Value.Content.ToArray();

        content[0] = format;
        await blob.UploadAsync(BinaryData.FromBytes(content), overwrite: true, Ct);

        Assert.False((await journal.ReadFieldExclusionsAsync(Ct)).Available);
    }

    [Fact]
    public async Task A_journal_cannot_be_opened_to_write_a_format_no_build_reads()
    {
        var containers = await storage.CreateContainersAsync(Ct);

        Assert.Throws<ArgumentException>(() => Open(containers, (JournalRecordFormat)3));
    }

    /// <summary>Writes every kind of record, ten in all: three claimed operations with their two
    /// intents and one exclusion, a reconciliation, and a release's reservation, dispatch and checkpoint.</summary>
    private static async Task AppendOneOfEachAsync(BlobDriverJournal journal)
    {
        var sharing = new DriverLifecycleIntent(Id(71), Id(72), NewScope, DriverLifecycleKind.WithdrawSharing, Loss);
        await journal.AppendAsync(sharing, Ct);
        await journal.ReconcileAsync(sharing, 4, Ct);
        await journal.AppendAsync(new(Id(73), Id(72), NewScope, DriverLifecycleKind.Unlink, Loss), Ct);
        await journal.AppendFieldExclusionAsync(FieldExclusionRecord.Apply(Id(80), 5003, Loss, Loss.AddDays(1)), Ct);
        var proposal = BlobPublicationHistoryTests.Proposal();
        await journal.ReserveAsync(proposal, Ct);
        await journal.MarkDispatchAsync(proposal.Id, proposal.Incarnation, Ct);
        await journal.CheckpointAsync(proposal.Id, proposal.Incarnation, false, Ct);
    }

    private static async Task AssertApexRacersFactsAsync(BlobDriverJournal journal)
    {
        var state = await journal.ReadAsync(Withdrawn, Ct);
        Assert.Equal((true, 2L), (state.Available, state.MinimumRevision));
        Assert.Equal([PersonalWithdrawal], state.PendingIntents);
        Assert.Equal(new DriverUserEnforcement(true, Deletion), await journal.ReadUserAsync(Deletion.Scope.UserId, Ct));
        var releases = (await journal.ReadAsync(Ct)).Releases;
        Assert.Equal([Id(51), Id(52), Id(53)], releases.Take(3).Select(r => r.Proposal.Id));
        Assert.Equal([(true, true, false), (false, true, true), (false, false, false)],
            releases.Take(3).Select(r => (r.DispatchStarted, r.Terminal, r.ProvenUnsent)));
    }

    /// <summary>Opens a stored record from the documented layout alone: format byte, 12-byte nonce,
    /// 16-byte tag, AES-GCM ciphertext. Throws unless the version and associated data match.</summary>
    private static void OpenIndependently(StoredBlob blob, byte version, string associated)
    {
        Assert.Equal(version, blob.Content[0]);
        var plaintext = new byte[blob.Content.Length - 29];
        using var aes = new AesGcm(Sealing, 16);
        aes.Decrypt(blob.Content.AsSpan(1, 12), blob.Content.AsSpan(29), blob.Content.AsSpan(13, 16), plaintext, Encoding.UTF8.GetBytes(associated));
        using var _ = JsonDocument.Parse(plaintext);
    }

    private static string Sha256(string prefix, byte[] material) =>
        Convert.ToHexStringLower(SHA256.HashData([.. Encoding.UTF8.GetBytes(prefix), .. material]));

    // ---- The journal under test ----

    private sealed record StoredBlob(string Name, byte[] Content);
    private sealed record JournalFixture(Dictionary<string, string> Enforcement, Dictionary<string, string> History);

    private static JournalFixture Fixture()
    {
        using var stream = Assembly.GetExecutingAssembly().GetManifestResourceStream("apexracers-journal-v1.json")!;
        return JsonSerializer.Deserialize<JournalFixture>(stream, JsonSerializerOptions.Web)!;
    }

    private async Task<(BlobDriverJournal Journal, (BlobContainerClient Enforcement, BlobContainerClient History) Containers)> ApexRacersJournalAsync(
        JournalRecordFormat? writes)
    {
        var containers = await storage.CreateContainersAsync(Ct);
        var fixture = Fixture();
        foreach (var (container, blobs) in new[] { (containers.Enforcement, fixture.Enforcement), (containers.History, fixture.History) })
            foreach (var (name, content) in blobs)
                await container.GetBlobClient(name).UploadAsync(BinaryData.FromBytes(Convert.FromBase64String(content)), Ct);
        return (Open(containers, writes), containers);
    }

    /// <summary>Opens the journal as a fresh process would. A null format leaves the default.</summary>
    private static BlobDriverJournal Open((BlobContainerClient Enforcement, BlobContainerClient History) containers,
        JournalRecordFormat? writes, bool writeGenesis = false)
    {
        var settings = new IndependentJournalSettings(Naming, Sealing, Id(1), writeGenesis);
        if (writes is { } format) settings = settings with { WriteFormat = format };
        return new(containers.Enforcement, containers.History, settings, TimeProvider.System);
    }

    private static async Task<Dictionary<string, string>> BlobsAsync((BlobContainerClient Enforcement, BlobContainerClient History) containers)
    {
        var blobs = new Dictionary<string, string>();
        foreach (var (prefix, container) in new[] { ("enforcement/", containers.Enforcement), ("history/", containers.History) })
            foreach (var name in await BlobDriverJournalTests.NamesAsync(container, ""))
                blobs[prefix + name] = Convert.ToBase64String((await container.GetBlobClient(name).DownloadContentAsync(Ct)).Value.Content.ToArray());
        return blobs;
    }

    /// <summary>The blobs added since <paramref name="before"/>, having checked that every earlier
    /// blob is still there byte for byte.</summary>
    private static async Task<List<StoredBlob>> AddedAsync((BlobContainerClient Enforcement, BlobContainerClient History) containers,
        Dictionary<string, string> before)
    {
        var after = await BlobsAsync(containers);
        Assert.All(before, blob => Assert.Equal(blob.Value, after.GetValueOrDefault(blob.Key)));
        return [.. after.Where(blob => !before.ContainsKey(blob.Key))
            .Select(blob => new StoredBlob(blob.Key[(blob.Key.IndexOf('/') + 1)..], Convert.FromBase64String(blob.Value)))];
    }
}
