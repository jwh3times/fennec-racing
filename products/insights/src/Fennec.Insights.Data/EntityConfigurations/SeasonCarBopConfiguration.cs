using Fennec.Insights.Core.Models;
using Microsoft.EntityFrameworkCore;
using Microsoft.EntityFrameworkCore.Metadata.Builders;

namespace Fennec.Insights.Data.EntityConfigurations;

public class SeasonCarBopConfiguration : IEntityTypeConfiguration<SeasonCarBop>
{
    public void Configure(EntityTypeBuilder<SeasonCarBop> builder)
    {
        builder.ToTable("ScopedSeasonCarBops");
        builder.HasKey(b => new { b.Provenance, b.SeasonId, b.RaceWeekIndex, b.CarId });
        builder.HasIndex(b => new { b.SeasonId, b.RaceWeekIndex });
    }
}
