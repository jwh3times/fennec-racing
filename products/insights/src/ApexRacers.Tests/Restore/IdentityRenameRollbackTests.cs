using System.Net;
using System.Net.Http.Headers;
using System.Net.Http.Json;
using ApexRacers.Api.Dtos;
using ApexRacers.Api.Services;
using ApexRacers.Core;
using ApexRacers.Core.Models;
using ApexRacers.Data;
using ApexRacers.Tests.Helpers;
using ApexRacers.Tests.Lifecycle;
using Microsoft.EntityFrameworkCore;
using Microsoft.EntityFrameworkCore.Infrastructure;
using Microsoft.EntityFrameworkCore.Migrations;
using Npgsql;
using Xunit;

namespace ApexRacers.Tests.Restore;

/// <summary>
/// The database and its application role can take the Fennec name and give it back without losing
/// anything (fennec-racing#36). A database holding rows from before provenance, carried up the real
/// migration chain, plus current accounts and consent, is renamed in place, used by the actual API
/// under the new name, and renamed back. Every row, key, constraint, index and migration record is
/// compared, and what was written under the new name must survive the return.
/// </summary>
[Collection(PostgreSqlCollection.Name)]
public sealed class IdentityRenameRollbackTests(PostgreSqlFixture postgres)
{
    private const string RolePassword = "synthetic-role-password";
    private const string Returning = "returning@example.com";
    private const string Leaving = "leaving@example.com";
    private static CancellationToken Ct => TestContext.Current.CancellationToken;

