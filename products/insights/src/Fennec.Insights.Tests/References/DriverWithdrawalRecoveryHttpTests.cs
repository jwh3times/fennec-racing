using System.Net;
using System.Net.Http.Json;
using Fennec.Insights.Api.Dtos;
using Fennec.Insights.Core;
using Fennec.Insights.Core.Models;
using Fennec.Insights.Tests.Helpers;
using Microsoft.EntityFrameworkCore;
using Xunit;

namespace Fennec.Insights.Tests.References;

/// <summary>
/// A withdrawal cut off part way is finished by sending the same operation again, whichever host
/// answers (fennec-racing#53). Until then the server hides what it knows was withdrawn. The two hosts
/// share one database and one journal, as builds serving the old and the new address do.
/// </summary>
[Collection(PostgreSqlCollection.Name)]
public sealed class DriverWithdrawalRecoveryHttpTests(PostgreSqlFixture fixture)
{
    private static readonly Guid Withdrawing = ReferenceActors.Target;
    private static readonly Guid Bystander = ReferenceActors.Recipient;

    [Theory]
    [InlineData("journal-append-before", false)]
    [InlineData("journal-append-after", true)]
    [InlineData("journal-intent-recorded", true)]
    [InlineData("primary-closed", true)]
    [InlineData("journal-reconcile-after", true)]
    [InlineData("journal-completed", true)]
    public Task Interrupted_sharing_withdrawal_is_suppressed_once_recorded_and_finished_by_the_original_operation(string boundary, bool recorded) =>
        ReferenceTopology.Run(fixture, "browser-withdrawal-interrupted-" + boundary, async test =>
        {
            var started = DriverAuthorizationPolicy.DurableTime(DateTimeOffset.UtcNow.AddSeconds(5));
            var retried = started.AddHours(1);
            var later = started.AddHours(2);
            await test.Time(started);
            Assert.True(await SharingVisibleAsync(test, "shared-before"));
            var before = await GrantAsync(test, Withdrawing);
            var bystander = await GrantAsync(test, Bystander);

            var id = Guid.NewGuid();
            await test.Control("fault/" + boundary);
            using (var interrupted = await WithdrawAsync(test, Withdrawing, id, "sharing"))
                Assert.False(interrupted.IsSuccessStatusCode);
            await test.Control("clear/" + boundary);

            // The other host hides it as soon as the journal has it. Before that nothing on the server
            // can: only the browser that asked knows, which is why it keeps its own record.
            Assert.Equal(!recorded, await SharingVisibleAsync(test, "shared-interrupted", secondHost: true));
            Assert.True(await PersonalVisibleAsync(test, Withdrawing, "personal-interrupted", secondHost: true));

            await test.Time(retried);
            if (recorded)
            {
                using var otherScope = await WithdrawAsync(test, Withdrawing, id, "personal", secondHost: true);
                AssertRefused(otherScope);
                using var otherUser = await WithdrawAsync(test, Bystander, id, "sharing", secondHost: true);
                AssertRefused(otherUser);
                Assert.True(await PersonalVisibleAsync(test, Withdrawing, "personal-refused", secondHost: true));
            }

            var finished = await RecordedAsync(await WithdrawAsync(test, Withdrawing, id, "sharing", secondHost: true), test);
            Assert.Equal((id, recorded ? started : retried), (finished.OperationId, finished.OriginalLossAt));
            Assert.False(await SharingVisibleAsync(test, "shared-finished"));
            Assert.True(await PersonalVisibleAsync(test, Withdrawing, "personal-finished"));
            var sharingClosed = await GrantAsync(test, Withdrawing);
            Assert.Equal((before.PersonalConsentVersion, (string?)null), (sharingClosed.PersonalConsentVersion, sharingClosed.SharingConsentVersion));
            Assert.Equal((null, finished.OriginalLossAt), (sharingClosed.PersonalClosedAt, sharingClosed.SharingClosedAt));

            // Withdrawing personal consent later adds to the history and leaves the first entry alone.
            await test.Time(later);
            var second = Guid.NewGuid();
            await RecordedAsync(await WithdrawAsync(test, Withdrawing, second, "personal"), test);
            var replayed = await RecordedAsync(await WithdrawAsync(test, Withdrawing, id, "sharing"), test);
            Assert.Equal(finished.OriginalLossAt, replayed.OriginalLossAt);
            Assert.False(await PersonalVisibleAsync(test, Withdrawing, "personal-withdrawn"));
            var closed = await GrantAsync(test, Withdrawing);
            Assert.Equal(((string?)null, (string?)null), (closed.PersonalConsentVersion, closed.SharingConsentVersion));
            Assert.Equal((later, finished.OriginalLossAt), (closed.PersonalClosedAt, closed.SharingClosedAt));
            Assert.Equal(
                [(id, DriverLifecycleKind.WithdrawSharing, finished.OriginalLossAt), (second, DriverLifecycleKind.WithdrawPersonal, later)],
                await HistoryAsync(test));

            Assert.True(await PersonalVisibleAsync(test, Bystander, "bystander"));
            Assert.Equivalent(bystander, await GrantAsync(test, Bystander), strict: true);
        });

