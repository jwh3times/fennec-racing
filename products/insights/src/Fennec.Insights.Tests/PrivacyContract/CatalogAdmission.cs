using System.Security.Cryptography;
using System.Text.Json;
using System.Text.RegularExpressions;

namespace Fennec.Insights.Tests.PrivacyContract;

/// <summary>Consumes the recorded maintainer decision for the unchanged fabricated template.
/// This test-only receipt neither reviews new risk nor supplies proof, consent or Live permission.</summary>
internal static class CatalogAdmission
{
    public const string ReviewVersion = "catalog30-technical-review-v1";
    public static string RepositoryRoot
    {
        get
        {
            var root = new DirectoryInfo(AppContext.BaseDirectory);
            while (root.Parent is not null && !File.Exists(Path.Combine(root.FullName, "global.json"))) root = root.Parent;
            return root.FullName;
        }
    }

    public static JsonElement Verify() => Verify(RepositoryRoot);

    /// <summary>Checks the reviewed files under <paramref name="root"/> against the recorded digests.</summary>
    public static JsonElement Verify(string root)
    {
        using var document = JsonDocument.Parse(File.ReadAllText(Path.Combine(root, "docs/testing/driver-catalog-admission-v1.json")));
        var receipt = document.RootElement;
        if (receipt.GetProperty("reviewVersion").GetString() != ReviewVersion || receipt.GetProperty("provenance").GetString() != "Demo")
            throw new InvalidOperationException("Recorded synthetic catalog admission is unavailable.");
        foreach (var source in receipt.GetProperty("reviewedSources").EnumerateObject())
        {
            var hash = Convert.ToHexString(SHA256.HashData(System.Text.Encoding.UTF8.GetBytes(AsReviewed(File.ReadAllText(Path.Combine(root, CurrentPath(source.Name)))))));
            if (!hash.Equals(source.Value.GetString(), StringComparison.OrdinalIgnoreCase))
                throw new InvalidOperationException("Material template change requires renewed catalog review.");
        }
        return receipt.Clone();
    }

    /// <summary>Where a file reviewed under its ApexRacers name lives since the Fennec Insights rename.</summary>
    public static string CurrentPath(string reviewed) =>
        Regex.Replace(reviewed, @"^src/ApexRacers\.(Api|Core|Data|Tests)/", "src/Fennec.Insights.$1/");

    /// <summary>Undoes only the rename, and only on the lines that can carry a namespace, so the
    /// digest still covers every other byte the maintainer reviewed. <c>driver-privacy-contract.py</c>
    /// applies the same rule: change both together.</summary>
    private static string AsReviewed(string source) =>
        Regex.Replace(source.Replace("\r\n", "\n", StringComparison.Ordinal),
            @"^(using|namespace) Fennec\.Insights\.(Api|Core|Data|Tests)\b", "$1 ApexRacers.$2", RegexOptions.Multiline);

    public static string OutputDirectory(string category)
    {
        var destination = Environment.GetEnvironmentVariable("DRIVER_PRIVACY_EVIDENCE_DIR");
        return Path.Combine(destination ?? Path.Combine(RepositoryRoot, "TestResults"), category);
    }
}