    [Fact]
    public async Task Renaming_the_database_and_role_and_back_keeps_every_row_and_every_later_write()
    {
        var suffix = Guid.NewGuid().ToString("N");
        var apexRacers = new Identity("apexracers_test_" + suffix, "apexracers_role_" + suffix);
        var fennec = new Identity("fennec_insights_test_" + suffix, "fennec_insights_role_" + suffix);
        await AdministerAsync($"CREATE ROLE \"{apexRacers.Role}\" LOGIN PASSWORD '{RolePassword}'",
            $"CREATE DATABASE \"{apexRacers.Database}\" OWNER \"{apexRacers.Role}\"");
        await MigrateRepresentativeDatabaseAsync(Options(apexRacers));
        var journal = await PersistedSyntheticJournal.CreateAsync(postgres, new LifecycleGates(), Ct);

        // Under the ApexRacers name: accounts, a session, both consents and an unread confirmation link.
        ApplicationUser returning, leaving, unverified;
        string confirmation;
        DriverScope scope;
        await using (var host = await OrdinaryApiHost.StartOverAsync(Connection(apexRacers), Ct))
        {
            returning = await SyntheticAccounts.CreateAsync(host.Options, Returning);
            leaving = await SyntheticAccounts.CreateAsync(host.Options, Leaving);
            unverified = await SyntheticAccounts.CreateAsync(host.Options, "unverified@example.com", confirmed: false);
            using (var links = new ApexRacersAccountLinks(host.Options))
                confirmation = links.EmailConfirmation(unverified, DateTimeOffset.UtcNow);
            await SignInAsync(host, Returning);
            scope = new DriverScope(returning.Id, 123456, DataProvenance.Demo);
            await using var db = new AppDbContext(host.Options);
            db.FieldExclusions.Add(new()
            {
                Id = Guid.NewGuid(), CustomerId = 100003, RequestedAt = LegacyRestoreDataset.Original,
                AppliedAt = LegacyRestoreDataset.Original, AppliedByAdminId = Guid.NewGuid(), Note = "Synthetic exclusion",
            });
            await db.SaveChangesAsync(Ct);
            await Authorization(db, journal).GrantAsync(scope, new DriverConsent(
                DriverAuthorizationPolicy.PersonalConsentVersion, DriverAuthorizationPolicy.SharingConsentVersion), Ct);
        }
        await SeedRaceAsync(Options(apexRacers));
        var original = await CaptureAsync(apexRacers);
        Assert.All(RepresentativeTables, table => Assert.NotEmpty(original.Rows[table]));

        await RenameAsync(apexRacers, fennec);
        AssertSame(original, await CaptureAsync(fennec));

        // Under the Fennec name: the same credentials work, and new choices are recorded.
        DateTimeOffset deletionDueAt;
        await using (var host = await OrdinaryApiHost.StartOverAsync(Connection(fennec), Ct))
        {
            Assert.Equal(returning.Id, (await SignInAsync(host, Returning)).UserId);
            var session = await SignInAsync(host, Leaving);
            using var request = new HttpRequestMessage(HttpMethod.Post, "/api/auth/request-deletion")
            {
                Content = JsonContent.Create(new RequestAccountDeletionRequest(SyntheticAccounts.Password, Leaving)),
            };
            request.Headers.Authorization = new AuthenticationHeaderValue("Bearer", session.Token);
            using var requested = await host.Client.SendAsync(request, Ct);
            Assert.Equal(HttpStatusCode.OK, requested.StatusCode);
            deletionDueAt = (await requested.Content.ReadFromJsonAsync<AccountDeletionRequestedDto>(Ct))!.DeletionDueAt;
            await using var db = new AppDbContext(host.Options);
            Assert.True((await Authorization(db, journal).TransitionAsync(
                scope, DriverLifecycleKind.WithdrawSharing, Guid.NewGuid(), Ct)).Completed);
        }
        var changed = await CaptureAsync(fennec);
        Assert.Equal(original.Rows["identity.AccountDeletionRequests"].Count + 1, changed.Rows["identity.AccountDeletionRequests"].Count);

        await RenameAsync(fennec, apexRacers);
        AssertSame(changed, await CaptureAsync(apexRacers));

        // Rolled back: the later choices still hold, and the earlier state was never disturbed.
        await using (var host = await OrdinaryApiHost.StartOverAsync(Connection(apexRacers), Ct))
        {
            Assert.Equal(returning.Id, (await SignInAsync(host, Returning)).UserId);
            using (var pending = await host.LoginAsync(Leaving, SyntheticAccounts.Password, null, Ct))
                Assert.Equal(HttpStatusCode.Conflict, pending.StatusCode);
            using (var confirmed = await host.Client.PostAsJsonAsync("/api/auth/confirm-email",
                new ConfirmEmailRequest(unverified.Id, confirmation), Ct))
                Assert.True(confirmed.IsSuccessStatusCode);
            await using var db = new AppDbContext(host.Options);
            Assert.Equal(deletionDueAt, (await db.AccountDeletionRequests.SingleAsync(r => r.UserId == leaving.Id, Ct)).DueAt, TimeSpan.FromMilliseconds(1));
            Assert.NotNull(await Authorization(db, journal).ResolveAsync(scope, DriverConsentScope.Personal, Ct));
            Assert.Null(await Authorization(db, journal).ResolveAsync(scope, DriverConsentScope.Sharing, Ct));
            var grant = await db.DriverAuthorizationGrants.SingleAsync(Ct);
            Assert.Equal(("personal-v1", null, null), (grant.PersonalConsentVersion, grant.SharingConsentVersion, grant.PersonalClosedAt));
            Assert.NotNull(grant.SharingClosedAt);
        }
        var final = await CaptureAsync(apexRacers);
        Assert.All(UntouchedTables, table => Assert.Equal(original.Rows[table], final.Rows[table]));
        Assert.Equal(original.Schema, final.Schema);
    }

    // Each must hold rows, or the comparison proves nothing about it.
    private static readonly string[] RepresentativeTables =
    [
        "identity.Users", "identity.Roles", "identity.RefreshTokens", "identity.KnownDevices", "identity.DataProtectionKeys",
        "iracing.DriverAuthorizationGrants", "iracing.DriverProofReceipts", "iracing.FieldExclusions",
        "iracing.QuarantinedUploadedLaps", "iracing.RaceEvidenceSubsessions", "iracing.RaceEvidenceResults", "iracing.Seasons", "iracing.Weeks",
        "iracing.ProvenanceMigrationInventory", "iracing.__EFMigrationsHistory",
    ];

