[CmdletBinding()]
param(
    [Parameter(Mandatory)][string]$Binary,
    [Parameter(Mandatory)][string]$OutputDir,
    [string]$Compiler
)
$ErrorActionPreference='Stop'
$root = Split-Path $PSScriptRoot
$exe = Get-Item -LiteralPath $Binary
$dest = [IO.Path]::GetFullPath($OutputDir)
if (!(Test-Path -LiteralPath $dest)) { New-Item -Type Directory -Path $dest | Out-Null }
if (Get-ChildItem -LiteralPath $dest -Force) { throw "Output folder must be empty: $dest" }
$version = (Select-String -Path "$root\Cargo.toml" -Pattern '^version\s*=\s*"([0-9]+\.[0-9]+\.[0-9]+[-0-9a-zA-Z.]*)"').Matches[0].Groups[1].Value
if (!$version) {throw 'Missing version'}
if (!$Compiler) { $Compiler=(Get-Command ISCC.exe -ErrorAction Ignore).Source }
if (!$Compiler) {$Compiler=Join-Path ([Environment]::GetFolderPath('ProgramFilesX86')) 'Inno Setup 6\ISCC.exe'}
if (!(Test-Path -LiteralPath $Compiler)) {throw 'Inno Setup 6 required. Pass -Compiler or add ISCC.exe to PATH.'}
$base = "SunShift-v$version-x64"
$stage = Join-Path $exe.DirectoryName ("package-"+[Guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Path $stage | Out-Null
Copy-Item -LiteralPath $exe.FullName -Destination "$stage\SunShift.exe"
Copy-Item -LiteralPath $exe.FullName -Destination "$dest\$base.exe"
foreach ($name in 'LICENSE','CHANGELOG.md','README.md','README.zh-CN.md'){
    Copy-Item -LiteralPath (Join-Path $root $name) -Destination $stage
}
foreach ($name in 'docs\RELEASE.md','docs\GeoNames.txt','docs\THIRD_PARTY_NOTICES.md','docs\PRIVACY.md','.github\SECURITY.md','.github\CONTRIBUTING.md','assets\SunShift.svg','assets\screenshots\dark.png','assets\screenshots\light.png','assets\screenshots\advanced.png'){
    $file = Join-Path $stage $name
    New-Item -ItemType Directory -Force -Path (Split-Path $file) | Out-Null
    Copy-Item -LiteralPath (Join-Path $root $name) -Destination $file
}
Add-Type -AssemblyName System.IO.Compression.FileSystem
[IO.Compression.ZipFile]::CreateFromDirectory($stage,"$dest\$base-portable.zip",[IO.Compression.CompressionLevel]::Optimal,$false)
& $Compiler /Q "/DSource=$stage" "/DVersion=$version" "/DOutput=$dest" "$PSScriptRoot\SunShift.iss"
if ($LASTEXITCODE) {throw 'Inno Setup failed'}
$artifacts = "$base.exe","$base-portable.zip","$base-setup.exe"
$artifacts | ForEach-Object {
    $hash=(Get-FileHash -LiteralPath (Join-Path $dest $_) -Algorithm SHA256).Hash.ToLowerInvariant()
    "$hash  $_"
} | Set-Content -LiteralPath "$dest\SHA256SUMS.txt" -Encoding ascii
& "$root\tests\Package.Tests.ps1" -OutputDir $dest
Get-ChildItem -LiteralPath $dest | Select-Object Name,Length
