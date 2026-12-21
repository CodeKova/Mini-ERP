param(
  [string]$Carpeta,

  [switch]$Todas,

  [string]$StitchRoot = "stitch_professional_erp_frontend_interface",

  [string]$Reporte = "auditoria-visual-agy.md"
)

$ErrorActionPreference = "Stop"

$RepoRoot = (Resolve-Path (Join-Path $PSScriptRoot "..\..")).Path
$MainStitchFallback = "c:\Users\codek\Documents\Dev\Mini-ERP\stitch_professional_erp_frontend_interface"

# Resolver binario agy
$AgyCmd = Get-Command agy -ErrorAction SilentlyContinue
if ($AgyCmd) {
  $AgyExe = $AgyCmd.Source
} elseif (Test-Path "$env:LOCALAPPDATA\agy\bin\agy.exe") {
  $AgyExe = "$env:LOCALAPPDATA\agy\bin\agy.exe"
} else {
  throw "No se encontró el binario 'agy' en PATH ni en %LOCALAPPDATA%\agy\bin\agy.exe."
}

# Validar sintaxis real de agy (en PowerShell 5.1, stderr de nativos no debe abortar con ErrorAction Stop)
$PrevEap = $ErrorActionPreference
$ErrorActionPreference = "Continue"
try {
  $HelpOut = (& $AgyExe --help 2>&1 | Out-String)
  $HelpCode = $LASTEXITCODE
} finally {
  $ErrorActionPreference = $PrevEap
}
if ($HelpCode -ne 0 -or $HelpOut -notmatch "--print") {
  throw "agy --help falló o no soporta --print."
}

# Validar sesión activa
$ErrorActionPreference = "Continue"
try {
  $ModelsOut = (& $AgyExe models 2>&1 | Out-String)
  $ModelsCode = $LASTEXITCODE
} finally {
  $ErrorActionPreference = $PrevEap
}
if ($ModelsCode -ne 0 -or $ModelsOut -match "not logged in|login|authenticate|unauthenticated|Sign in") {
  Write-Error "agy CLI requiere sesión activa. Ejecutá: agy login"
  exit 2
}

# Resolver raíz de Stitch con fallback al repo principal para workspaces `share`
$ResolvedRoot = $null
if (Test-Path $StitchRoot) {
  $ResolvedRoot = (Resolve-Path $StitchRoot).Path
} elseif (Test-Path (Join-Path $RepoRoot $StitchRoot)) {
  $ResolvedRoot = (Resolve-Path (Join-Path $RepoRoot $StitchRoot)).Path
} elseif (Test-Path $MainStitchFallback) {
  $ResolvedRoot = $MainStitchFallback
  Write-Host "[comparar-agy] Fallback Stitch -> $ResolvedRoot"
} else {
  throw "No se encontró '$StitchRoot' ni '$MainStitchFallback'."
}

function Clean-AgyOutput {
  param([string]$Raw)
  # Remover códigos ANSI
  $Clean = [regex]::Replace($Raw, "\x1B\[[0-9;?]*[ -/]*[@-~]", "")
  $Clean = $Clean -replace "`r`n", "`n"
  $Clean = $Clean.Trim()
  $Idx = $Clean.IndexOf("# ")
  if ($Idx -gt 0) {
    $Clean = $Clean.Substring($Idx)
  }
  return $Clean.Trim() + "`n"
}

function Test-SevenSections {
  param([string]$Md)
  $Required = @(
    "Diagn[oó]stico Forense",
    "Sistema de Dise[nñ]o",
    "Arquitectura del Layout",
    "Especificaci[oó]n Forense Componente",
    "Contratos de Datos",
    "Plan de Ejecuci[oó]n",
    "Checklist de Verificaci[oó]n"
  )
  foreach ($pat in $Required) {
    if ($Md -notmatch $pat) {
      return $false
    }
  }
  return $Md.Length -gt 800
}