    // Nothing this test does under either name may change these.
    private static readonly string[] UntouchedTables =
    [
        "identity.Roles", "identity.DataProtectionKeys", "iracing.FieldExclusions", "iracing.QuarantinedUploadedLaps",
        "iracing.RaceEvidenceSubsessions", "iracing.RaceEvidenceResults", "iracing.Seasons", "iracing.Weeks",
        "iracing.ProvenanceMigrationInventory", "iracing.__EFMigrationsHistory",
    ];

    private sealed record Identity(string Database, string Role);
    private sealed record Contents(SortedDictionary<string, List<string>> Rows, List<string> Schema);

    private sealed class SyntheticProof : IDriverOwnershipProof
    {
        public Task<VerifiedDriverProof?> VerifyAsync(DriverScope scope, CancellationToken ct = default) =>
            Task.FromResult<VerifiedDriverProof?>(new(Guid.NewGuid(), scope, DateTimeOffset.UtcNow, "controlled-synthetic-proof-v1", "Synthetic Driver"));
    }

    private static DriverAuthorization Authorization(AppDbContext db, PersistedSyntheticJournal journal) =>
        new(new DriverAuthorityStore(db, TimeProvider.System), journal, new SyntheticProof(), TimeProvider.System);

    private static async Task<AuthResultDto> SignInAsync(OrdinaryApiHost host, string email)
    {
        using var response = await host.LoginAsync(email, SyntheticAccounts.Password, null, Ct);
        Assert.Equal(HttpStatusCode.OK, response.StatusCode);
        return (await response.Content.ReadFromJsonAsync<AuthResultDto>(Ct))!;
    }

    private static async Task MigrateRepresentativeDatabaseAsync(DbContextOptions<AppDbContext> options)
    {
        await using var db = new AppDbContext(options);
        var migrator = db.GetService<IMigrator>();
        await migrator.MigrateAsync(LegacyRestoreDataset.Migration, Ct);
        await LegacyRestoreDataset.SeedAsync(db, Ct);
        await migrator.MigrateAsync(cancellationToken: Ct);
    }

    /// <summary>A race the API keeps. It erases the legacy one at startup, because nothing says where
    /// that race came from.</summary>
    private static async Task SeedRaceAsync(DbContextOptions<AppDbContext> options)
    {
        await using var db = new AppDbContext(options, new IRacingDataScope(DataProvenance.Demo));
        var writer = await SyntheticEvidenceWriter.OpenAsync(db, Ct);
        db.Subsessions.Add(new() { Id = -36, SeasonId = 20, TrackId = 30, WeekId = LegacyRestoreDataset.Week, OfficialSession = true, StartTime = DateTimeOffset.UtcNow });
        db.SubsessionResults.AddRange(Enumerable.Range(0, 3).Select(index => new SubsessionResult
        {
            SubsessionId = -36, CustId = 100001 + index, CarId = 40, CarClassId = 50, BestLapSeconds = 90 + index, FinishPosition = index,
        }));
        await writer.SaveChangesAsync(Ct);
    }

    /// <summary>The rename an operator runs, with every client stopped. PostgreSQL refuses to rename a
    /// database that has a session, so this can't happen under a running API.</summary>
    private Task RenameAsync(Identity from, Identity to) => AdministerAsync(
        $"ALTER DATABASE \"{from.Database}\" RENAME TO \"{to.Database}\"",
        $"ALTER ROLE \"{from.Role}\" RENAME TO \"{to.Role}\"");

    private async Task AdministerAsync(params string[] statements)
    {
        await using var connection = new NpgsqlConnection(postgres.Container.GetConnectionString());
        await connection.OpenAsync(Ct);
        foreach (var statement in statements)
        {
            await using var command = new NpgsqlCommand(statement, connection);
            await command.ExecuteNonQueryAsync(Ct);
        }
    }

    private string Connection(Identity identity) => new NpgsqlConnectionStringBuilder(postgres.Container.GetConnectionString())
    {
        Host = "127.0.0.1", Database = identity.Database, Username = identity.Role, Password = RolePassword, Pooling = false,
    }.ConnectionString;

