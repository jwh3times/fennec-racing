using System.IdentityModel.Tokens.Jwt;
using System.Security.Claims;
using Fennec.Insights.Api.Services;
using Microsoft.AspNetCore.Authorization;
using Microsoft.AspNetCore.Mvc;

namespace Fennec.Insights.Api.Controllers;

[ApiController]
[Route("api/users/me/achievements")]
[Authorize]
public class AchievementsController(
    AchievementsService achievements,
    SubjectDriverContext subjectDriverContext) : ControllerBase
{
    [HttpGet]
    public async Task<IActionResult> GetAsync(CancellationToken ct)
    {
        var userIdStr = User.FindFirstValue(JwtRegisteredClaimNames.Sub);
        if (!Guid.TryParse(userIdStr, out var userId))
            return Unauthorized();

        var subjectDriverCustId = await subjectDriverContext
            .GetRequiredSubjectDriverCustIdAsync(userId, ct);
        return Ok(await achievements.GetAchievementsAsync(subjectDriverCustId, ct));
    }
}
