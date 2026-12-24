param([Parameter(Mandatory)][string]$Binary)
$ErrorActionPreference='Stop'
$binary=(Get-Item -LiteralPath $Binary).FullName
function Read-SunShiftOutput([string]$Option) {
    $info = [Diagnostics.ProcessStartInfo]::new($binary,$Option)
    $info.UseShellExecute=$false
    $info.CreateNoWindow=$true
    $info.RedirectStandardOutput=$true
    $info.RedirectStandardError=$true
    $p=[Diagnostics.Process]::Start($info)
    try {
        $stdout=$p.StandardOutput.ReadToEndAsync()
        $stderr=$p.StandardError.ReadToEndAsync()
        if (!$p.WaitForExit(30000)) { $p.Kill(); throw "$Option timed out" }
        if ($p.ExitCode -ne 0 -or !$stdout.Result.Trim()) {throw "$Option failed ($($p.ExitCode)): $($stderr.Result)"}
        return $stdout.Result
    } finally { $p.Dispose() }
}
$help = Read-SunShiftOutput '--help'
foreach ($option in '--status','--restore','--auto','--time','--repair','--diagnostics','--licenses') {
    if (!$help.Contains($option)) {throw "Missing help for $option"}
}
$status=Read-SunShiftOutput '--status'
if ($status -notmatch 'SunShift') {throw 'Missing status'}
$diagnostics=Read-SunShiftOutput '--diagnostics'
if ($diagnostics -match '(?i)[a-z]:[\\/]|\\Users\\|(?<!\d)-?\d{1,3}\.\d{2,}\s*,\s*-?\d{1,3}\.\d{2,}') {throw 'Diagnostics contain a local path or coordinates'}
$licenses=Read-SunShiftOutput '--licenses'
foreach ($term in 'GeoNames','MIT License','Unicode','winresource') {
    if (!$licenses.Contains($term)) {throw "Missing notice: $term"}
}
'Read-only CLI smoke tests passed.'

