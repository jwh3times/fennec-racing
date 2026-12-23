using System.Security.Cryptography;
using System.Xml.Linq;
using Fennec.Insights.Api.Services;
using Microsoft.AspNetCore.DataProtection;
using Microsoft.AspNetCore.DataProtection.KeyManagement;
using Microsoft.AspNetCore.DataProtection.Repositories;
using Microsoft.Extensions.Configuration;
using Microsoft.Extensions.DependencyInjection;
using Xunit;

namespace Fennec.Insights.Tests.Services;

/// <summary>
/// What reading the old application name must not loosen (fennec-racing#38). The links themselves are
/// followed over HTTP in <see cref="ApexRacersAccountLinkTests"/>; here an ApexRacers process and the
/// API's real registration share one key ring in memory.
/// </summary>
public class AccountLinkProtectionTests
{
    private readonly SharedKeyRing keys = new();

    private ServiceProvider ApexRacers()
    {
        var services = new ServiceCollection();
        services.AddLogging();
        services.AddDataProtection().SetApplicationName("ApexRacers");
        services.PostConfigure<KeyManagementOptions>(o => o.XmlRepository = keys);
        return services.BuildServiceProvider();
    }

    private ServiceProvider Insights(bool generatesKeys = true)
    {
        var services = new ServiceCollection();
        services.AddLogging();
        services.AddInsightsDataProtection(new ConfigurationBuilder().Build());
        services.PostConfigure<KeyManagementOptions>(o =>
        {
            o.XmlRepository = keys;
            o.AutoGenerateKeys = generatesKeys;
        });
        return services.BuildServiceProvider();
    }

    private static IDataProtector Protector(ServiceProvider process, params string[] purposes) =>
        process.GetRequiredService<IDataProtectionProvider>().CreateProtector(purposes);

    [Fact]
    public void An_old_token_opens_only_for_the_whole_purpose_it_was_made_for()
    {
        using var apexRacers = ApexRacers();
        var token = Protector(apexRacers, "account link", "confirm").Protect("racer");

        using var insights = Insights();

        Assert.Equal("racer", Protector(insights, "account link", "confirm").Unprotect(token));
        Assert.Throws<CryptographicException>(() => Protector(insights, "account link", "reset").Unprotect(token));
        Assert.Throws<CryptographicException>(() => Protector(insights, "account link").Unprotect(token));
        Assert.Throws<CryptographicException>(() => Protector(insights, "something else", "confirm").Unprotect(token));
    }

    [Fact]
    public void A_new_token_is_never_made_under_the_old_name()
    {
        using var insights = Insights();
        var token = Protector(insights, "account link").Protect("racer");

        using var apexRacers = ApexRacers();

        Assert.Equal("racer", Protector(insights, "account link").Unprotect(token));
        Assert.Throws<CryptographicException>(() => Protector(apexRacers, "account link").Unprotect(token));
    }

    [Fact]
    public void Opening_an_old_token_never_adds_a_key()
    {
        using var apexRacers = ApexRacers();
        var token = Protector(apexRacers, "account link").Protect("racer");
        // Out of date, so a reader allowed to add keys would add one now.
        keys.ExpireAll();
        var before = keys.Count;

        using var insights = Insights(generatesKeys: false);

        Assert.Equal("racer", Protector(insights, "account link").Unprotect(token));
        Assert.Equal(before, keys.Count);
    }

    private sealed class SharedKeyRing : IXmlRepository
    {
        private readonly List<XElement> elements = [];

        public int Count => elements.Count;

        public IReadOnlyCollection<XElement> GetAllElements() => [.. elements.Select(e => new XElement(e))];

        public void StoreElement(XElement element, string friendlyName) => elements.Add(new XElement(element));

        public void ExpireAll()
        {
            Assert.NotEmpty(elements);
            foreach (var key in elements)
            {
                key.Element("activationDate")!.SetValue(DateTimeOffset.UtcNow.AddDays(-91));
                key.Element("expirationDate")!.SetValue(DateTimeOffset.UtcNow.AddDays(-1));
            }
        }
    }
}
