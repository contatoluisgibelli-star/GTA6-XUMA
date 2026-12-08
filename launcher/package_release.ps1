param(
    [string]$Version = "3.0.0",
    [string]$Repo = "contatoluisgibelli-star/GTA6-XUMA",
    [string]$PrebuiltLauncherExe = ""
)

$ErrorActionPreference = "Stop"
$ProgressPreference = "SilentlyContinue"

$root = "c:\Users\Gibelli\Desktop\GTOMG"
$launcherSrc = Join-Path $root "launcher\Gta6XumaLauncher.cs"
$buildScript = Join-Path $root "launcher\build_launcher.ps1"
$distDir = Join-Path $root "GTA6-XUMA"
$releasesDir = Join-Path $root "releases"

# Stamp DefaultUpdateRepo & Version into Gta6XumaLauncher.cs before building
$text = Get-Content -Path $launcherSrc -Raw -Encoding UTF8
$updated = $text -replace 'public const string Version = "[^"]*";', ('public const string Version = "' + $Version + '";')
if (-not [string]::IsNullOrWhiteSpace($Repo)) {
    $cleanRepo = $Repo.Trim().Trim('/')
    $updated = $updated -replace 'public const string DefaultUpdateRepo = "[^"]*";', ('public const string DefaultUpdateRepo = "' + $cleanRepo + '";')
    Write-Host "Stamped DefaultUpdateRepo = $cleanRepo"
}
if ($updated -ne $text) {
    Set-Content -Path $launcherSrc -Value $updated -Encoding UTF8
}

$launcherExeSource = Join-Path $distDir "GTA6-XUMA.exe"
if (-not [string]::IsNullOrWhiteSpace($PrebuiltLauncherExe) -and (Test-Path $PrebuiltLauncherExe)) {
    $launcherExeSource = $PrebuiltLauncherExe
} else {
    & powershell.exe -NoProfile -ExecutionPolicy Bypass -File $buildScript
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
}

# Verify required runtime files (NEVER include game_scarlett_master.exe or .rpf!)
$requiredFiles = @("larp.exe", "xuma-runtime-amd.exe", "xuma-runtime-dilih.exe", "LEIA-ME.txt")
foreach ($f in $requiredFiles) {
    $p = Join-Path $distDir $f
    if (-not (Test-Path $p)) {
        throw "Missing required file in GTA6-XUMA: $p"
    }
}

$requiredDirs = @("D3D12", "shader-replace", "shader-replace-amd", "streamline")
foreach ($d in $requiredDirs) {
    $p = Join-Path $distDir $d
    if (-not (Test-Path $p)) {
        throw "Missing required directory in GTA6-XUMA: $p"
    }
}

New-Item -ItemType Directory -Force -Path $releasesDir | Out-Null
$stageDir = Join-Path $releasesDir ("stage-" + $Version)
if (Test-Path $stageDir) { Remove-Item $stageDir -Recurse -Force }
New-Item -ItemType Directory -Force -Path $stageDir | Out-Null

Copy-Item $launcherExeSource (Join-Path $stageDir "GTA6-XUMA.exe") -Force
foreach ($f in $requiredFiles) {
    Copy-Item (Join-Path $distDir $f) (Join-Path $stageDir $f) -Force
}
foreach ($d in $requiredDirs) {
    Copy-Item (Join-Path $distDir $d) (Join-Path $stageDir $d) -Recurse -Force
}
New-Item -ItemType Directory -Force -Path (Join-Path $stageDir "mods") | Out-Null

$zipName = "GTA6-XUMA-v$Version.zip"
$zipPath = Join-Path $releasesDir $zipName
if (Test-Path $zipPath) { Remove-Item $zipPath -Force }
Add-Type -AssemblyName System.IO.Compression.FileSystem
[System.IO.Compression.ZipFile]::CreateFromDirectory($stageDir, $zipPath, [System.IO.Compression.CompressionLevel]::Optimal, $false)
Remove-Item $stageDir -Recurse -Force

$hash = (Get-FileHash -Path $zipPath -Algorithm SHA256).Hash
$sumPath = Join-Path $releasesDir "SHA256SUMS.txt"
Set-Content -Path $sumPath -Value "$hash  $zipName" -Encoding ASCII

$sizeMb = [Math]::Round((Get-Item $zipPath).Length / 1MB, 2)
Write-Host ""
Write-Host "Release v$Version empacotado com sucesso! ($sizeMb MB)"
Write-Host "ZIP   : $zipPath"
Write-Host "SHA256: $hash"
