param(
  [Parameter(Mandatory = $true)]
  [string]$SpecId,

  [Parameter(Mandatory = $true)]
  [int]$Puerto,

  [string]$SourceDb = "data/erp-mini.db",

  [string]$AdminUser = "admin",

  [string]$AdminPassword = "Paridad-Visual-1920",

  [switch]$SkipBuild,

  [switch]$NoServe
)

$ErrorActionPreference = "Stop"

$RepoRoot = (Resolve-Path (Join-Path $PSScriptRoot "..\..")).Path
$MainRepoFallback = "c:\Users\codek\Documents\Dev\Mini-ERP"

Push-Location $RepoRoot
try {
  # Resolver DB origen (SOLO LECTURA) con fallback al repo principal para workspaces `share`
  $ResolvedSourceDb = $null
  if (Test-Path $SourceDb) {
    $ResolvedSourceDb = (Resolve-Path $SourceDb).Path
  } elseif (Test-Path (Join-Path $RepoRoot $SourceDb)) {
    $ResolvedSourceDb = (Resolve-Path (Join-Path $RepoRoot $SourceDb)).Path
  } elseif (Test-Path (Join-Path $MainRepoFallback "data\erp-mini.db")) {
    $ResolvedSourceDb = (Join-Path $MainRepoFallback "data\erp-mini.db")
    Write-Host "[preparar-entorno] Fallback de DB origen -> $ResolvedSourceDb"
  } else {
    throw "No se encontró DB origen en '$SourceDb' ni en '$MainRepoFallback\data\erp-mini.db'."
  }

  $VisualDir = Join-Path $RepoRoot "data\visual\$SpecId"
  $SnapDir = Join-Path $VisualDir "snap"
  $BinDir = Join-Path $VisualDir "bin"
  $BackupsDir = Join-Path $VisualDir "backups"
  $TargetDb = Join-Path $VisualDir "erp-mini.db"
  $TargetExe = Join-Path $BinDir "erp-mini.exe"
  $LogOut = Join-Path $VisualDir "server.stdout.log"
  $LogErr = Join-Path $VisualDir "server.stderr.log"

  New-Item -ItemType Directory -Force -Path $VisualDir, $SnapDir, $BinDir, $BackupsDir | Out-Null

  # Detener instancia previa escuchando en $Puerto si existe
  $ExistingConns = Get-NetTCPConnection -LocalPort $Puerto -State Listen -ErrorAction SilentlyContinue
  if ($ExistingConns) {
    $Pids = $ExistingConns | Select-Object -ExpandProperty OwningProcess -Unique
    foreach ($procId in $Pids) {
      Write-Host "[preparar-entorno] Deteniendo proceso previo PID $procId en puerto $Puerto..."
      Stop-Process -Id $procId -Force -ErrorAction SilentlyContinue
    }
    Start-Sleep -Milliseconds 400
  }

  if (-not $SkipBuild) {
    Write-Host "[preparar-entorno] Ejecutando cargo build..."
    cargo build
    if ($LASTEXITCODE -ne 0) {
      throw "cargo build falló con código $LASTEXITCODE"
    }
  }

  $BuiltExe = Join-Path $RepoRoot "target\debug\erp-mini.exe"
  if (-not (Test-Path $BuiltExe)) {
    throw "No se encontró $BuiltExe. Ejecute sin -SkipBuild."
  }

  # Snapshot consistente desde la DB origen (SOLO LECTURA)
  Write-Host "[preparar-entorno] Generando snapshot consistente de $ResolvedSourceDb..."
  $PrevDb = $env:ERP_DB_PATH
  $PrevBackupDir = $env:ERP_BACKUP_DIR
  $PrevBind = $env:ERP_BIND_ADDR
  try {
    $env:ERP_DB_PATH = $ResolvedSourceDb
    $env:ERP_BACKUP_DIR = $SnapDir
    & $BuiltExe backup --dir $SnapDir
    if ($LASTEXITCODE -ne 0) {
      throw "erp-mini backup falló con código $LASTEXITCODE"
    }
  } finally {
    $env:ERP_DB_PATH = $PrevDb
    $env:ERP_BACKUP_DIR = $PrevBackupDir
  }

  $LatestSnap = Get-ChildItem -Path $SnapDir -Filter "*.db" -File -Recurse |
    Sort-Object LastWriteTime -Descending |
    Select-Object -First 1
  if (-not $LatestSnap) {
    throw "No se generó ningún archivo .db en $SnapDir"
  }

  Copy-Item -Path $LatestSnap.FullName -Destination $TargetDb -Force
  Remove-Item -Path "$TargetDb-wal", "$TargetDb-shm" -Force -ErrorAction SilentlyContinue
  Write-Host "[preparar-entorno] Copia aislada lista -> $TargetDb"

  # Resetear admin solo sobre la copia aislada
  Write-Host "[preparar-entorno] Configurando usuario '$AdminUser' en la copia aislada..."
  try {
    $env:ERP_DB_PATH = $TargetDb
    & $BuiltExe reset-admin --username $AdminUser --password $AdminPassword
    if ($LASTEXITCODE -ne 0) {
      throw "erp-mini reset-admin falló con código $LASTEXITCODE"
    }
  } finally {
    $env:ERP_DB_PATH = $PrevDb
  }

  # Copiar ejecutable para no bloquear target\debug\erp-mini.exe en Windows
  Copy-Item -Path $BuiltExe -Destination $TargetExe -Force
  Write-Host "[preparar-entorno] Binario aislado -> $TargetExe"

  if ($NoServe) {
    Write-Host "[preparar-entorno] -NoServe indicado; entorno preparado sin iniciar servidor."
    return
  }

  # Iniciar daemon en 127.0.0.1:$Puerto
  $env:ERP_BIND_ADDR = "127.0.0.1:$Puerto"
  $env:ERP_DB_PATH = $TargetDb
  $env:ERP_BACKUP_DIR = $BackupsDir

  $Proc = Start-Process -FilePath $TargetExe `
    -ArgumentList "serve" `
    -WorkingDirectory $RepoRoot `
    -RedirectStandardOutput $LogOut `
    -RedirectStandardError $LogErr `
    -WindowStyle Hidden `
    -PassThru

  $env:ERP_BIND_ADDR = $PrevBind
  $env:ERP_DB_PATH = $PrevDb
  $env:ERP_BACKUP_DIR = $PrevBackupDir

  # Esperar /health 200 OK
  $HealthUrl = "http://127.0.0.1:$Puerto/health"
  $Ready = $false
  for ($i = 0; $i -lt 40; $i++) {
    Start-Sleep -Milliseconds 300
    try {
      $Resp = Invoke-WebRequest -Uri $HealthUrl -UseBasicParsing -TimeoutSec 2
      if ($Resp.StatusCode -eq 200) {
        $Ready = $true
        break
      }
    } catch {
      # Reintentar hasta timeout
    }
  }

  if (-not $Ready) {
    throw "El servidor no respondió 200 OK en $HealthUrl (PID $($Proc.Id)). Revise $LogErr"
  }

  Write-Host "[preparar-entorno] OK: http://127.0.0.1:$Puerto (PID $($Proc.Id)) | DB: $TargetDb | Login: $AdminUser / $AdminPassword"
} finally {
  Pop-Location
}
