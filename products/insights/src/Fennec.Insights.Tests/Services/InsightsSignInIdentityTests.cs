using System.IdentityModel.Tokens.Jwt;
using System.Net;
using System.Net.Http.Headers;
using System.Net.Http.Json;
using System.Security.Claims;
using System.Text;
using Fennec.Insights.Api.Dtos;
using Fennec.Insights.Data;
using Fennec.Insights.Tests.Helpers;
using Microsoft.EntityFrameworkCore;
using Microsoft.IdentityModel.Tokens;
using Xunit;

namespace Fennec.Insights.Tests.Services;

/// <summary>
/// A returning User signs in afresh with the password they already have, through the actual API on
/// its default names (fennec-racing#38). What an ApexRacers browser still holds, an access token or
/// a device cookie, counts for nothing. Every name here is a literal, so a later rename fails.
/// </summary>
[Collection(PostgreSqlCollection.Name)]
public sealed class InsightsSignInIdentityTests(PostgreSqlFixture postgres)
{
    private const string Email = "returning@example.com";
    private const string DeviceCookie = "__Host-fennec_insights_device";

    // The names an ApexRacers deployment gave its access tokens and device cookie.
    private const string ApexRacersIssuer = "ApexRacers.Api";
    private const string ApexRacersAudience = "ApexRacers.Web";
    private const string ApexRacersDeviceCookie = "__Host-apexracers_device";

    private static CancellationToken Ct => TestContext.Current.CancellationToken;

    [Fact]
    public async Task An_existing_password_signs_in_afresh_and_an_ApexRacers_access_token_does_not()
    {
        await using var host = await OrdinaryApiHost.StartAsync(postgres, "insights-sign-in", Ct);
        var user = await SyntheticAccounts.CreateAsync(host.Options, Email);

        using var response = await host.LoginAsync(Email, SyntheticAccounts.Password, null, Ct);
        Assert.Equal(HttpStatusCode.OK, response.StatusCode);
        var session = (await response.Content.ReadFromJsonAsync<AuthResultDto>(Ct))!;
        var token = new JwtSecurityTokenHandler().ReadJwtToken(session.Token);
        Assert.Equal("Fennec.Insights.Api", token.Issuer);
        Assert.Equal("Fennec.Insights.Web", Assert.Single(token.Audiences));

        // The same User and signing key throughout, so only the names decide.
        Assert.Equal(HttpStatusCode.OK, await UseAsync(host, session.Token));
        Assert.Equal(HttpStatusCode.OK, await UseAsync(host, AccessToken(user, "Fennec.Insights.Api", "Fennec.Insights.Web")));
        Assert.Equal(HttpStatusCode.Unauthorized, await UseAsync(host, AccessToken(user, ApexRacersIssuer, ApexRacersAudience)));
        Assert.Equal(HttpStatusCode.Unauthorized, await UseAsync(host, AccessToken(user, ApexRacersIssuer, "Fennec.Insights.Web")));
        Assert.Equal(HttpStatusCode.Unauthorized, await UseAsync(host, AccessToken(user, "Fennec.Insights.Api", ApexRacersAudience)));

        // Nobody was made to reset anything: the stored credential is the one they arrived with.
        await using var db = new AppDbContext(host.Options);
        var stored = await db.Users.AsNoTracking().SingleAsync(u => u.Id == user.Id, Ct);
        Assert.Equal((user.PasswordHash, user.SecurityStamp), (stored.PasswordHash, stored.SecurityStamp));
    }

    [Fact]
    public async Task A_deployed_host_keeps_its_device_cookie_to_itself_and_ignores_the_ApexRacers_one()
    {
        // As deployed, where the cookie can be Secure. The mail drop exists only in Development.
        await using var host = await OrdinaryApiHost.StartAsync(postgres, "insights-device-cookie", Ct, new()
        {
            ["ASPNETCORE_ENVIRONMENT"] = "Production", ["DEV_MAIL_DROP_PATH"] = "",
        });
        await SyntheticAccounts.CreateAsync(host.Options, Email);

        var (device, attributes) = await SignInForDeviceAsync(host, cookie: null);
        // No Domain: the browser returns the cookie to this host only, never to a sibling or the old host.
        Assert.Equal(["httponly", "path=/", "samesite=strict", "secure"],
            attributes.Where(a => !a.StartsWith("expires=", StringComparison.Ordinal)).Order(StringComparer.Ordinal));

        // The same browser is recognised under the new name, and is a new browser under the old one.
        Assert.Equal(device, (await SignInForDeviceAsync(host, $"{DeviceCookie}={device}")).Device);
        Assert.NotEqual(device, (await SignInForDeviceAsync(host, $"{ApexRacersDeviceCookie}={device}")).Device);
    }

    private static async Task<HttpStatusCode> UseAsync(OrdinaryApiHost host, string accessToken)
    {
        using var request = new HttpRequestMessage(HttpMethod.Put, "/api/auth/theme") { Content = JsonContent.Create(new UpdateThemeRequest("dark")) };
        request.Headers.Authorization = new AuthenticationHeaderValue("Bearer", accessToken);
        using var response = await host.Client.SendAsync(request, Ct);
        return response.StatusCode;
    }

    private static string AccessToken(ApplicationUser user, string issuer, string audience) =>
        new JwtSecurityTokenHandler().WriteToken(new JwtSecurityToken(issuer, audience,
            [new Claim(JwtRegisteredClaimNames.Sub, user.Id.ToString())], expires: DateTime.UtcNow.AddMinutes(15),
            signingCredentials: new SigningCredentials(
                new SymmetricSecurityKey(Encoding.UTF8.GetBytes(OrdinaryApiHost.SigningKey)), SecurityAlgorithms.HmacSha256)));

    private static async Task<(string Device, string[] Attributes)> SignInForDeviceAsync(OrdinaryApiHost host, string? cookie)
    {
        using var request = new HttpRequestMessage(HttpMethod.Post, "/api/auth/login")
        {
            Content = JsonContent.Create(new LoginRequest(Email, SyntheticAccounts.Password)),
        };
        if (cookie is not null) request.Headers.Add("Cookie", cookie);
        using var response = await host.Client.SendAsync(request, Ct);
        Assert.Equal(HttpStatusCode.OK, response.StatusCode);
        var parts = Assert.Single(response.Headers.GetValues("Set-Cookie")).Split("; ");
        var pair = parts[0].Split('=', 2);
        Assert.Equal(DeviceCookie, pair[0]);
        return (pair[1], [.. parts[1..].Select(p => p.ToLowerInvariant())]);
    }
}
