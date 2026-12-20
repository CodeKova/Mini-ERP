<#
.SYNOPSIS
Wrapper PowerShell para ejecutar scripts/sepa/sepa_importer.py en Windows.
#>
[CmdletBinding()]
param(
    [Parameter(ValueFromRemainingArguments = $true)]
    [string[]]$ImporterArgs
)

$ErrorActionPreference = "Stop"

$ScriptDir = Split-Path -Parent $MyInvocation.MyCommand.Path
$RepoRoot = Resolve-Path (Join-Path $ScriptDir "..\..")
$ImporterPy = Join-Path $ScriptDir "sepa_importer.py"
$DefaultConfig = Join-Path $RepoRoot ".sepa-import\config.json"

if (-not (Test-Path $ImporterPy)) {
    Write-Error "No se encontró $ImporterPy"
    exit 1
}

$PythonBin = $null
foreach ($cand in @("python", "python3")) {
    $cmd = Get-Command $cand -ErrorAction SilentlyContinue
    if ($null -ne $cmd) {
        & $cand -c "import sys; raise SystemExit(0 if sys.version_info >= (3, 9) else 1)" *> $null
        if ($LASTEXITCODE -eq 0) {
            $PythonBin = $cand
            break
        }
    }
}

if (-not $PythonBin) {
    Write-Error "Se requiere Python >= 3.9 en PATH."
    exit 1
}

$HasConfig = $false
$HasZipOrAuto = $false
foreach ($arg in $ImporterArgs) {
    if ($arg -eq "--config") { $HasConfig = $true }
    if ($arg -eq "--zip" -or $arg -eq "--auto-download" -or $arg -eq "-h" -or $arg -eq "--help") { $HasZipOrAuto = $true }
}

$CmdArgs = @($ImporterPy)
if (-not $HasConfig) {
    $CmdArgs += @("--config", $DefaultConfig)
}
if (-not $HasZipOrAuto) {
    $CmdArgs += "--auto-download"
}
if ($ImporterArgs) {
    $CmdArgs += $ImporterArgs
}

& $PythonBin @CmdArgs
exit $LASTEXITCODE
