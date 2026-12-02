param(
    [switch]$Release
)

$ErrorActionPreference = "Stop"

$cargoBin = Join-Path $env:USERPROFILE ".cargo\bin"
if (Test-Path $cargoBin) {
    $env:PATH = "$cargoBin;$env:PATH"
}

$workspaceRoot = Split-Path -Parent $PSScriptRoot
Push-Location $workspaceRoot

try {
    Write-Host "[1/5] Frontend zero-red check & Vite/TypeScript build..." -ForegroundColor Cyan
    $desktopDir = Join-Path $workspaceRoot "apps\beeworks-desktop"
    Push-Location $desktopDir
    try {
        npm run check:zero-red
        if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

        npm run build
        if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
    } finally {
        Pop-Location
    }

    Write-Host "[2/5] cargo test --workspace..." -ForegroundColor Cyan
    cargo test --workspace
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

    Write-Host "[3/5] cargo clippy --workspace --all-targets -- -D warnings..." -ForegroundColor Cyan
    cargo clippy --workspace --all-targets -- -D warnings
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

    Write-Host "[4/5] Running offline CLI regression demos..." -ForegroundColor Cyan
    $cliArgs = @("run", "-p", "bw-cli", "--")
    if ($Release) {
        $cliArgs = @("run", "--release", "-p", "bw-cli", "--")
    }

    & cargo @cliArgs cad-demo | Out-Host
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

    & cargo @cliArgs cam-demo | Out-Host
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

    & cargo @cliArgs udp-echo-test | Out-Host
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

    & cargo @cliArgs cal-pulse --expected-mm 100 --measured-mm 98.5 --current-um 12.5 | Out-Host
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

    Write-Host "[5/5] Running offline SVG import + cam-plan smoke test..." -ForegroundColor Cyan
    $tmpSvg = Join-Path ([System.IO.Path]::GetTempPath()) ("beeworks_verify_" + [System.Guid]::NewGuid().ToString("N") + ".svg")
    try {
        @"
<svg xmlns="http://www.w3.org/2000/svg" width="120mm" height="80mm" viewBox="0 0 120 80">
  <rect x="10" y="10" width="100" height="60" fill="none" stroke="#F5B800" stroke-width="0.5" />
  <rect x="30" y="25" width="30" height="30" fill="none" stroke="#38BDF8" stroke-width="0.5" />
</svg>
"@ | Set-Content -Path $tmpSvg -Encoding UTF8

        & cargo @cliArgs import $tmpSvg --center | Out-Host
        if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

        & cargo @cliArgs cam-plan $tmpSvg --kerf-mm 0.2 --lead line | Out-Host
        if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
    } finally {
        if (Test-Path $tmpSvg) {
            Remove-Item $tmpSvg -Force -ErrorAction SilentlyContinue
        }
    }

    Write-Host "ALL BEEWORKS VERIFICATION GATES PASSED." -ForegroundColor Green
} finally {
    Pop-Location
}
