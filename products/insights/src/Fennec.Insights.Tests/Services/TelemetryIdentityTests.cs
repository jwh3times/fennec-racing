using System.Collections.Concurrent;
using System.IO.Compression;
using System.Text.Json;
using Fennec.Insights.Tests.Helpers;
using Microsoft.AspNetCore.Builder;
using Microsoft.AspNetCore.Hosting;
using Microsoft.AspNetCore.Http;
using Xunit;

namespace Fennec.Insights.Tests.Services;

/// <summary>The role name operators filter on, read from what the running API actually sends to a
/// stand-in collector on this machine.</summary>
[Collection(PostgreSqlCollection.Name)]
public sealed class TelemetryIdentityTests(PostgreSqlFixture postgres)
{
    [Fact]
    public async Task The_api_reports_itself_as_Fennec_Insights()
    {
        var ct = TestContext.Current.CancellationToken;
        var roles = new ConcurrentBag<string>();
        await using var collector = await TelemetryCollector.StartAsync(
            item => roles.Add(item.GetProperty("tags").GetProperty("ai.cloud.role").GetString()!), ct);
        await using var host = await OrdinaryApiHost.StartAsync(postgres, "fennec-telemetry", ct, new()
        {
            ["APPLICATIONINSIGHTS_CONNECTION_STRING"] =
                $"InstrumentationKey={Guid.NewGuid():D};IngestionEndpoint={collector.Urls.Single()}/",
            // The exporter's own usage reports would otherwise leave this machine.
            ["APPLICATIONINSIGHTS_STATSBEAT_DISABLED"] = "true",
        });

        using var response = await host.Client.GetAsync("/api/series", ct);
        await OrdinaryApiHost.WaitAsync(() => Task.FromResult(!roles.IsEmpty), ct);

        Assert.All(roles, role => Assert.Equal("Fennec.Insights.Api", role));
    }
}

internal static class TelemetryCollector
{
    internal static async Task<WebApplication> StartAsync(Action<JsonElement> receive, CancellationToken ct)
    {
        var builder = WebApplication.CreateSlimBuilder();
        builder.WebHost.UseUrls("http://127.0.0.1:0");
        var app = builder.Build();
        app.MapPost("/{**path}", async (HttpRequest request) =>
        {
            var gzip = request.Headers.ContentEncoding.ToString().Contains("gzip", StringComparison.OrdinalIgnoreCase);
            await using var body = gzip ? new GZipStream(request.Body, CompressionMode.Decompress) : request.Body;
            using var reader = new StreamReader(body);
            var items = 0;
            while (await reader.ReadLineAsync() is { } line)
            {
                if (line.Length == 0) continue;
                using var item = JsonDocument.Parse(line);
                receive(item.RootElement);
                items++;
            }
            return Results.Json(new { itemsReceived = items, itemsAccepted = items, errors = Array.Empty<object>() });
        });
        await app.StartAsync(ct);
        return app;
    }
}
