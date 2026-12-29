using System.Net;
using System.Net.Http.Json;
using Fennec.Insights.Api.Dtos;
using Fennec.Insights.Core.Models;
using Fennec.Insights.Data;
using Fennec.Insights.Tests.Helpers;
using Microsoft.EntityFrameworkCore;
using Npgsql;
using Xunit;

namespace Fennec.Insights.Tests.Services;

/// <summary>
/// Account links an ApexRacers build emailed keep working until they always expired, and not after,
/// to within ten minutes either way, through the actual API (fennec-racing#36). Links are made from literal
/// ApexRacers names by <see cref="ApexRacersAccountLinks"/>, so these fail if a rename strands a
/// link in someone's inbox. Links the Fennec Insights build emails keep the same limits, including
/// those sent from the old address before the domain switch, so the API here serves the new address
/// (fennec-racing#52). Each test keeps to the ten calls a minute the <c>auth</c> limiter allows.
/// </summary>
[Collection(PostgreSqlCollection.Name)]
public sealed class ApexRacersAccountLinkTests(PostgreSqlFixture postgres)
{
    // Confirmation, reset and address-change links last a day; a cancel link lasts until its request is due.
    private static readonly TimeSpan Day = TimeSpan.FromDays(1);
    private static readonly TimeSpan Grace = TimeSpan.FromDays(7);
    private static readonly TimeSpan Margin = TimeSpan.FromMinutes(10);
    private const string NewPassword = "AnotherPass5678!";
    private static readonly Dictionary<string, string> AfterTheSwitch = new() { ["APP_BASE_URL"] = "https://insights.fennecracing.com" };

    private static CancellationToken Ct => TestContext.Current.CancellationToken;

    [Theory]
    [InlineData("ApexRacers")]
    [InlineData("Fennec.Insights")]
    public async Task Outstanding_links_work_for_every_account_state_until_just_before_they_expire(string sentBy)
    {
        await using var host = await OrdinaryApiHost.StartAsync(postgres, "account-links-valid", Ct, AfterTheSwitch);
        using var links = new ApexRacersAccountLinks(host.Options, sentBy);
        var issuedAt = DateTimeOffset.UtcNow - Day + Margin;

        // Unverified: the confirmation link opens the account.
        var unverified = await SyntheticAccounts.CreateAsync(host.Options, "unverified@example.com", confirmed: false);
        Assert.Equal(HttpStatusCode.OK, await PostAsync(host, "confirm-email",
            new ConfirmEmailRequest(unverified.Id, links.EmailConfirmation(unverified, issuedAt))));
        Assert.Equal(HttpStatusCode.OK, await SignInAsync(host, "unverified@example.com"));

        // Active: the link applies the new address, and the existing password still signs in.
        var active = await SyntheticAccounts.CreateAsync(host.Options, "active@example.com");
        Assert.Equal(HttpStatusCode.OK, await PostAsync(host, "confirm-email-change",
            new ConfirmEmailChangeRequest(active.Id, "moved@example.com", links.EmailChange(active, "moved@example.com", issuedAt))));
        Assert.Equal(HttpStatusCode.OK, await SignInAsync(host, "moved@example.com"));

        // Locked out by failed attempts: a reset still works, and the new password signs in once the
        // lockout ends.
        var locked = await SyntheticAccounts.CreateAsync(host.Options, "locked@example.com");
        await LockOutAsync(host, locked.Id);
        Assert.Equal(HttpStatusCode.Unauthorized, await SignInAsync(host, "locked@example.com"));
        Assert.Equal(HttpStatusCode.OK, await PostAsync(host, "reset-password",
            new ResetPasswordRequest("locked@example.com", links.PasswordReset(locked, issuedAt), NewPassword)));
        await using (var db = new AppDbContext(host.Options))
            await db.SignInAddressFailures.ExecuteDeleteAsync(Ct);
        Assert.Equal(HttpStatusCode.OK, await SignInAsync(host, "locked@example.com", NewPassword));

        // Pending deletion: the link cancels with minutes of the seven days left.
        var leaving = await SyntheticAccounts.CreateAsync(host.Options, "leaving@example.com");
        var request = await RequestDeletionAsync(host, leaving.Id, dueAt: DateTimeOffset.UtcNow + Margin);
        Assert.Equal("cancelled", await CancelAsync(host, request, links.DeletionCancel(leaving, request.Id, request.RequestedAt)));
        Assert.Equal(HttpStatusCode.OK, await SignInAsync(host, "leaving@example.com"));
    }

    [Theory]
    [InlineData("ApexRacers")]
    [InlineData("Fennec.Insights")]
    public async Task Expired_links_change_nothing(string sentBy)
    {
        await using var host = await OrdinaryApiHost.StartAsync(postgres, "account-links-expired", Ct, AfterTheSwitch);
        using var links = new ApexRacersAccountLinks(host.Options, sentBy);
        var issuedAt = DateTimeOffset.UtcNow - Day - Margin;
        var unverified = await SyntheticAccounts.CreateAsync(host.Options, "unverified@example.com", confirmed: false);
        var active = await SyntheticAccounts.CreateAsync(host.Options, "active@example.com");
        var locked = await SyntheticAccounts.CreateAsync(host.Options, "locked@example.com");
        await LockOutAsync(host, locked.Id);
        var leaving = await SyntheticAccounts.CreateAsync(host.Options, "leaving@example.com");
        await using var gate = await HoldDueDeletionsAsync(host);
        var request = await RequestDeletionAsync(host, leaving.Id, dueAt: DateTimeOffset.UtcNow - Margin);
        var before = await AccountsAsync(host);

        Assert.Equal(HttpStatusCode.BadRequest, await PostAsync(host, "confirm-email",
            new ConfirmEmailRequest(unverified.Id, links.EmailConfirmation(unverified, issuedAt))));
        Assert.Equal(HttpStatusCode.BadRequest, await PostAsync(host, "confirm-email-change",
            new ConfirmEmailChangeRequest(active.Id, "moved@example.com", links.EmailChange(active, "moved@example.com", issuedAt))));
        Assert.Equal(HttpStatusCode.BadRequest, await PostAsync(host, "reset-password",
            new ResetPasswordRequest("active@example.com", links.PasswordReset(active, issuedAt), NewPassword)));
        Assert.Equal(HttpStatusCode.BadRequest, await PostAsync(host, "reset-password",
            new ResetPasswordRequest("locked@example.com", links.PasswordReset(locked, issuedAt), NewPassword)));
        Assert.Equal("expired", await CancelAsync(host, request, links.DeletionCancel(leaving, request.Id, request.RequestedAt)));

        Assert.Equal(before, await AccountsAsync(host));
        await using var db = new AppDbContext(host.Options);
        Assert.Null((await db.AccountDeletionRequests.SingleAsync(Ct)).CancelledAt);
    }

