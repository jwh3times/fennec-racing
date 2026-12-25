using System.Net;
using System.Net.Http.Headers;
using System.Net.Http.Json;
using System.Text.Json;
using System.Text.RegularExpressions;
using Fennec.Insights.Api.Dtos;
using Fennec.Insights.Api.Services.Email;
using Fennec.Insights.Data;
using Fennec.Insights.Tests.Helpers;
using Microsoft.EntityFrameworkCore;
using Xunit;

namespace Fennec.Insights.Tests.Services;

/// <summary>
/// Links the API emails under its new names, and the recovery case: the app has been serving from
/// its new address and routing goes back to the old one (fennec-racing#38). The database stays, the
/// API restarts for the old address, and nothing a User was promised in between is lost. Nor is any
/// restriction on an account loosened, or its deadline moved, by either change of address or by
/// signing in again (fennec-racing#52).
/// <see cref="ApexRacersAccountLinkTests"/> covers links from before the change.
/// </summary>
[Collection(PostgreSqlCollection.Name)]
public sealed partial class InsightsAccountLinkTests(PostgreSqlFixture postgres)
{
    private const string NewAddress = "https://insights.fennecracing.com";
    private const string OldAddress = "https://apexracers.gg";
    private const string NewPassword = "AnotherPass5678!";
    private const string DefaultProtector = "DataProtectorTokenProvider";
    private static CancellationToken Ct => TestContext.Current.CancellationToken;

    [Fact]
    public async Task Links_and_writes_from_the_new_address_survive_routing_going_back_to_the_old_one()
    {
        string connection;
        ApplicationUser waiting;
        Link confirm, reset, change, cancel;
        DateTimeOffset dueAt;
        await using (var host = await OrdinaryApiHost.StartAsync(postgres, "insights-links-new", Ct, Serving(NewAddress)))
        {
            connection = host.Connection;
            waiting = await SyntheticAccounts.CreateAsync(host.Options, "waiting@example.com", confirmed: false);
            foreach (var email in new[] { "forgetful@example.com", "moving@example.com", "leaving@example.com", "settled@example.com" })
                await SyntheticAccounts.CreateAsync(host.Options, email);

            await PostAsync(host, "register", new RegisterRequest("joining@example.com", SyntheticAccounts.Password));
            confirm = await SentAsync(host, "joining@example.com", "/verify-email");
            await PostAsync(host, "forgot-password", new ForgotPasswordRequest("forgetful@example.com"));
            reset = await SentAsync(host, "forgetful@example.com", "/reset-password");
            await PostAsync(host, "request-email-change", new RequestEmailChangeRequest("moved@example.com", SyntheticAccounts.Password),
                await SignInAsync(host, "moving@example.com"));
            change = await SentAsync(host, "moved@example.com", "/verify-email");
            await PostAsync(host, "request-deletion", new RequestAccountDeletionRequest(SyntheticAccounts.Password, "leaving@example.com"),
                await SignInAsync(host, "leaving@example.com"));
            cancel = await SentAsync(host, "leaving@example.com", "/cancel-deletion");

            foreach (var (link, protector) in new[] { (confirm, DefaultProtector), (reset, DefaultProtector), (change, DefaultProtector), (cancel, "AccountDeletionCancel") })
            {
                Assert.Equal(NewAddress, link.Address);
                Assert.True(ApexRacersAccountLinks.Opens(host.Options, "Fennec.Insights", protector, link["token"]));
                Assert.False(ApexRacersAccountLinks.Opens(host.Options, "ApexRacers", protector, link["token"]));
            }

            // A choice already completed at the new address.
            await PostAsync(host, "forgot-password", new ForgotPasswordRequest("settled@example.com"));
            var settled = await SentAsync(host, "settled@example.com", "/reset-password");
            await PostAsync(host, "reset-password", new ResetPasswordRequest("settled@example.com", settled["token"], NewPassword));
            dueAt = await DueAtAsync(host);
        }

        await using var reverted = await OrdinaryApiHost.StartOverAsync(connection, Ct, Serving(OldAddress));

        await SignInAsync(reverted, "settled@example.com", NewPassword);
        using (var refused = await reverted.LoginAsync("settled@example.com", SyntheticAccounts.Password, null, Ct))
            Assert.Equal(HttpStatusCode.Unauthorized, refused.StatusCode);

        // Still pending, with the deadline it was given: neither the move nor the return restarts it.
        using (var pending = await reverted.LoginAsync("leaving@example.com", SyntheticAccounts.Password, null, Ct))
            Assert.Equal(HttpStatusCode.Conflict, pending.StatusCode);
        Assert.Equal(dueAt, await DueAtAsync(reverted));

        await PostAsync(reverted, "confirm-email", new ConfirmEmailRequest(Guid.Parse(confirm["userId"]), confirm["token"]));
        await SignInAsync(reverted, "joining@example.com");
        await PostAsync(reverted, "reset-password", new ResetPasswordRequest("forgetful@example.com", reset["token"], NewPassword));
        await SignInAsync(reverted, "forgetful@example.com", NewPassword);
        await PostAsync(reverted, "confirm-email-change",
            new ConfirmEmailChangeRequest(Guid.Parse(change["userId"]), change["email"], change["token"]));
        await SignInAsync(reverted, "moved@example.com");
        using (var response = await reverted.Client.PostAsJsonAsync("/api/auth/cancel-deletion-link",
            new CancelDeletionLinkRequest(Guid.Parse(cancel["request"]), cancel["token"]), Ct))
            Assert.Equal("cancelled", (await response.Content.ReadFromJsonAsync<AccountDeletionLinkResultDto>(Ct))!.Outcome);
        await SignInAsync(reverted, "leaving@example.com");

        // A link from before either move is still good, and new mail names the address in use.
        using (var links = new ApexRacersAccountLinks(reverted.Options))
            await PostAsync(reverted, "confirm-email", new ConfirmEmailRequest(waiting.Id,
                links.EmailConfirmation(waiting, DateTimeOffset.UtcNow.AddHours(-23))));
        await SignInAsync(reverted, "waiting@example.com");
        await PostAsync(reverted, "forgot-password", new ForgotPasswordRequest("waiting@example.com"));
        Assert.Equal(OldAddress, (await SentAsync(reverted, "waiting@example.com", "/reset-password")).Address);
    }

