using System.IdentityModel.Tokens.Jwt;
using System.Security.Claims;
using Fennec.Insights.Api.Services;
using Fennec.Insights.Core.Models;
using Microsoft.AspNetCore.Authorization;
using Microsoft.AspNetCore.Mvc;

namespace Fennec.Insights.Api.Controllers;

[ApiController]
[Route("api/users/me/analytics")]
[Authorize]
public class UserAnalyticsController(UserAnalyticsService analytics) : ControllerBase
{
    [HttpGet]
    public async Task<IActionResult> GetAnalyticsAsync(
        [FromQuery] int? seriesId,
        [FromQuery] bool includeUploadedLaps = false,
        [FromQuery] List<LapSessionType>? uploadedLapTypes = null,
        CancellationToken ct = default)
    {
        var userIdStr = User.FindFirstValue(JwtRegisteredClaimNames.Sub);
        if (!Guid.TryParse(userIdStr, out var userId))
            return Unauthorized();

        var evidence = PersonalBestEvidence.FromRequest(includeUploadedLaps, uploadedLapTypes);
        return Ok(await analytics.GetAnalyticsAsync(userId, seriesId, evidence, ct));
    }
}