function Invoke-AgyPair {
  param(
    [string]$Dir,
    [string]$PageName,
    [string]$ActualPath,
    [string]$RefPath
  )

  $Prompt = @"
Analiza visualmente las dos imágenes adjuntas de la página "$PageName":
- IMAGEN ACTUAL (estado a refactorizar): $ActualPath
- IMAGEN REFERENCIA (objetivo 1:1): $RefPath

Genera un reporte técnico extremadamente detallado en español y en formato Markdown puro para que un agente de código pueda transformar la interfaz ACTUAL en la interfaz REFERENCIA con fidelidad exacta.

Estructura obligatoria del documento:
1. **Diagnóstico Forense de Brechas (Gap Analysis):** Lista numerada de los defectos estructurales, de alineación, contraste, jerarquía y densidad informativa detectados entre Actual y Referencia.
2. **Sistema de Diseño y Tokens CSS (`:root`):** Variables exactas inferidas visualmente de la Referencia (fondos, superficies, bordes, tipografía sans/mono, colores semánticos de texto y badges de alto contraste, radios y dimensiones del shell).
3. **Arquitectura del Layout Shell y Geometría:** Grid principal, anchos máximos, alineaciones, paddings, eliminaciones de contenedores redundantes y relaciones espaciales entre bloques.
4. **Especificación Forense Componente por Componente:** Recorre cada región visible (sidebar, topbar, cabeceras, controles, tarjetas, tablas, formularios, modales o paneles laterales) detallando: qué cambia respecto al Actual, estructura Flexbox/Grid, tipografía (`font-size`, `font-weight`, `tabular-nums`), textos literales exactos, badges/estados y comportamiento esperado. Incluye tablas comparativas cuando aclaren mapeos de columnas, rutas o tarjetas.
5. **Contratos de Datos, Formateo y Estados Vacíos:** Campos necesarios para poblar los elementos nuevos de la Referencia, reglas de formateo (moneda, fechas, contadores) y degradación limpia cuando los valores estén en cero o vacíos.
6. **Plan de Ejecución Secuencial:** Pasos ordenados por fases de menor a mayor riesgo de regresión para implementar los cambios.
7. **Checklist de Verificación Visual (Criterios de Aceptación):** Lista de casillas `[ ]` medibles y verificables mediante screenshot para aprobar la migración de esta página.

Reglas del reporte:
- Basa cada diferencia y especificación exclusivamente en lo observable en ambas imágenes (leé las imágenes directamente con la herramienta de lectura de archivos; NO ejecutes comandos de shell ni terminal).
- Usa medidas concretas (`px`, `fr`, hexadecimales aproximados fieles, nombres literales de etiquetas y botones) en lugar de descripciones genéricas.
- Devuelve únicamente el contenido Markdown del reporte, comenzando directamente por el título `# ...`.
"@

  $TmpPrompt = [System.IO.Path]::GetTempFileName()
  try {
    [System.IO.File]::WriteAllText($TmpPrompt, $Prompt, [System.Text.UTF8Encoding]::new($false))
    for ($attempt = 1; $attempt -le 2; $attempt++) {
      Write-Host "[comparar-agy] Analizando $PageName (intento $attempt/2)..."
      $PrevInnerEap = $ErrorActionPreference
      $ErrorActionPreference = "Continue"
      try {
        $Raw = & $AgyExe --output-format text --disable-slash-commands --add-dir "$Dir" --print "$Prompt" 2>&1 |
          Out-String
        $Code = $LASTEXITCODE
      } finally {
        $ErrorActionPreference = $PrevInnerEap
      }
      if ($Code -eq 0) {
        $Cleaned = Clean-AgyOutput -Raw $Raw
        if (Test-SevenSections -Md $Cleaned) {
          return @{ Ok = $true; Content = $Cleaned; Error = $null }
        }
        Write-Warning "[comparar-agy] Salida incompleta en intento $attempt para $PageName."
      } else {
        Write-Warning "[comparar-agy] agy devolvió código $Code en intento $attempt para $PageName."
        if ($Raw -match "not logged in|login|authenticate|unauthenticated|Sign in") {
          return @{ Ok = $false; Content = $null; Error = "agy CLI requiere login (agy login)" }
        }
      }
    }
    return @{ Ok = $false; Content = $null; Error = "Salida incompleta o error tras 2 intentos." }
  } finally {
    Remove-Item -Path $TmpPrompt -Force -ErrorAction SilentlyContinue
  }
}