    [Fact]
    public async Task Restrictions_and_deadlines_hold_through_the_move_to_the_new_address_and_back()
    {
        string connection;
        Link confirm, notice, keep;
        AuthResultDto ended;
        DateTimeOffset dueAt;
        await using (var host = await OrdinaryApiHost.StartAsync(postgres, "insights-move-old", Ct, Serving(OldAddress)))
        {
            connection = host.Connection;
            foreach (var email in new[] { "guessed@example.com", "leaving@example.com", "staying@example.com", "gone@example.com" })
                await SyntheticAccounts.CreateAsync(host.Options, email);
            await PostAsync(host, "register", new RegisterRequest("joining@example.com", SyntheticAccounts.Password));
            confirm = await SentAsync(host, "joining@example.com", "/verify-email");

            for (var attempt = 0; attempt < 5; attempt++)
                Assert.Equal(HttpStatusCode.Unauthorized, await TryAsync(host, "guessed@example.com", "WrongPass1234!"));
            notice = await SentAsync(host, "guessed@example.com", "/forgot-password");

            ended = await RequestDeletionAsync(host, "leaving@example.com");
            dueAt = await PendingUntilAsync(host, "leaving@example.com");
            Assert.InRange(dueAt - DateTimeOffset.UtcNow, TimeSpan.FromDays(7) - TimeSpan.FromMinutes(5), TimeSpan.FromDays(7));
            await RequestDeletionAsync(host, "staying@example.com");
            keep = await SentAsync(host, "staying@example.com", "/cancel-deletion");
            await RequestDeletionAsync(host, "gone@example.com");
        }

        await using (var moved = await OrdinaryApiHost.StartOverAsync(connection, Ct, Serving(NewAddress)))
        {
            // Unverified: refused until the link sent from the old address is followed.
            Assert.Equal(HttpStatusCode.Unauthorized, await TryAsync(moved, "joining@example.com"));
            await PostAsync(moved, "confirm-email", new ConfirmEmailRequest(Guid.Parse(confirm["userId"]), confirm["token"]));
            await SignInAsync(moved, "joining@example.com");

            // Locked: the right password is still refused. The notice carries no token, only the way
            // to ask for a reset, which now arrives from the new address.
            Assert.Equal(HttpStatusCode.Unauthorized, await TryAsync(moved, "guessed@example.com"));
            Assert.Equal((OldAddress, ""), (notice.Address, notice.Uri.Query));
            await PostAsync(moved, "forgot-password", new ForgotPasswordRequest("guessed@example.com"));
            var reset = await SentAsync(moved, "guessed@example.com", "/reset-password");
            Assert.Equal(NewAddress, reset.Address);
            await PostAsync(moved, "reset-password", new ResetPasswordRequest("guessed@example.com", reset["token"], NewPassword));
            Assert.Equal(HttpStatusCode.Unauthorized, await TryAsync(moved, "guessed@example.com", NewPassword));

            // Pending deletion: signing in again, and asking again, leave the one deadline alone.
            await AssertStillLeavingAsync(moved, ended, dueAt);

            using var kept = await moved.Client.PostAsJsonAsync("/api/auth/cancel-deletion-link",
                new CancelDeletionLinkRequest(Guid.Parse(keep["request"]), keep["token"]), Ct);
            Assert.Equal("cancelled", (await kept.Content.ReadFromJsonAsync<AccountDeletionLinkResultDto>(Ct))!.Outcome);
        }

        // One deletion falls due while the address changes back.
        await using (var db = new AppDbContext(new DbContextOptionsBuilder<AppDbContext>().UseNpgsql(connection).Options))
        {
            var gone = await db.Users.Where(u => u.Email == "gone@example.com").Select(u => u.Id).SingleAsync(Ct);
            Assert.Equal(1, await db.AccountDeletionRequests.Where(r => r.UserId == gone).ExecuteUpdateAsync(
                u => u.SetProperty(r => r.RequestedAt, r => r.RequestedAt.AddDays(-7)).SetProperty(r => r.DueAt, r => r.DueAt.AddDays(-7)), Ct));
        }

        await using var reverted = await OrdinaryApiHost.StartOverAsync(connection, Ct, Serving(OldAddress));

        await AssertStillLeavingAsync(reverted, ended, dueAt);
        await SignInAsync(reverted, "staying@example.com");
        await SignInAsync(reverted, "joining@example.com");
        await OrdinaryApiHost.WaitAsync(async () => await TryAsync(reverted, "gone@example.com") == HttpStatusCode.Unauthorized, Ct);

        // The lockout outlasts both moves, then ends when its fifteen minutes are up.
        Assert.Equal(HttpStatusCode.Unauthorized, await TryAsync(reverted, "guessed@example.com", NewPassword));
        await using (var db = new AppDbContext(reverted.Options))
            Assert.Equal(1, await db.SignInAddressFailures.Where(f => f.FailureCount >= 5).ExecuteUpdateAsync(
                u => u.SetProperty(f => f.WindowStartedAt, f => f.WindowStartedAt.AddMinutes(-15)), Ct));
        await SignInAsync(reverted, "guessed@example.com", NewPassword);
    }

