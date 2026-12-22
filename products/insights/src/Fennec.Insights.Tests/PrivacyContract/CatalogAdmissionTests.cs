using System.Text.Json;
using Xunit;

namespace Fennec.Insights.Tests.PrivacyContract;

/// <summary>The maintainer's catalog review is bound to four reviewed files. The Fennec Insights
/// rename moved them and changed their namespaces, and nothing else may differ.</summary>
public sealed class CatalogAdmissionTests : IDisposable
{
    private const string Receipt = "docs/testing/driver-catalog-admission-v1.json";
    private readonly string root = Directory.CreateTempSubdirectory("catalog-admission-").FullName;

    public static TheoryData<string> ReviewedFiles =>
        ["ControlledCohortFixtures.cs", "WholeCohortBands.cs", "FieldPercentile.cs", "WholeCohortCandidates.cs"];

    [Fact]
    public void The_renamed_files_still_match_the_recorded_review()
    {
        CopyReviewed();

        var receipt = CatalogAdmission.Verify(root);

        Assert.Equal("2026-10-07T04:19:05Z", receipt.GetProperty("acceptedAt").GetString());
        Assert.Equal(4, receipt.GetProperty("reviewedSources").EnumerateObject().Count());
    }

    [Theory]
    [MemberData(nameof(ReviewedFiles))]
    public void Any_other_edit_needs_a_renewed_review(string file)
    {
        var path = CopyReviewed().Single(copy => Path.GetFileName(copy) == file);
        File.AppendAllText(path, "// changed\n");

        Assert.Throws<InvalidOperationException>(() => CatalogAdmission.Verify(root));
    }

    [Theory]
    [InlineData("// Fennec.Insights.Core\n")]
    [InlineData("using Fennec.Insights.Unreviewed;\n")]
    [InlineData("    using Fennec.Insights.Core;\n")]
    public void The_new_name_does_not_excuse_added_text(string added)
    {
        var path = CopyReviewed().Single(copy => Path.GetFileName(copy) == "FieldPercentile.cs");
        File.WriteAllText(path, added + File.ReadAllText(path));

        Assert.Throws<InvalidOperationException>(() => CatalogAdmission.Verify(root));
    }

    private List<string> CopyReviewed()
    {
        Copy(Receipt);
        using var receipt = JsonDocument.Parse(File.ReadAllText(Path.Combine(root, Receipt)));
        return [.. receipt.RootElement.GetProperty("reviewedSources").EnumerateObject()
            .Select(source => Copy(CatalogAdmission.CurrentPath(source.Name)))];
    }

    private string Copy(string relative)
    {
        var target = Path.Combine(root, relative);
        Directory.CreateDirectory(Path.GetDirectoryName(target)!);
        File.Copy(Path.Combine(CatalogAdmission.RepositoryRoot, relative), target);
        return target;
    }

    public void Dispose() => Directory.Delete(root, recursive: true);
}
