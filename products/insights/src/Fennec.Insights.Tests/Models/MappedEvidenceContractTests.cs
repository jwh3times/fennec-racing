using Fennec.Insights.Core;
using Xunit;

namespace Fennec.Insights.Tests.Models;

/// <summary>The contract looks inside a type only when it recognises the type as ours, by namespace.
/// If the product's namespace changed and the check didn't, a raw payload one level down would pass.</summary>
public sealed class MappedEvidenceContractTests
{
    private sealed record Owned(string Name, int Laps);
    private sealed record WithSdkPayload(string Name, Aydsko.iRacingData.Member.MemberInfo Raw);
    private sealed record WithUntypedPayload(string Name, object Raw);
    private sealed record Outer(IReadOnlyList<WithSdkPayload> Rows);

    [Fact]
    public void An_owned_typed_contract_is_accepted() => MappedEvidenceContract.RequireOwned<IReadOnlyList<Owned>>();

    [Fact]
    public void An_sdk_payload_inside_an_owned_type_is_refused()
    {
        Assert.Throws<ArgumentException>(MappedEvidenceContract.RequireOwned<WithSdkPayload>);
        Assert.Throws<ArgumentException>(MappedEvidenceContract.RequireOwned<Outer>);
    }

    [Fact]
    public void An_untyped_value_inside_an_owned_type_is_refused() =>
        Assert.Throws<ArgumentException>(MappedEvidenceContract.RequireOwned<WithUntypedPayload>);
}