    private static async Task<HttpStatusCode> TryAsync(OrdinaryApiHost host, string email, string password = SyntheticAccounts.Password)
    {
        using var response = await host.LoginAsync(email, password, null, Ct);
        return response.StatusCode;
    }

    /// <summary>Signs in and asks for the account's deletion, returning the session that ends.</summary>
    private static async Task<AuthResultDto> RequestDeletionAsync(OrdinaryApiHost host, string email)
    {
        using var response = await host.LoginAsync(email, SyntheticAccounts.Password, null, Ct);
        var session = (await response.Content.ReadFromJsonAsync<AuthResultDto>(Ct))!;
        await PostAsync(host, "request-deletion", new RequestAccountDeletionRequest(SyntheticAccounts.Password, email), session.Token);
        return session;
    }

    /// <summary>The deadline a correct sign-in to a pending account is told, instead of a session.</summary>
    private static async Task<DateTimeOffset> PendingUntilAsync(OrdinaryApiHost host, string email)
    {
        using var response = await host.LoginAsync(email, SyntheticAccounts.Password, null, Ct);
        Assert.Equal(HttpStatusCode.Conflict, response.StatusCode);
        return (await response.Content.ReadFromJsonAsync<PendingDeletionDto>(Ct))!.DeletionDueAt;
    }

