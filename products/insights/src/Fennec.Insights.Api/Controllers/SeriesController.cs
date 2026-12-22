using Fennec.Insights.Api.Dtos;
using Fennec.Insights.Api.Services;
using Microsoft.AspNetCore.Mvc;

namespace Fennec.Insights.Api.Controllers;

[ApiController]
[Route("api/series")]
public class SeriesController(SeriesService series) : ControllerBase
{
    [ProducesResponseType<List<SeriesDto>>(StatusCodes.Status200OK)]
    [HttpGet]
    public async Task<IActionResult> GetSeriesAsync(CancellationToken ct)
        => Ok(await series.GetActiveSeriesAsync(ct));
}
