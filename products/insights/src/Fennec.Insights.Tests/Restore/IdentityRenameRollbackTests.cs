using System.Net;
using System.Net.Http.Headers;
using System.Net.Http.Json;
using Fennec.Insights.Api.Dtos;
using Fennec.Insights.Api.Services;
using Fennec.Insights.Core;
using Fennec.Insights.Core.Models;
using Fennec.Insights.Data;
using Fennec.Insights.Tests.Helpers;
using Fennec.Insights.Tests.Lifecycle;
using Microsoft.EntityFrameworkCore;
using Microsoft.EntityFrameworkCore.Infrastructure;
using Microsoft.EntityFrameworkCore.Migrations;
using Npgsql;
using Xunit;

namespace Fennec.Insights.Tests.Restore;

/// <summary>
/// The database and its application role can take the Fennec name and give it back without losing
/// anything (fennec-racing#36). A database holding rows from before provenance, carried up the real
/// migration chain, plus current accounts and consent, is renamed in place and restored from backup.
/// The API writes to the restored database before it takes back the old name. Every row, key,
/// constraint, index and migration record is compared, including the later writes.
/// </summary>
[Collection(PostgreSqlCollection.Name)]
public sealed class IdentityRenameRollbackTests(PostgreSqlFixture postgres)
{
    private const string RolePassword = "synthetic-role-password";
    private const string Returning = "returning@example.com";
    private const string Leaving = "leaving@example.com";
    private const string Bystander = "bystander@example.com";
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
        ApplicationUser returning, leaving, unverified, bystander;
        string confirmation;
        DriverScope scope;
        await using (var host = await OrdinaryApiHost.StartOverAsync(Connection(apexRacers), Ct))
        {
            returning = await SyntheticAccounts.CreateAsync(host.Options, Returning);
            leaving = await SyntheticAccounts.CreateAsync(host.Options, Leaving);
            unverified = await SyntheticAccounts.CreateAsync(host.Options, "unverified@example.com", confirmed: false);
            bystander = await SyntheticAccounts.CreateAsync(host.Options, Bystander);
            await SignInAsync(host, Bystander);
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
            await WaitForStartupPurgeAsync(host.Options);
        }
        await SeedRaceAndFollowAsync(Options(apexRacers), bystander.Id);
        var original = await CaptureAsync(apexRacers);
        Assert.All(RepresentativeTables, table => Assert.NotEmpty(original.Rows[table]));

        await RenameAsync(apexRacers, fennec);
        AssertSame(original, await CaptureAsync(fennec));

