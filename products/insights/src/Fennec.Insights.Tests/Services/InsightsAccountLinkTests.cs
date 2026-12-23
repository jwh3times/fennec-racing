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
/// API restarts for the old address, and nothing a User was promised in between is lost.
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