    private static async Task AssertStillLeavingAsync(OrdinaryApiHost host, AuthResultDto ended, DateTimeOffset dueAt)
    {
        Assert.Equal(dueAt, await PendingUntilAsync(host, "leaving@example.com"));
        await PostAsync(host, "request-deletion", new RequestAccountDeletionRequest(SyntheticAccounts.Password, "leaving@example.com"), ended.Token);
        Assert.Equal(dueAt, await PendingUntilAsync(host, "leaving@example.com"));
        using var refresh = await host.Client.PostAsJsonAsync("/api/auth/refresh", new RefreshRequest(ended.RefreshToken!), Ct);
        Assert.Equal(HttpStatusCode.Unauthorized, refresh.StatusCode);
    }

    // The default limit, ten calls a minute, is far below what this conversation makes.
    private static Dictionary<string, string> Serving(string address) =>
        new() { ["APP_BASE_URL"] = address, ["AUTH_RATE_LIMIT_PERMIT_PER_MINUTE"] = "1000" };

    private static async Task PostAsync<T>(OrdinaryApiHost host, string action, T body, string? accessToken = null)
    {
        using var request = new HttpRequestMessage(HttpMethod.Post, "/api/auth/" + action) { Content = JsonContent.Create(body) };
        if (accessToken is not null) request.Headers.Authorization = new AuthenticationHeaderValue("Bearer", accessToken);
        using var response = await host.Client.SendAsync(request, Ct);
        Assert.True(response.IsSuccessStatusCode, $"{action}: {(int)response.StatusCode}");
    }

    private static async Task<string> SignInAsync(OrdinaryApiHost host, string email, string password = SyntheticAccounts.Password)
    {
        using var response = await host.LoginAsync(email, password, null, Ct);
        Assert.Equal(HttpStatusCode.OK, response.StatusCode);
        return (await response.Content.ReadFromJsonAsync<AuthResultDto>(Ct))!.Token;
    }

    private static async Task<DateTimeOffset> DueAtAsync(OrdinaryApiHost host)
    {
        await using var db = new AppDbContext(host.Options);
        return (await db.AccountDeletionRequests.AsNoTracking().SingleAsync(Ct)).DueAt;
    }

    /// <summary>The link to <paramref name="path"/> in the mail sent to <paramref name="email"/>.</summary>
    private static async Task<Link> SentAsync(OrdinaryApiHost host, string email, string path)
    {
        Link? found = null;
        await OrdinaryApiHost.WaitAsync(() =>
        {
            found = Directory.GetFiles(host.MailDrop, "*.json").Select(Read).OfType<DroppedEmail>()
                .Where(m => m.To == email)
                .SelectMany(m => Urls().Matches(m.TextBody).Select(u => new Link(new Uri(u.Value))))
                .SingleOrDefault(l => l.Path == path);
            return Task.FromResult(found is not null);
        }, Ct);
        return found!;
    }

    // The API may still be writing the newest file; the next poll reads it whole.
    private static DroppedEmail? Read(string file)
    {
        try { return JsonSerializer.Deserialize<DroppedEmail>(File.ReadAllText(file), JsonSerializerOptions.Web); }
        catch (Exception ex) when (ex is JsonException or IOException) { return null; }
    }

    [GeneratedRegex(@"https://\S+")]
    private static partial Regex Urls();

    private sealed record Link(Uri Uri)
    {
        public string Address => Uri.GetLeftPart(UriPartial.Authority);
        public string Path => Uri.AbsolutePath;
        public string this[string name] => System.Web.HttpUtility.ParseQueryString(Uri.Query)[name]!;
    }
}
