using System.Net;
using System.Net.Http.Json;
using System.Text.Json;
using Azure;
using Azure.Communication.Email;
using Azure.Core.Pipeline;
using Fennec.Insights.Api.Services.Email;
using Microsoft.Extensions.Configuration;
using Microsoft.Extensions.Logging.Abstractions;
using Xunit;

namespace Fennec.Insights.Tests.Services;

public class AcsEmailSenderTests
{
    [Theory]
    [InlineData(null, "noreply@fennecracing.com")]
    [InlineData("sender@example.test", "sender@example.test")]
    public async Task SendAsync_RoutesAccountMailAndReplies(string? configuredSender, string expectedSender)
    {
        var handler = new LocalEmailService();
        using var http = new HttpClient(handler);
        var client = new EmailClient(new Uri("https://mail.example.test"),
            new AzureKeyCredential(Convert.ToBase64String(new byte[32])),
            new EmailClientOptions { Transport = new HttpClientTransport(http) });
        var config = new ConfigurationManager { ["ACS_SENDER_ADDRESS"] = configuredSender };
        var sender = new AcsEmailSender(client, config, NullLogger<AcsEmailSender>.Instance);

        await sender.SendAsync(new OutboundEmail("user@example.test", "Test User",
            "Account notice", "<p>Notice</p>", "Notice"), TestContext.Current.CancellationToken);

        var message = handler.Message;
        Assert.Equal(expectedSender, message.GetProperty("senderAddress").GetString());
        var recipients = message.GetProperty("recipients");
        var recipient = Assert.Single(recipients.GetProperty("to").EnumerateArray());
        Assert.Equal("user@example.test", recipient.GetProperty("address").GetString());
        Assert.False(recipients.TryGetProperty("cc", out var cc) && cc.GetArrayLength() > 0);
        Assert.False(recipients.TryGetProperty("bcc", out var bcc) && bcc.GetArrayLength() > 0);
        Assert.True(message.TryGetProperty("replyTo", out var replyTo), "Missing Reply-To on the Azure request");
        var reply = Assert.Single(replyTo.EnumerateArray());
        Assert.Equal("support@fennecracing.com", reply.GetProperty("address").GetString());
    }

    private sealed class LocalEmailService : HttpMessageHandler
    {
        public JsonElement Message { get; private set; }

        protected override async Task<HttpResponseMessage> SendAsync(HttpRequestMessage request, CancellationToken ct)
        {
            const string id = "b603b716-60fb-441e-8dc2-05896069680a";
            if (request.Method == HttpMethod.Post)
            {
                Message = await request.Content!.ReadFromJsonAsync<JsonElement>(ct);
                var accepted = new HttpResponseMessage(HttpStatusCode.Accepted)
                {
                    Content = JsonContent.Create(new { id, status = "Running" })
                };
                accepted.Headers.Add("Operation-Location", $"https://mail.example.test/emails/operations/{id}");
                accepted.Headers.Add("Retry-After", "0");
                return accepted;
            }

            Assert.Equal(HttpMethod.Get, request.Method);
            return new HttpResponseMessage(HttpStatusCode.OK)
            {
                Content = JsonContent.Create(new { id, status = "Succeeded" })
            };
        }
    }
}
