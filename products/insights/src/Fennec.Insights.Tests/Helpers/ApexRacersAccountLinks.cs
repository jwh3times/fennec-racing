using System.Security.Cryptography;
using Fennec.Insights.Data;
using Microsoft.AspNetCore.DataProtection;
using Microsoft.EntityFrameworkCore;
using Microsoft.Extensions.DependencyInjection;

namespace Fennec.Insights.Tests.Helpers;

/// <summary>
/// Issues the tokens in account links as an ApexRacers build issued them, at any moment in the past,
/// from the key ring in the database under test. The application, protector and purpose names are
/// literals, not the product's constants: a link in someone's inbox keeps the names it was made
/// with, whatever the product renames later (fennec-racing#36). Another <paramref name="application"/>
/// name issues them as a build under that name would.
/// </summary>
internal sealed class ApexRacersAccountLinks(DbContextOptions<AppDbContext> options, string application = "ApexRacers") : IDisposable
{
    private readonly ServiceProvider services = BuildProtection(options, application);

    public string EmailConfirmation(ApplicationUser user, DateTimeOffset issuedAt) =>
        Issue("DataProtectorTokenProvider", "EmailConfirmation", user, issuedAt);

    public string PasswordReset(ApplicationUser user, DateTimeOffset issuedAt) =>
        Issue("DataProtectorTokenProvider", "ResetPassword", user, issuedAt);

    public string EmailChange(ApplicationUser user, string newEmail, DateTimeOffset issuedAt) =>
        Issue("DataProtectorTokenProvider", "ChangeEmail:" + newEmail, user, issuedAt);

    public string DeletionCancel(ApplicationUser user, Guid requestId, DateTimeOffset issuedAt) =>
        Issue("AccountDeletionCancel", "CancelAccountDeletion:" + requestId.ToString("D"), user, issuedAt);

    /// <summary>A token with the right contents, protected under another application's name.</summary>
    public static string ForeignEmailConfirmation(DbContextOptions<AppDbContext> options, ApplicationUser user, DateTimeOffset issuedAt)
    {
        using var foreign = BuildProtection(options, "SomeoneElse");
        return Issue(foreign, "DataProtectorTokenProvider", "EmailConfirmation", user, issuedAt);
    }

    /// <summary>Whether <paramref name="application"/> alone can open a token the API sent.</summary>
    public static bool Opens(DbContextOptions<AppDbContext> options, string application, string protector, string token)
    {
        using var services = BuildProtection(options, application);
        try
        {
            services.GetRequiredService<IDataProtectionProvider>().CreateProtector(protector).Unprotect(Convert.FromBase64String(token));
            return true;
        }
        catch (CryptographicException) { return false; }
    }

    public void Dispose() => services.Dispose();

    private string Issue(string protector, string purpose, ApplicationUser user, DateTimeOffset issuedAt) =>
        Issue(services, protector, purpose, user, issuedAt);

    // The layout ASP.NET Core Identity's DataProtectorTokenProvider writes: issue time, User ID,
    // purpose and security stamp. A token here is accepted only if the API agrees with all of it.
    private static string Issue(ServiceProvider services, string protector, string purpose, ApplicationUser user, DateTimeOffset issuedAt)
    {
        using var contents = new MemoryStream();
        using (var writer = new BinaryWriter(contents))
        {
            writer.Write(issuedAt.UtcTicks);
            writer.Write(user.Id.ToString());
            writer.Write(purpose);
            writer.Write(user.SecurityStamp!);
        }
        return Convert.ToBase64String(services.GetRequiredService<IDataProtectionProvider>()
            .CreateProtector(protector).Protect(contents.ToArray()));
    }

    private static ServiceProvider BuildProtection(DbContextOptions<AppDbContext> options, string application = "ApexRacers")
    {
        var services = new ServiceCollection();
        services.AddLogging();
        services.AddScoped(_ => new AppDbContext(options));
        services.AddDataProtection().SetApplicationName(application).PersistKeysToDbContext<AppDbContext>();
        return services.BuildServiceProvider();
    }
}
