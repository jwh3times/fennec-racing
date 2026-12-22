using Fennec.Insights.Api.Services;
using Fennec.Insights.Core;
using Xunit;

namespace Fennec.Insights.Tests.Services;

public sealed class UploadedLapServiceTests
{
    [Fact]
    public async Task BareUserIdentifierCannotPublishPrivateUploads()
    {
        await Assert.ThrowsAsync<EvidenceCopyUnavailableException>(() =>
            new UploadedLapService().GetUploadedBestsAsync(Guid.NewGuid(), TestContext.Current.CancellationToken));
    }
}
