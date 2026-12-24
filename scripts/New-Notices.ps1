param([switch]$Check)
$ErrorActionPreference='Stop'
Push-Location (Split-Path $PSScriptRoot)
try {
    $packages = cargo metadata --locked --format-version 1 --filter-platform x86_64-pc-windows-msvc
    if ($LASTEXITCODE) {throw 'cargo metadata failed'}
    $head = Get-Content "$PSScriptRoot\Notices.md" -Raw -Encoding UTF8
    $doc = [Text.StringBuilder]::new($head.TrimEnd())
    foreach ($p in ($packages | ConvertFrom-Json).packages) {
        if (!$p.source) {continue}
        $root = Split-Path $p.manifest_path
        if ($p.license -notmatch 'MIT') {throw "Check licensing for $($p.name)"}
        $license = Get-ChildItem $root -File | Where-Object Name -Match '^LICENSE-MIT(\.md)?$|^LICENSE(\.txt)?$' | Sort-Object Length | Select-Object -First 1
        if (Test-Path "$root\LICENSE-MIT.md") {$license=Get-Item "$root\LICENSE-MIT.md"}
        if (!$license) {throw "No license found for $($p.name)"}
        [void]$doc.Append("`n`n## $($p.name) $($p.version)`n`n$($p.license)`n")
        $parts = @($license) + @(Get-ChildItem $root -File | Where-Object Name -Match '^LICENSE-UNICODE$|^NOTICE(\..+)?$')
        foreach ($part in $parts) {
            $text = [IO.File]::ReadAllText($part.FullName).Trim()
            [void]$doc.Append("`n~~~~~text`n$text`n~~~~~`n")
        }
    }
    $dest = Join-Path (Get-Location) 'docs/THIRD_PARTY_NOTICES.md'
    $content = $doc.ToString().Replace("`r`n","`n")
    if ($Check) {
        if ([IO.File]::ReadAllText($dest).Replace("`r`n","`n") -cne $content) {throw 'Regenerate docs/THIRD_PARTY_NOTICES.md after checking the dependency licenses.'}
    } else {
        [IO.File]::WriteAllText($dest,$content,[Text.UTF8Encoding]::new($false))
    }
} finally {Pop-Location}
