#requires -Version 7.0
# Synthetic evidence only; never execute binaries from these archives.
$ErrorActionPreference = 'Stop'
$repo = (Resolve-Path -LiteralPath "$PSScriptRoot/..").Path
. "$repo/packaging/windows/preview-checks.ps1"
function Check-Failure([string]$Name, [string]$Pattern, [scriptblock]$Action) {
    try { $null = & $Action } catch {
        if ($_.Exception.Message -notmatch $Pattern) { throw }
        Write-Output "PASS $Name"
        return
    }
    throw "FAIL: $Name did not stop acceptance"
}

$hash = 'b' * 40
$branch = 'refs/heads/lite/implementation'
$origin = 'https://github.com/huykhue-maker/ctdozlite.git'
$ref = "$hash`t$branch"
Assert-PreviewRevision $hash $hash $branch $origin $ref $false
Write-Output 'PASS exact source'
Check-Failure 'wrong SHA' 'revision' { Assert-PreviewRevision $hash ('a' * 40) $branch $origin $ref $false }
Check-Failure 'dirty' 'revision' { Assert-PreviewRevision $hash $hash $branch $origin $ref $true }
Check-Failure 'wrong origin' 'revision' { Assert-PreviewRevision $hash $hash $branch "$origin.bad" $ref $false }
Check-Failure 'wrong branch' 'revision' { Assert-PreviewRevision $hash $hash 'refs/heads/main' $origin $ref $false }
Check-Failure 'stale remote' 'revision' { Assert-PreviewRevision $hash $hash $branch $origin (('a'*40) + "`t$branch") $false }
Check-Failure 'ambiguous remote' 'revision' { Assert-PreviewRevision $hash $hash $branch $origin @($ref,$ref) $false }

$dir = (New-Item -ItemType Directory -Path ([IO.Path]::Combine([IO.Path]::GetTempPath(), "Nhevio thử $([guid]::NewGuid())"))).FullName
try {
    $suite = Join-Path $dir 'suite.txt'
    $ok = 'test result: ok. 2 passed; 0 failed; 1 ignored; 0 measured; 0 filtered out; finished in 0.1s'
    Set-Content -LiteralPath $suite -Value @($ok,'warning: synthetic',$ok)
    $summary = Get-PreviewSuite $suite
    if ($summary.passed -ne 4 -or $summary.ignored -ne 2 -or $summary.warning_lines -ne 1) { throw 'FAIL summary' }
    Write-Output 'PASS counts'
    Set-Content -LiteralPath $suite -Value ($ok -replace '2 passed','0 passed')
    Check-Failure 'empty suite' 'suite' { Get-PreviewSuite $suite }
    Set-Content -LiteralPath $suite -Value @($ok,($ok -replace 'ok\.','FAILED.'))
    Check-Failure 'failed suite' 'suite' { Get-PreviewSuite $suite }
    Set-Content -LiteralPath $suite -Value ($ok -replace '0 filtered','1 filtered')
    Check-Failure 'filtered suite' 'suite' { Get-PreviewSuite $suite }

    $measurements = @(
        'test measure_group_events ... attempts=128 disabled_ns=44 enabled_ns=55 written=112 bytes=500 drain_us=45'
        foreach ($i in 0..5) { "SQLITE_REPLAY pass=$i rows=2048 elapsed_us=31" }
        foreach ($b in 'true','false') { 1..3 | ForEach-Object { "SYNC_V2_BATCH batched=$b rows=2048 elapsed_us=55 wal_bytes=150" } }
    )
    $ab = @(1..3 | ForEach-Object { 'NHEVIO_RUNTIME_AB {"enabled":true}'; 'NHEVIO_RUNTIME_AB {"enabled":false}' })
    $samples = Get-PreviewMeasurements $measurements $ab
    if ($samples.group_written -ne 112 -or $samples.group_not_observed -ne 16) { throw 'FAIL measurements' }
    Write-Output 'PASS measurements'
    Check-Failure 'missing SQLite pass' 'measurement' { Get-PreviewMeasurements ($measurements -replace 'pass=4','pass=1') $ab }
    Check-Failure 'one-sided A/B' 'measurement' { Get-PreviewMeasurements $measurements ($ab -replace 'false','true') }
    Check-Failure 'missing GROUP_ROSTER' 'measurement' { Get-PreviewMeasurements ($measurements -replace 'written=112','written=0') $ab }
    Check-Failure 'missing WAL' 'measurement' { Get-PreviewMeasurements $measurements[0..11] $ab }

    $archive = Join-Path $dir 'kit.zip'
    $sample = Join-Path $dir 'synthetic.txt'
    Set-Content -LiteralPath $sample -Value 'synthetic'
    $digest = (Get-FileHash -LiteralPath $sample).Hash
    $zip = [IO.Compression.ZipFile]::Open($archive,'Create')
    try { [void][IO.Compression.ZipFileExtensions]::CreateEntryFromFile($zip, $sample, 'App\Nhevio.exe') } finally { $zip.Dispose() }
    Assert-PreviewKit $archive @{ 'App/Nhevio.exe' = $digest }
    Write-Output 'PASS binary equality'
    Check-Failure 'missing fixture' 'missing' { Assert-PreviewKit $archive @{ 'TestKit/TestKitFixture.exe' = $digest } }
    Check-Failure 'stale binary' 'mismatch' { Assert-PreviewKit $archive @{ 'App/Nhevio.exe' = ('0' * 64) } }
    $zip = [IO.Compression.ZipFile]::Open($archive,'Update')
    try { [void]$zip.CreateEntry('app/nhevio.exe') } finally { $zip.Dispose() }
    Check-Failure 'duplicate identity' 'duplicate' { Assert-PreviewKit $archive @{ 'App/Nhevio.exe' = $digest } }
} finally {
    Remove-Item -LiteralPath $dir -Recurse -Force
}

$render = @{render_scope='interactive_egui'; frames=4; peak_image_textures=2; sqlite_quick_check=$true;
    worker_joined=$true; texture_handles_released=$true; datasets=@(1000,10000,50000)}
Assert-PreviewRender $render
Write-Output 'PASS interactive evidence'
foreach ($key in $render.Keys) {
    $missing = $render.Clone()
    $missing.Remove($key)
    Check-Failure "render missing $key" 'interactive' { Assert-PreviewRender $missing }
}
$render.frames = '4'
Check-Failure 'string instead of number' 'interactive' { Assert-PreviewRender $render }
$render.frames = 4
$render.worker_joined = 'false'
Check-Failure 'string instead of boolean' 'interactive' { Assert-PreviewRender $render }
$launcher = (Get-Content -LiteralPath "$repo/packaging/windows/try-preview.cmd" -Raw).Replace("`r",'').Trim()
if ($launcher -cnotmatch '(?m)^start "" /d "%~dp0Portable" "%~dp0Portable\\App\\Nhevio\.exe" --gui --data-dir "%~dp0\.temporary-profile"\z') {
    throw 'FAIL Preview profile launcher'
}
Write-Output 'PASS explicit launcher profile'
Check-Failure 'untrusted codec' 'checksum mismatch' { Expand-PreviewFfmpeg "$repo/Cargo.toml" "$repo/rejected.exe" }
