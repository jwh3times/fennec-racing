# ── Stage 1: Publish ingestion worker ────────────────────────────────────────
FROM mcr.microsoft.com/dotnet/sdk:10.0 AS build
WORKDIR /src
COPY Directory.Packages.props ./
COPY src/Fennec.Insights.Core/       ./src/Fennec.Insights.Core/
COPY src/Fennec.Insights.Data/       ./src/Fennec.Insights.Data/
COPY src/Fennec.Insights.Ingestion/  ./src/Fennec.Insights.Ingestion/
RUN dotnet publish src/Fennec.Insights.Ingestion/Fennec.Insights.Ingestion.csproj \
    -c Release -o /publish --no-self-contained

# ── Stage 2: Runtime image ────────────────────────────────────────────────────
FROM mcr.microsoft.com/dotnet/runtime:10.0
WORKDIR /app
COPY --from=build /publish ./
ENV DOTNET_ENVIRONMENT=Production
# Same as the API image: the runtime image ships a non-root `app` user (UID 1654 via
# APP_UID) without switching to it. The worker listens on nothing at all.
USER $APP_UID
ENTRYPOINT ["dotnet", "Fennec.Insights.Ingestion.dll"]
