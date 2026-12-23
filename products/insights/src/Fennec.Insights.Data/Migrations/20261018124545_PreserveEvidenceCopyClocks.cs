using Microsoft.EntityFrameworkCore.Migrations;

#nullable disable

namespace Fennec.Insights.Data.Migrations
{
    /// <inheritdoc />
    public partial class PreserveEvidenceCopyClocks : Migration
    {
        /// <inheritdoc />
        protected override void Up(MigrationBuilder migrationBuilder)
        {
            migrationBuilder.Sql(EvidenceCopyClockFences.Sql);
        }

        /// <inheritdoc />
        protected override void Down(MigrationBuilder migrationBuilder) =>
            throw new NotSupportedException("Copy clock fencing is forward-only; recover with current lifecycle migrations.");
    }
}
