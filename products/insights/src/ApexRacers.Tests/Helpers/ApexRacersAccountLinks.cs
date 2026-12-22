using System.Security.Cryptography;
using ApexRacers.Data;
using Microsoft.AspNetCore.DataProtection;
using Microsoft.AspNetCore.Identity;
using Microsoft.EntityFrameworkCore;
using Microsoft.Extensions.DependencyInjection;
using Xunit;

namespace ApexRacers.Tests.Helpers;

/// <summary>
/// Issues the tokens in account links as an ApexRacers build issued them, at any moment in the past,
/// from the key ring in the database under test. The application, protector and purpose names are
/// literals, not the product's constants: a link in someone's inbox keeps the names it was made
/// with, whatever the product renames later (fennec-racing#36).
/// </summary>
internal sealed class ApexRacersAccountLinks(DbContextOptions<AppDbContext> options) : IDisposable
{
    private readonly ServiceProvider services = BuildProtection(options);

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

/// <summary>Accounts created the way the API stores them, with a password that signs in.</summary>
internal static class SyntheticAccounts
{
    public const string Password = "SyntheticPass1234!";

    public static async Task<ApplicationUser> CreateAsync(DbContextOptions<AppDbContext> options, string email, bool confirmed = true)
    {
        var services = new ServiceCollection();
        services.AddLogging();
        services.AddScoped(_ => new AppDbContext(options));
        services.AddIdentityCore<ApplicationUser>().AddRoles<IdentityRole<Guid>>().AddEntityFrameworkStores<AppDbContext>();
        await using var provider = services.BuildServiceProvider();
        await using var scope = provider.CreateAsyncScope();
        var users = scope.ServiceProvider.GetRequiredService<UserManager<ApplicationUser>>();
        var user = new ApplicationUser
        {
            Id = new Guid(RandomNumberGenerator.GetBytes(16)), UserName = email, Email = email,
            EmailConfirmed = confirmed, DisplayName = "Synthetic " + email.Split('@')[0],
        };
        Assert.True((await users.CreateAsync(user, Password)).Succeeded);
        return user;
    }
}
