using System.Collections.Concurrent;
using System.Diagnostics;
using System.Text.Json;
using Fennec.Insights.Ingestion;
using Fennec.Insights.Tests.Services;
using Xunit;

namespace Fennec.Insights.Tests.Ingestion;

public class FixtureCommandTests
{
    [Fact]
    public async Task ExportsOneSyntheticCompletionUnderTheWorkerRoleBeforeExit()
    {
        var events = new ConcurrentBag<JsonElement>();
        await using var collector = await TelemetryCollector.StartAsync(
            item => events.Add(item.Clone()), TestContext.Current.CancellationToken);
        var connection = $"InstrumentationKey={Guid.NewGuid():D};IngestionEndpoint={collector.Urls.Single()}/";
        var (code, output) = await RunAsync(telemetry: connection);
        Assert.Equal(0, code);
        Assert.Equal("Synthetic active seasons: 501,503", output);
        var item = Assert.Single(events);
        Assert.Equal("Fennec.Insights.Ingestion", item.GetProperty("tags").GetProperty("ai.cloud.role").GetString());
        Assert.Equal("Synthetic ingestion fixture completed", item.GetProperty("data")
            .GetProperty("baseData").GetProperty("message").GetString());
    }

    [Theory]
    [InlineData("synthetic-sentinel")]
    [InlineData("   ")]
    public async Task RehearsalTelemetryWithoutFixtureCannotStartTheScheduler(string setting)
    {
        var (code, output) = await RunAsync(command: "--other", telemetry: setting);
        Assert.Equal(2, code);
        Assert.Equal("Run --fixture alone without live configuration.", output);
    }

    [Theory]
    [InlineData(null)]
    [InlineData("   ")]
    public async Task SelectsOnlyActiveSyntheticSeasonsAndExits(string? telemetry)
    {
        var (code, output) = await RunAsync(telemetry: telemetry);
        Assert.Equal(0, code);
        Assert.Equal("Synthetic active seasons: 501,503", output);
    }

    [Theory]
    [InlineData("AZURE_KEY_VAULT_URL")]
    [InlineData("DATABASE_CONNECTION_STRING")]
    [InlineData("IRACING_CLIENT_SECRET")]
    [InlineData("IRACING_USERNAME")]
    [InlineData("IRACING_PASSWORD")]
    [InlineData("IRACING_CLIENT_ID")]
    [InlineData("INGESTION_INTERVAL_MINUTES")]
    [InlineData("APPLICATIONINSIGHTS_CONNECTION_STRING")]
    [InlineData("ACS_CONNECTION_STRING")]
    [InlineData(null, "--other")]
    [InlineData(null, "--fixture", "--other")]
    [InlineData(null, null, "--fixture=true")]
    [InlineData(null, null, "--FIXTURE")]
    public async Task RejectsMixedConfiguration(string? setting, string? extra = null, string command = "--fixture")
    {
        var (code, output) = await RunAsync(setting, extra, command);
        Assert.Equal(2, code);
        Assert.Equal("Run --fixture alone without live configuration.", output);
    }

    private static async Task<(int Code, string Output)> RunAsync(
        string? setting = null, string? extra = null, string command = "--fixture", string? telemetry = null)
    {
        // Project references in the test output share the test host's framework dependencies.
        var tests = typeof(FixtureCommandTests).Assembly.Location;
        var start = new ProcessStartInfo("dotnet")
        {
            UseShellExecute = false,
            RedirectStandardOutput = true,
            RedirectStandardError = true,
            ArgumentList =
            {
                "exec", "--runtimeconfig", Path.ChangeExtension(tests, "runtimeconfig.json"),
                "--depsfile", Path.ChangeExtension(tests, "deps.json"),
                typeof(Worker).Assembly.Location, command,
            },
        };
        start.Environment.Clear();
        start.Environment["PATH"] = Environment.GetEnvironmentVariable("PATH");
        start.Environment["SystemRoot"] = Environment.GetEnvironmentVariable("SystemRoot");
        if (setting != null) start.Environment[setting] = "synthetic-sentinel";
        if (telemetry != null) start.Environment["FENNEC_FIXTURE_TELEMETRY"] = telemetry;
        if (extra != null) start.ArgumentList.Add(extra);
        using var process = Process.Start(start)!;
        using var timeout = CancellationTokenSource.CreateLinkedTokenSource(TestContext.Current.CancellationToken);
        timeout.CancelAfter(TimeSpan.FromSeconds(15));
        try
        {
            var stdout = process.StandardOutput.ReadToEndAsync(timeout.Token);
            var stderr = process.StandardError.ReadToEndAsync(timeout.Token);
            await process.WaitForExitAsync(timeout.Token);
            return (process.ExitCode, (await stdout + await stderr).Trim());
        }
        finally
        {
            if (!process.HasExited) process.Kill(entireProcessTree: true);
        }
    }
}