    private DbContextOptions<AppDbContext> Options(Identity identity) => new DbContextOptionsBuilder<AppDbContext>()
        .UseNpgsql(Connection(identity), o => o.MigrationsHistoryTable("__EFMigrationsHistory", "iracing")).Options;

    private static void AssertSame(Contents expected, Contents actual)
    {
        Assert.Equal(expected.Rows.Keys, actual.Rows.Keys);
        Assert.All(expected.Rows, table => Assert.Equal(table.Value, actual.Rows[table.Key]));
        Assert.Equal(expected.Schema, actual.Schema);
    }

    /// <summary>Reads every row of every table, and every column, constraint, index and trigger, as the
    /// application role itself. Also requires that role to own every table.</summary>
    private async Task<Contents> CaptureAsync(Identity identity)
    {
        await using var connection = new NpgsqlConnection(Connection(identity));
        await connection.OpenAsync(Ct);
        async Task<List<string>> ReadAsync(string sql)
        {
            await using var command = new NpgsqlCommand(sql, connection);
            await using var reader = await command.ExecuteReaderAsync(Ct);
            var values = new List<string>();
            while (await reader.ReadAsync(Ct)) values.Add(reader.GetString(0));
            return values;
        }
        const string ours = "n.nspname IN ('identity', 'iracing', 'public')";
        Assert.Empty(await ReadAsync($"SELECT c.relname::text FROM pg_class c JOIN pg_namespace n ON n.oid = c.relnamespace WHERE {ours} AND c.relkind = 'r' AND c.relowner <> current_user::regrole"));
        var rows = new SortedDictionary<string, List<string>>(StringComparer.Ordinal);
        foreach (var table in await ReadAsync($"SELECT n.nspname || '.' || c.relname FROM pg_class c JOIN pg_namespace n ON n.oid = c.relnamespace WHERE {ours} AND c.relkind = 'r'"))
        {
            var (schema, name) = (table[..table.IndexOf('.')], table[(table.IndexOf('.') + 1)..]);
            rows[table] = await ReadAsync($"SELECT to_jsonb(t)::text FROM \"{schema}\".\"{name}\" t ORDER BY 1");
        }
        var definitions = await ReadAsync($"""
            SELECT d FROM (
              SELECT format('column %s.%s.%s %s %s %s', n.nspname, c.relname, a.attname, format_type(a.atttypid, a.atttypmod), a.attnotnull, pg_get_expr(x.adbin, x.adrelid)) d
                FROM pg_attribute a JOIN pg_class c ON c.oid = a.attrelid JOIN pg_namespace n ON n.oid = c.relnamespace
                LEFT JOIN pg_attrdef x ON x.adrelid = a.attrelid AND x.adnum = a.attnum
               WHERE {ours} AND c.relkind = 'r' AND a.attnum > 0 AND NOT a.attisdropped
              UNION ALL
              SELECT format('constraint %s.%s %s', n.nspname, k.conname, pg_get_constraintdef(k.oid))
                FROM pg_constraint k JOIN pg_namespace n ON n.oid = k.connamespace WHERE {ours}
              UNION ALL
              SELECT 'index ' || pg_get_indexdef(i.indexrelid)
                FROM pg_index i JOIN pg_class c ON c.oid = i.indrelid JOIN pg_namespace n ON n.oid = c.relnamespace WHERE {ours}
              UNION ALL
              SELECT 'trigger ' || pg_get_triggerdef(t.oid)
                FROM pg_trigger t JOIN pg_class c ON c.oid = t.tgrelid JOIN pg_namespace n ON n.oid = c.relnamespace WHERE {ours} AND NOT t.tgisinternal
            ) all_definitions ORDER BY d COLLATE "C"
            """);
        Assert.Contains(definitions, d => d.StartsWith("constraint ", StringComparison.Ordinal) && d.Contains("FOREIGN KEY", StringComparison.Ordinal));
        return new(rows, definitions);
    }
}