        await RecoverBackupAsync(fennec);
        var restored = await CaptureAsync(fennec);
        Assert.NotEqual(original.DatabaseOid, restored.DatabaseOid);
        AssertSame(original, restored);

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
        // Only these three accounts did anything. No other row in any table may have changed.
        string[] acted = [returning.Id.ToString(), leaving.Id.ToString(), unverified.Id.ToString()];
        Assert.All(original.Rows, table => Assert.Empty(
            table.Value.Where(row => !acted.Any(row.Contains)).Except(final.Rows[table.Key])));
        Assert.All(BystanderTables, table => Assert.Contains(final.Rows[table], row => row.Contains(bystander.Id.ToString())));
        Assert.Equal(original.Schema, final.Schema);
    }

    // Each must hold rows, or the comparison proves nothing about it.
    private static readonly string[] RepresentativeTables =
    [
        "identity.Users", "identity.Roles", "identity.UserRoles", "identity.RefreshTokens", "identity.KnownDevices", "identity.DataProtectionKeys",
        "iracing.DriverAuthorizationGrants", "iracing.DriverProofReceipts", "iracing.FieldExclusions", "iracing.ScopedRivals",
        "iracing.EvidenceCopyMarkers",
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

    // One account's links to what it owns: its role, session, device and Follow.
    private static readonly string[] BystanderTables =
        ["identity.Users", "identity.UserRoles", "identity.RefreshTokens", "identity.KnownDevices", "iracing.ScopedRivals"];

    private sealed record Identity(string Database, string Role);
    private sealed record Contents(SortedDictionary<string, List<string>> Rows, List<string> Schema, string DatabaseOid);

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

    /// <summary>Waits until the API has erased the legacy race and Follow, which it does soon after
    /// starting because nothing says where they came from. Stopping it sooner would leave that to a
    /// later start, in the middle of the comparison.</summary>
    private static async Task WaitForStartupPurgeAsync(DbContextOptions<AppDbContext> options)
    {
        using var deadline = CancellationTokenSource.CreateLinkedTokenSource(Ct);
        deadline.CancelAfter(TimeSpan.FromMinutes(1));
        await using var db = new AppDbContext(options);
        while (await db.Subsessions.IgnoreQueryFilters().AnyAsync(deadline.Token) || await db.Rivals.IgnoreQueryFilters().AnyAsync(deadline.Token))
            await Task.Delay(100, deadline.Token);
    }

    /// <summary>A race and a Follow the API keeps, written as tracked Demo evidence.</summary>
    private static async Task SeedRaceAndFollowAsync(DbContextOptions<AppDbContext> options, Guid followerId)
    {
        await using var db = new AppDbContext(options, new IRacingDataScope(DataProvenance.Demo));
        var writer = await SyntheticEvidenceWriter.OpenAsync(db, Ct);
        db.Subsessions.Add(new() { Id = -36, SeasonId = 20, TrackId = 30, WeekId = LegacyRestoreDataset.Week, OfficialSession = true, StartTime = DateTimeOffset.UtcNow });
        db.SubsessionResults.AddRange(Enumerable.Range(0, 3).Select(index => new SubsessionResult
        {
            SubsessionId = -36, CustId = 100001 + index, CarId = 40, CarClassId = 50, BestLapSeconds = 90 + index, FinishPosition = index,
        }));
        db.Rivals.Add(new() { Id = Guid.NewGuid(), UserId = followerId, RivalCustId = 100002, DisplayName = "Synthetic rival", CreatedAt = DateTimeOffset.UtcNow });
        await writer.SaveChangesAsync(Ct);
    }

    /// <summary>The rename an operator runs, with every client stopped. PostgreSQL refuses to rename a
    /// database that has a session, so this can't happen under a running API.</summary>
    private Task RenameAsync(Identity from, Identity to) => AdministerAsync(
        $"ALTER DATABASE \"{from.Database}\" RENAME TO \"{to.Database}\"",
        $"ALTER ROLE \"{from.Role}\" RENAME TO \"{to.Role}\"");

    // Retain the source separately. All subsequent writes and the rollback use the restored copy.
    private async Task RecoverBackupAsync(Identity identity)
    {
        var target = identity with { Database = "fennec_insights_restore_legacy_" + Guid.NewGuid().ToString("N") };
        await AdministerAsync($"ALTER DATABASE \"{identity.Database}\" RENAME TO \"{target.Database}\"");
        var connection = Connection(target);
        var backup = await PrimarySnapshot.CaptureAsync(postgres, connection, Ct);
        await AdministerAsync($"ALTER DATABASE \"{target.Database}\" RENAME TO \"fennec_insights_retained_{Guid.NewGuid():N}\"",
            $"CREATE DATABASE \"{target.Database}\" OWNER \"{target.Role}\"");
        await backup.RestoreAsync(postgres, connection, Ct);
        await AdministerAsync($"ALTER DATABASE \"{target.Database}\" RENAME TO \"{identity.Database}\"");
    }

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

    /// <summary>As the application role, reads every row, column, constraint, index, trigger and
    /// trigger function definition. Also requires that role to own every table.</summary>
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
        // A dump/reload can redistribute array casts and flatten nested AND expressions.
        // Let PostgreSQL reparse the affected checks on empty temporary copies before comparing.
        await using var normalize = new NpgsqlCommand("""
            DO $$
            DECLARE item record;
            BEGIN
              FOR item IN SELECT conrelid::regclass AS source, conname, pg_get_constraintdef(oid) AS definition
                            FROM pg_constraint WHERE contype = 'c' AND connamespace = 'iracing'::regnamespace
                             AND conname IN ('CK_ClassifiedPercentile_Selection', 'CK_EvidenceCopy_Clock')
              LOOP
                EXECUTE format('CREATE TEMP TABLE %I (LIKE %s, CONSTRAINT %I %s)',
                               item.conname, item.source, item.conname, item.definition);
              END LOOP;
            END $$;
            """, connection);
        await normalize.ExecuteNonQueryAsync(Ct);
        var definitions = await ReadAsync($"""
            SELECT d FROM (
              SELECT format('column %s.%s.%s %s %s %s', n.nspname, c.relname, a.attname, format_type(a.atttypid, a.atttypmod), a.attnotnull, pg_get_expr(x.adbin, x.adrelid)) d
                FROM pg_attribute a JOIN pg_class c ON c.oid = a.attrelid JOIN pg_namespace n ON n.oid = c.relnamespace
                LEFT JOIN pg_attrdef x ON x.adrelid = a.attrelid AND x.adnum = a.attnum
               WHERE {ours} AND c.relkind = 'r' AND a.attnum > 0 AND NOT a.attisdropped
              UNION ALL
              SELECT format('constraint %s.%s %s', n.nspname, k.conname, pg_get_constraintdef(coalesce(reparsed.oid, k.oid)))
                FROM pg_constraint k JOIN pg_namespace n ON n.oid = k.connamespace
                LEFT JOIN pg_constraint reparsed ON reparsed.connamespace = pg_my_temp_schema()
                    AND reparsed.conname = k.conname AND n.nspname = 'iracing'
               WHERE {ours}
              UNION ALL
              SELECT 'index ' || pg_get_indexdef(i.indexrelid)
                FROM pg_index i JOIN pg_class c ON c.oid = i.indrelid JOIN pg_namespace n ON n.oid = c.relnamespace WHERE {ours}
              UNION ALL
              SELECT 'trigger ' || pg_get_triggerdef(t.oid) || chr(10) || pg_get_functiondef(t.tgfoid)
                FROM pg_trigger t JOIN pg_class c ON c.oid = t.tgrelid JOIN pg_namespace n ON n.oid = c.relnamespace WHERE {ours} AND NOT t.tgisinternal
            ) all_definitions ORDER BY d COLLATE "C"
            """);
        Assert.Contains(definitions, d => d.StartsWith("constraint ", StringComparison.Ordinal) && d.Contains("FOREIGN KEY", StringComparison.Ordinal));
        return new(rows, definitions, Assert.Single(await ReadAsync("SELECT oid::text FROM pg_database WHERE datname = current_database()")));
    }
}