    [Fact]
    public async Task A_link_works_only_for_its_own_application_account_and_request()
    {
        await using var host = await OrdinaryApiHost.StartAsync(postgres, "fennec-insights-links-bound", Ct);
        using var links = new ApexRacersAccountLinks(host.Options);
        var now = DateTimeOffset.UtcNow;
        var unverified = await SyntheticAccounts.CreateAsync(host.Options, "unverified@example.com", confirmed: false);
        var other = await SyntheticAccounts.CreateAsync(host.Options, "other@example.com", confirmed: false);
        var request = await RequestDeletionAsync(host, other.Id, dueAt: now + Margin);
        var before = await AccountsAsync(host);

        Assert.Equal(HttpStatusCode.BadRequest, await PostAsync(host, "confirm-email", new ConfirmEmailRequest(
            unverified.Id, ApexRacersAccountLinks.ForeignEmailConfirmation(host.Options, unverified, now))));
        Assert.Equal(HttpStatusCode.BadRequest, await PostAsync(host, "confirm-email",
            new ConfirmEmailRequest(unverified.Id, links.EmailConfirmation(other, now))));
        Assert.Equal("invalid", await CancelAsync(host, request, links.DeletionCancel(other, Guid.NewGuid(), now)));

        Assert.Equal(before, await AccountsAsync(host));
    }

    private static async Task<HttpStatusCode> PostAsync<T>(OrdinaryApiHost host, string action, T body)
    {
        using var response = await host.Client.PostAsJsonAsync("/api/auth/" + action, body, Ct);
        return response.IsSuccessStatusCode ? HttpStatusCode.OK : response.StatusCode;
    }

    private static async Task<HttpStatusCode> SignInAsync(OrdinaryApiHost host, string email, string password = SyntheticAccounts.Password)
    {
        using var response = await host.LoginAsync(email, password, null, Ct);
        return response.StatusCode;
    }

    private static async Task<string> CancelAsync(OrdinaryApiHost host, AccountDeletionRequest request, string token)
    {
        using var response = await host.Client.PostAsJsonAsync("/api/auth/cancel-deletion-link", new CancelDeletionLinkRequest(request.Id, token), Ct);
        Assert.Equal(HttpStatusCode.OK, response.StatusCode);
        return (await response.Content.ReadFromJsonAsync<AccountDeletionLinkResultDto>(Ct))!.Outcome;
    }

    /// <summary>Everything a link could change about an account.</summary>
    private static async Task<List<(Guid, string?, string?, bool, string?, string?)>> AccountsAsync(OrdinaryApiHost host)
    {
        await using var db = new AppDbContext(host.Options);
        return [.. (await db.Users.AsNoTracking().OrderBy(u => u.Email).ToListAsync(Ct))
            .Select(u => (u.Id, u.Email, u.UserName, u.EmailConfirmed, u.PasswordHash, u.SecurityStamp))];
    }

    private static async Task LockOutAsync(OrdinaryApiHost host, Guid userId)
    {
        var now = DateTimeOffset.UtcNow;
        await using var db = new AppDbContext(host.Options);
        db.SignInAddressFailures.Add(new() { Id = Guid.NewGuid(), UserId = userId, IpAddress = "127.0.0.1", FailureCount = 5, WindowStartedAt = now, LastFailureAt = now });
        await db.SaveChangesAsync(Ct);
    }

    /// <summary>Keeps the API's own deletion pass from removing an overdue account while a test asks
    /// about its link, by holding the lock every pass takes (AccountDeletionCleanup's 634). It first
    /// waits for a pass already running. The lock ends with the connection.</summary>
    private static async Task<NpgsqlConnection> HoldDueDeletionsAsync(OrdinaryApiHost host)
    {
        var connection = new NpgsqlConnection(new NpgsqlConnectionStringBuilder(host.Connection) { Pooling = false }.ConnectionString);
        await connection.OpenAsync(Ct);
        await using var hold = new NpgsqlCommand("SELECT pg_advisory_lock(634)", connection);
        await hold.ExecuteNonQueryAsync(Ct);
        return connection;
    }

    private static async Task<AccountDeletionRequest> RequestDeletionAsync(OrdinaryApiHost host, Guid userId, DateTimeOffset dueAt)
    {
        var request = new AccountDeletionRequest { Id = Guid.NewGuid(), UserId = userId, RequestedAt = dueAt - Grace, DueAt = dueAt };
        await using var db = new AppDbContext(host.Options);
        db.AccountDeletionRequests.Add(request);
        await db.SaveChangesAsync(Ct);
        return request;
    }
}
