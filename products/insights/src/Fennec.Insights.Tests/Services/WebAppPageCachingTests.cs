using System.Net;
using System.Net.Http.Headers;
using Fennec.Insights.Tests.Helpers;
using Xunit;

namespace Fennec.Insights.Tests.Services;

/// <summary>
/// A browser asks the server for a page of the web app every time it loads one, through the actual
/// API. The domain switch redirects those requests, so a page reused from the browser's cache would
/// keep a User at the old address (fennec-racing#52).
/// </summary>
[Collection(PostgreSqlCollection.Name)]
public sealed class WebAppPageCachingTests(PostgreSqlFixture postgres)
{
    private static CancellationToken Ct => TestContext.Current.CancellationToken;

    [Fact]
    public async Task Every_page_load_is_checked_with_the_server()
    {
        var webRoot = Directory.CreateTempSubdirectory("fennec-insights-web-root-");
        try
        {
            await File.WriteAllTextAsync(Path.Combine(webRoot.FullName, "index.html"), "<!doctype html><title>Synthetic</title>", Ct);
            await using var host = await OrdinaryApiHost.StartAsync(postgres, "web-page-caching", Ct,
                new() { ["ASPNETCORE_WEBROOT"] = webRoot.FullName });

            foreach (var page in new[] { "/", "/login", "/support?topic=laps" })
            {
                using var response = await host.Client.GetAsync(page, Ct);
                Assert.Equal(HttpStatusCode.OK, response.StatusCode);
                Assert.Equal("text/html", response.Content.Headers.ContentType?.MediaType);
                Assert.Equal("no-cache", response.Headers.CacheControl?.ToString());

                // The check costs no download while the page is unchanged.
                using var again = new HttpRequestMessage(HttpMethod.Get, page);
                again.Headers.IfNoneMatch.Add(Assert.IsType<EntityTagHeaderValue>(response.Headers.ETag));
                using var unchanged = await host.Client.SendAsync(again, Ct);
                Assert.Equal(HttpStatusCode.NotModified, unchanged.StatusCode);
            }
        }
        finally { webRoot.Delete(recursive: true); }
    }
}