$TargetDirs = @()
if ($Todas) {
  $TargetDirs = Get-ChildItem -Path $ResolvedRoot -Directory | Sort-Object Name | Select-Object -ExpandProperty FullName
} elseif ($Carpeta) {
  if (Test-Path $Carpeta) {
    $TargetDirs = @((Resolve-Path $Carpeta).Path)
  } elseif (Test-Path (Join-Path $ResolvedRoot $Carpeta)) {
    $TargetDirs = @((Resolve-Path (Join-Path $ResolvedRoot $Carpeta)).Path)
  } else {
    throw "No se encontró la carpeta '$Carpeta' ni en '$ResolvedRoot'."
  }
} else {
  throw "Debe indicar -Carpeta <nombre_o_ruta> o -Todas."
}

$Results = @()
foreach ($Dir in $TargetDirs) {
  $Name = Split-Path $Dir -Leaf
  $ImgExts = @(".png", ".jpg", ".jpeg", ".webp")
  $Files = Get-ChildItem -Path $Dir -File | Where-Object { $ImgExts -contains $_.Extension.ToLower() }
  $Actuals = $Files | Where-Object { $_.BaseName -like "actual*" } | Sort-Object Name
  $Refs = $Files | Where-Object { $_.BaseName -like "referencia*" } | Sort-Object Name

  if (-not $Actuals -or -not $Refs) {
    $Results += [PSCustomObject]@{
      Pagina = $Name
      Par = "N/A"
      Reporte = "-"
      Estado = "OMITIDA (par incompleto)"
      Observaciones = "actual=$($Actuals.Count), referencia=$($Refs.Count)"
    }
    continue
  }

  $Act = $Actuals | Where-Object { $_.BaseName -eq "actual-1920x1080" } | Select-Object -First 1
  if (-not $Act) { $Act = $Actuals | Select-Object -First 1 }
  $Ref = $Refs | Where-Object { $_.BaseName -eq "referencia-1920x1080" } | Select-Object -First 1
  if (-not $Ref) { $Ref = $Refs | Select-Object -First 1 }

  $Res = Invoke-AgyPair -Dir $Dir -PageName $Name -ActualPath $Act.FullName -RefPath $Ref.FullName
  if ($Res.Ok) {
    $OutFile = Join-Path $Dir $Reporte
    [System.IO.File]::WriteAllText($OutFile, $Res.Content, [System.Text.UTF8Encoding]::new($false))
    $Results += [PSCustomObject]@{
      Pagina = $Name
      Par = "$($Act.Name) <-> $($Ref.Name)"
      Reporte = $OutFile
      Estado = "OK"
      Observaciones = "7 secciones validadas ($($Res.Content.Length) bytes)"
    }
  } else {
    $Results += [PSCustomObject]@{
      Pagina = $Name
      Par = "$($Act.Name) <-> $($Ref.Name)"
      Reporte = "-"
      Estado = "ERROR"
      Observaciones = $Res.Error
    }
    if ($Res.Error -like "*agy login*") {
      Write-Error $Res.Error
      exit 2
    }
  }
}

Write-Host ""
Write-Host "| Página / Carpeta | Par Comparado | Reporte Generado | Estado | Observaciones |"
Write-Host "| :--- | :--- | :--- | :--- | :--- |"
foreach ($r in $Results) {
  Write-Host "| $($r.Pagina) | $($r.Par) | $($r.Reporte) | $($r.Estado) | $($r.Observaciones) |"
}

if ($Results | Where-Object { $_.Estado -eq "ERROR" }) {
  exit 1
}