    [Fact]
    public Task Retrying_a_finished_withdrawal_leaves_consent_given_since_then_alone() =>
        ReferenceTopology.Run(fixture, "browser-withdrawal-late-retry", async test =>
        {
            var id = Guid.NewGuid();
            var first = await RecordedAsync(await WithdrawAsync(test, Withdrawing, id, "sharing"), test);
            Assert.False(await SharingVisibleAsync(test, "shared-withdrawn"));
            var clock = new ReferenceClock();
            clock.Set(DateTimeOffset.UtcNow.AddSeconds(5));
            await test.Grant(Withdrawing, clock);
            await test.Time(clock.GetUtcNow());
            Assert.True(await SharingVisibleAsync(test, "shared-again"));
            var again = await GrantAsync(test, Withdrawing);

            // The browser never heard the first answer, so it still asks for the same operation.
            var late = await RecordedAsync(await WithdrawAsync(test, Withdrawing, id, "sharing", secondHost: true), test);

            Assert.Equal(first.OriginalLossAt, late.OriginalLossAt);
            Assert.True(await SharingVisibleAsync(test, "shared-still"));
            Assert.Equivalent(again, await GrantAsync(test, Withdrawing), strict: true);
            Assert.Equal([(id, DriverLifecycleKind.WithdrawSharing, first.OriginalLossAt)], await HistoryAsync(test));
        });

    private static async Task<HttpResponseMessage> WithdrawAsync(ReferenceTopology test, Guid user, Guid operation, string scope, bool secondHost = false)
    {
        using var request = new HttpRequestMessage(HttpMethod.Post, "/api/drivers/privacy/withdrawal")
        {
            Content = JsonContent.Create(new { operationId = operation, scope }),
        };
        request.Headers.Authorization = new("Bearer", ReferenceActors.Token(user));
        return await (secondHost ? test.Second : test.First).Client.SendAsync(request, test.Token);
    }

    /// <summary>Turned away on purpose, not by an unrelated failure.</summary>
    private static void AssertRefused(HttpResponseMessage response) =>
        Assert.True(response.StatusCode is HttpStatusCode.BadRequest or HttpStatusCode.ServiceUnavailable, response.StatusCode.ToString());

    private static async Task<DriverWithdrawalDto> RecordedAsync(HttpResponseMessage response, ReferenceTopology test)
    {
        using (response)
        {
            Assert.Equal(HttpStatusCode.OK, response.StatusCode);
            var body = (await response.Content.ReadFromJsonAsync<DriverWithdrawalDto>(test.Token))!;
            Assert.True(body.WithdrawalRecorded);
            return body;
        }
    }

    /// <summary>Whether the other User is shown the withdrawing User's Driver.</summary>
    private static Task<bool> SharingVisibleAsync(ReferenceTopology test, string read, bool secondHost = false) =>
        VisibleAsync(test, "/api/drivers/scoped/discovery", "Synthetic Reference Driver", Bystander, read, secondHost);

    private static Task<bool> PersonalVisibleAsync(ReferenceTopology test, Guid user, string read, bool secondHost = false) =>
        VisibleAsync(test, "/api/drivers/scoped/personal",
            user == Withdrawing ? "Synthetic Reference Driver" : "Synthetic Reference Owner", user, read, secondHost);

    private static async Task<bool> VisibleAsync(ReferenceTopology test, string path, string name, Guid user, string read, bool secondHost)
    {
        using var response = await test.Request(path, read, actor: user, secondHost: secondHost);
        var body = await response.Content.ReadAsStringAsync(test.Token);
        if (response.StatusCode == HttpStatusCode.ServiceUnavailable)
        {
            Assert.DoesNotContain(name, body);
            return false;
        }
        Assert.Equal(HttpStatusCode.OK, response.StatusCode);
        await test.Wait(read, "checkpointed", secondHost);
        return body.Contains(name, StringComparison.Ordinal);
    }

    private static async Task<DriverAuthorizationGrant> GrantAsync(ReferenceTopology test, Guid user)
    {
        await using var db = test.Db();
        return await db.DriverAuthorizationGrants.AsNoTracking().SingleAsync(g => g.UserId == user, test.Token);
    }

    private static async Task<List<(Guid, DriverLifecycleKind, DateTimeOffset)>> HistoryAsync(ReferenceTopology test)
    {
        await using var db = test.Db();
        var operations = await db.DriverLifecycleOperations.AsNoTracking().OrderBy(o => o.OriginalLossAt).ToListAsync(test.Token);
        return [.. operations.Select(o => (o.Id, o.Kind, o.OriginalLossAt))];
    }
}
