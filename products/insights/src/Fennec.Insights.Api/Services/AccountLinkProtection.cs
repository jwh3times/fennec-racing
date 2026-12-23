using System.Security.Cryptography;
using Microsoft.AspNetCore.DataProtection;
using Microsoft.AspNetCore.DataProtection.KeyManagement;

namespace Fennec.Insights.Api.Services;

/// <summary>
/// Protects the tokens in account links under <see cref="DataProtectionRegistration.ApplicationName"/>,
/// and still opens the ones an ApexRacers build emailed (fennec-racing#38).
/// </summary>
/// <remarks>
/// <para>The application name is part of how a token is protected, so renaming it alone would break
/// every link already in an inbox. Nothing is written under the old name, and opening a token doesn't
/// extend it: its own issue time, User, purpose and security stamp are checked exactly as before.</para>
/// <para>The longest-lived link is the deletion cancel link, at eight days
/// (<see cref="AccountDeletionCancelTokenProviderOptions"/>). Once no ApexRacers build has run for
/// that long, and none will again, this class can go and the framework's own provider can stand
/// alone.</para>
/// </remarks>
internal sealed class AccountLinkProtection : IDataProtectionProvider, IDisposable
{
    private const string ApexRacersApplicationName = "ApexRacers";

    private readonly IDataProtectionProvider current;
    private readonly ServiceProvider apexRacers;

    /// <param name="current">The provider that protects new tokens.</param>
    /// <param name="keys">The key ring behind it. The old name reads the same keys and never adds one.</param>
    public AccountLinkProtection(IDataProtectionProvider current, IKeyManager keys, ILoggerFactory loggers)
    {
        this.current = current;
        var services = new ServiceCollection();
        services.AddSingleton(keys);
        services.AddSingleton(loggers);
        services.AddDataProtection().SetApplicationName(ApexRacersApplicationName).DisableAutomaticKeyGeneration();
        apexRacers = services.BuildServiceProvider();
    }

    public IDataProtector CreateProtector(string purpose) => new Protector(
        current.CreateProtector(purpose),
        apexRacers.GetRequiredService<IDataProtectionProvider>().CreateProtector(purpose));

    public void Dispose() => apexRacers.Dispose();

    private sealed class Protector(IDataProtector current, IDataProtector apexRacers) : IDataProtector
    {
        public IDataProtector CreateProtector(string purpose) =>
            new Protector(current.CreateProtector(purpose), apexRacers.CreateProtector(purpose));

        public byte[] Protect(byte[] plaintext) => current.Protect(plaintext);

        public byte[] Unprotect(byte[] protectedData)
        {
            try { return current.Unprotect(protectedData); }
            catch (CryptographicException) { return apexRacers.Unprotect(protectedData); }
        }
    }
}
