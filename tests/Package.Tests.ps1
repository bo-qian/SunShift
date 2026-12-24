param([Parameter(Mandatory)][string]$OutputDir)
$ErrorActionPreference='Stop'
$lines=Get-Content -LiteralPath (Join-Path $OutputDir 'SHA256SUMS.txt')
$root=Split-Path $PSScriptRoot
$version=(Select-String -Path "$root\Cargo.toml" -Pattern '^version\s*=\s*"([^"]+)"').Matches[0].Groups[1].Value
$base="SunShift-v$version-x64"
$expectedFiles=@("$base.exe","$base-portable.zip","$base-setup.exe")
$source="SunShift-v$version-source.zip"
if (Test-Path -LiteralPath (Join-Path $OutputDir $source)) { $expectedFiles+=$source }
$listed=foreach ($line in $lines) {
    if ($line -cnotmatch '^([0-9a-f]{64})  ([a-zA-Z0-9.\-]+)$') {throw "Invalid checksum line: $line"}
    $name=$Matches[2]
    if ($name -cnotin $expectedFiles) {throw "Unexpected artifact: $name"}
    if ((Get-FileHash -LiteralPath (Join-Path $OutputDir $name)).Hash -ne $Matches[1]) {throw "Hash mismatch: $line"}
    $name
}
if (Compare-Object $expectedFiles @($listed) -CaseSensitive) {throw 'Incomplete checksum manifest'}
Add-Type -AssemblyName System.IO.Compression.FileSystem
$portable=Get-ChildItem -LiteralPath $OutputDir -Filter '*-portable.zip'
$zip=[IO.Compression.ZipFile]::OpenRead($portable.FullName)
try {
    $expected='SunShift.exe','LICENSE','docs/GeoNames.txt','docs/THIRD_PARTY_NOTICES.md','docs/PRIVACY.md','CHANGELOG.md','.github/SECURITY.md','.github/CONTRIBUTING.md','README.md','README.zh-CN.md','docs/RELEASE.md','assets/SunShift.svg','assets/screenshots/dark.png','assets/screenshots/light.png','assets/screenshots/advanced.png'
    if (Compare-Object $expected @($zip.Entries.FullName)) {throw 'Unexpected ZIP contents'}
    foreach ($name in 'README.md','README.zh-CN.md','.github/SECURITY.md','.github/CONTRIBUTING.md','docs/PRIVACY.md') {
        $reader=[IO.StreamReader]::new($zip.GetEntry($name).Open())
        try {$content=$reader.ReadToEnd(); $links=[regex]::Matches($content,'\]\(([^)]+)\)')} finally {$reader.Dispose()}
        if ($name.StartsWith('README') -and !$content.Contains($version)) {throw "Outdated version in $name"}
        foreach ($link in $links) {
            $relative=$link.Groups[1].Value
            if ($relative -match '^(https?://|#)') { continue }
            $baseUri = [uri]("https://package.invalid/" + $name)
            $entryPath = [uri]::new($baseUri, $relative).AbsolutePath.TrimStart('/')
            if (!$zip.GetEntry($entryPath)) {throw "Missing packaged link $relative"}
        }
    }
    $entry=$zip.GetEntry('SunShift.exe').Open()
    try {
        $binary=Join-Path $OutputDir ($portable.Name.Replace('-portable.zip','.exe'))
        if ((Get-FileHash -InputStream $entry).Hash -ne (Get-FileHash -LiteralPath $binary).Hash) {throw 'ZIP binary mismatch'}
    } finally {$entry.Dispose()}
} finally {$zip.Dispose()}
