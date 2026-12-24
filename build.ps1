param(
    [string]$TargetDir = (Join-Path $env:TEMP 'SunShiftRust-build'),
    [switch]$Package,
    [string]$OutputDir,
    [string]$Compiler
)
$ErrorActionPreference = 'Stop'
Push-Location $PSScriptRoot
$previous = $env:CARGO_TARGET_DIR
$oldPath = $env:Path
try {
    $env:CARGO_TARGET_DIR = [IO.Path]::GetFullPath($TargetDir)
    if (!(Get-Command rc.exe -ErrorAction SilentlyContinue)) {
        $rc = Get-ChildItem "${env:ProgramFiles(x86)}\Windows Kits\10\bin\*\x64\rc.exe" -ErrorAction SilentlyContinue | Sort-Object FullName -Descending | Select-Object -First 1
        if (!$rc) { throw 'Install the Windows SDK or run from the VS developer shell.' }
        $env:Path = "$($rc.DirectoryName);$env:Path"
    }
    cargo test --locked --release
    if ($LASTEXITCODE) { throw 'Tests failed.' }
    cargo build --locked --release
    if ($LASTEXITCODE) { throw 'Build failed.' }
    Get-Item "$env:CARGO_TARGET_DIR\release\SunShift.exe" | Select-Object FullName, Length
    if ($Package) {
        if (!$OutputDir) { $OutputDir = Join-Path $env:CARGO_TARGET_DIR 'dist' }
        & "$PSScriptRoot\scripts\New-Notices.ps1" -Check
        & "$PSScriptRoot\scripts\Package.ps1" -Binary "$env:CARGO_TARGET_DIR\release\SunShift.exe" -OutputDir $OutputDir -Compiler $Compiler
    }
} finally {
    $env:CARGO_TARGET_DIR = $previous
    $env:Path = $oldPath
    Pop-Location
}

