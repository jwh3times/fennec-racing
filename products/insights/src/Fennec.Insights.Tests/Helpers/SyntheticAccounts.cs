using Fennec.Insights.Data;
using Microsoft.AspNetCore.Identity;
using Microsoft.EntityFrameworkCore;
using Microsoft.Extensions.DependencyInjection;
using Xunit;

namespace Fennec.Insights.Tests.Helpers;

/// <summary>Accounts stored the way the API stores them, with a password that signs in.</summary>
internal static class SyntheticAccounts
{
    public const string Password = "SyntheticPass1234!";

    /// <summary>Creates an account in <paramref name="role"/>, <c>Standard</c> as registration does.
    /// The API seeds the roles at startup, so it must have started over this database.</summary>
    public static async Task<ApplicationUser> CreateAsync(DbContextOptions<AppDbContext> options, string email,
        bool confirmed = true, string role = "Standard")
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
            Id = Guid.NewGuid(), UserName = email, Email = email, EmailConfirmed = confirmed, DisplayName = "Synthetic " + email.Split('@')[0],
        };
        Assert.True((await users.CreateAsync(user, Password)).Succeeded);
        Assert.True((await users.AddToRoleAsync(user, role)).Succeeded);
        return user;
    }
}
