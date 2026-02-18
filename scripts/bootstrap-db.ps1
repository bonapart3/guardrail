param(
    [string]$DatabaseUrl = $env:DATABASE_URL,
    [switch]$SkipSeed
)

$ErrorActionPreference = "Stop"

if (-not $DatabaseUrl) {
    throw "DATABASE_URL is not set. Set it in environment or pass -DatabaseUrl."
}

if (-not (Get-Command psql -ErrorAction SilentlyContinue)) {
    throw "psql was not found in PATH. Install PostgreSQL client tools first."
}

$repoRoot = (Resolve-Path (Join-Path $PSScriptRoot "..")).Path
$schemaPath = Join-Path $repoRoot "scripts/init.sql"
$seedPath = Join-Path $repoRoot "scripts/seed.sql"

Write-Host "Applying schema: scripts/init.sql"
& psql $DatabaseUrl -v ON_ERROR_STOP=1 -f $schemaPath
if ($LASTEXITCODE -ne 0) {
    throw "Schema apply failed."
}

if (-not $SkipSeed) {
    Write-Host "Applying seed: scripts/seed.sql"
    & psql $DatabaseUrl -v ON_ERROR_STOP=1 -f $seedPath
    if ($LASTEXITCODE -ne 0) {
        throw "Seed apply failed."
    }
}

Write-Host "Verifying baseline rows..."
& psql $DatabaseUrl -v ON_ERROR_STOP=1 -c "select count(*) as organizations from organizations;" -c "select count(*) as users from users;"
if ($LASTEXITCODE -ne 0) {
    throw "Verification query failed."
}

Write-Host "Database bootstrap complete."
