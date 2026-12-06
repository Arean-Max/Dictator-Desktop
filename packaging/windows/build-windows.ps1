param(
    [string]$Version = ""
)

$ErrorActionPreference = "Stop"
$RootDir = (Resolve-Path (Join-Path $PSScriptRoot "..\..")).Path
Set-Location $RootDir

if ([string]::IsNullOrWhiteSpace($Version)) {
    $Version = (Select-String -Path (Join-Path $RootDir "Cargo.toml") -Pattern '^version = "([^"]+)"' | Select-Object -First 1).Matches.Groups[1].Value
}
$Version = $Version.TrimStart('v')

$AppExe = Join-Path $RootDir "target\release\dictator-desktop.exe"
$CliExe = Join-Path $RootDir "target\release\dictator.exe"
if (-not (Test-Path $AppExe)) { throw "Missing $AppExe" }
if (-not (Test-Path $CliExe)) { throw "Missing $CliExe" }

function Find-Makensis {
    foreach ($candidate in @(
        "C:\Program Files (x86)\NSIS\makensis.exe",
        "C:\Program Files\NSIS\makensis.exe"
    )) {
        if (Test-Path $candidate) { return $candidate }
    }
    $cmd = Get-Command makensis.exe -ErrorAction SilentlyContinue
    if ($cmd) { return $cmd.Source }
    return $null
}

$makensis = Find-Makensis
if (-not $makensis) {
    if (Get-Command choco.exe -ErrorAction SilentlyContinue) {
        choco install nsis -y --no-progress
        if ($LASTEXITCODE -ne 0) { throw "choco install nsis failed with exit code $LASTEXITCODE" }
        $makensis = Find-Makensis
    }
}
if (-not $makensis) {
    if (Get-Command winget.exe -ErrorAction SilentlyContinue) {
        winget install --id NSIS.NSIS --accept-package-agreements --accept-source-agreements -e --silent
        $makensis = Find-Makensis
    }
}
if (-not $makensis) {
    throw "makensis.exe not found after checking standard paths and installing NSIS"
}

$hasCert = (-not [string]::IsNullOrEmpty($env:WINDOWS_CERT_PFX)) -and (-not [string]::IsNullOrEmpty($env:WINDOWS_CERT_PASSWORD))
$signTool = $null
$pfxPath = Join-Path ([IO.Path]::GetTempPath()) ("dictator-cert-" + [guid]::NewGuid().ToString("N") + ".pfx")

if ($hasCert) {
    [IO.File]::WriteAllBytes($pfxPath, [Convert]::FromBase64String($env:WINDOWS_CERT_PFX))
    $signTool = Get-ChildItem "C:\Program Files (x86)\Windows Kits\10\bin\*\x64\signtool.exe" | Sort-Object FullName -Descending | Select-Object -First 1 -ExpandProperty FullName
    if (-not $signTool) { throw "signtool.exe not found" }
}

try {
    if ($hasCert) {
        & $signTool sign /f $pfxPath /p $env:WINDOWS_CERT_PASSWORD /fd SHA256 /tr http://timestamp.digicert.com /td SHA256 $AppExe $CliExe
        if ($LASTEXITCODE -ne 0) { throw "signtool binary signing failed with exit code $LASTEXITCODE" }
    }

    $DistDir = Join-Path $RootDir "dist"
    New-Item -ItemType Directory -Force -Path $DistDir | Out-Null

    $ZipDir = Join-Path $DistDir "stage-zip"
    if (Test-Path $ZipDir) { Remove-Item -Recurse -Force $ZipDir }
    New-Item -ItemType Directory -Force -Path $ZipDir | Out-Null

    Copy-Item $AppExe $ZipDir\
    Copy-Item $CliExe $ZipDir\
    Copy-Item (Join-Path $RootDir "LICENSE") $ZipDir\
    Copy-Item (Join-Path $RootDir "README.md") $ZipDir\

    $ZipOut = Join-Path $DistDir "dictator-desktop-v${Version}-windows-x86_64.zip"
    Compress-Archive -Path "$ZipDir\*" -DestinationPath $ZipOut -Force
    Remove-Item -Recurse -Force $ZipDir
    Write-Host "Created $ZipOut"

    $NsiScript = Join-Path $RootDir "packaging\windows\installer.nsi"
    & $makensis "/DVERSION=$Version" $NsiScript
    if ($LASTEXITCODE -ne 0) { throw "makensis failed with exit code $LASTEXITCODE" }

    $SetupOut = Join-Path $DistDir "dictator-desktop-v${Version}-windows-x64-setup.exe"
    if (-not (Test-Path $SetupOut)) { throw "Expected installer missing at $SetupOut" }

    if ($hasCert) {
        & $signTool sign /f $pfxPath /p $env:WINDOWS_CERT_PASSWORD /fd SHA256 /tr http://timestamp.digicert.com /td SHA256 $SetupOut
        if ($LASTEXITCODE -ne 0) { throw "signtool installer signing failed with exit code $LASTEXITCODE" }
    }

    Write-Host "Created $SetupOut"
}
finally {
    if (Test-Path $pfxPath) {
        Remove-Item $pfxPath -Force
    }
}
