[CmdletBinding()]
param(
    [Parameter(Mandatory)][string] $AppDirectory,
    [Parameter(Mandatory)][string] $TestKitExe,
    [Parameter(Mandatory)][string] $FixtureExe,
    [Parameter(Mandatory)][string] $OutputDirectory,
    [string] $SmokeFfmpeg,
    [string] $EvidenceDirectory
)
$ErrorActionPreference = 'Stop'
$app = (Resolve-Path -LiteralPath $AppDirectory).Path
$exe = (Resolve-Path -LiteralPath $TestKitExe).Path
$output = (New-Item -ItemType Directory -Path $OutputDirectory -Force).FullName
$stage = Join-Path ([IO.Path]::GetTempPath()) ('zalo-testkit-' + [Guid]::NewGuid())
$root = Join-Path $stage 'bundle'
$zip = Join-Path $output 'Nhevio-Windows-x64-Developer-TestKit.zip'
$dailyZip = Join-Path $output 'Nhevio-Windows-x64-Portable.zip'
if ($EvidenceDirectory) {
    $EvidenceDirectory = (New-Item -ItemType Directory -Path $EvidenceDirectory -Force).FullName
}

function Write-Manifest([string] $Directory) {
    Get-ChildItem -LiteralPath $Directory -Recurse -File | Sort-Object FullName | ForEach-Object {
        '{0}  {1}' -f (Get-FileHash -LiteralPath $_.FullName -Algorithm SHA256).Hash.ToLowerInvariant(),
            [IO.Path]::GetRelativePath($Directory, $_.FullName).Replace('\','/')
    } | Set-Content -LiteralPath "$Directory/SHA256SUMS.txt" -Encoding ascii
}

function Verify-Manifest([string] $Directory) {
    foreach ($line in Get-Content -LiteralPath "$Directory/SHA256SUMS.txt") {
        if ($line -notmatch '^([a-f0-9]{64})  (.+)$') { throw 'Invalid SHA-256 manifest row.' }
        $expectedHash = $Matches[1]
        $name = $Matches[2]
        if ((Get-FileHash -LiteralPath (Join-Path $Directory $name) -Algorithm SHA256).Hash -ine $expectedHash) {
            throw "Checksum mismatch: $name"
        }
    }
}
try {
    New-Item -ItemType Directory -Path "$root/App", "$root/TestKit", "$root/Reports" -Force | Out-Null
    foreach ($entry in Get-ChildItem -LiteralPath $app) {
        if ($entry.Name -eq 'SHA256SUMS.txt') { continue }
        if ($entry.Name -match '^ffmpeg' -or $entry.Name -in @('session.json', 'accounts')) {
            throw 'Unexpected app payload.'
        }
        Copy-Item -LiteralPath $entry.FullName -Destination "$root/App" -Recurse
    }
    Copy-Item -LiteralPath $exe -Destination "$root/TestKit/TestKit.exe"
    Copy-Item -LiteralPath $FixtureExe -Destination "$root/TestKit/TestKitFixture.exe"
    # MSVC was resolved when staging App. Stage the same app-local CRT alongside both tools.
    Get-ChildItem -LiteralPath "$root/App" -Filter '*.dll' -File | ForEach-Object {
        Copy-Item -LiteralPath $_.FullName -Destination "$root/TestKit"
    }
    $system32 = Join-Path $env:WINDIR 'System32'
    foreach ($binary in Get-ChildItem -LiteralPath "$root/TestKit" -File | Where-Object { $_.Extension -in @('.dll','.exe') }) {
        $imports = & dumpbin /nologo /dependents $binary.FullName
        if ($LASTEXITCODE -ne 0) { throw 'TestKit PE import inspection failed.' }
        foreach ($line in $imports) {
            if ($line -notmatch '^\s+([A-Za-z0-9_.-]+\.dll)\s*$') { continue }
            $dll = $Matches[1]
            if ($dll -match '^(api-ms-win-|ext-ms-win-)') { continue }
            if ($dll -match '^(msvcp140(?:_[A-Za-z0-9_]+)?|vcruntime140(?:_1)?|concrt140|vcomp140|vccorlib140)\.dll$') {
                if (!(Test-Path -LiteralPath (Join-Path "$root/TestKit" $dll))) {
                    throw "Expected app-local MSVC DLL for TestKit: $dll"
                }
            } elseif (!(Test-Path -LiteralPath (Join-Path "$root/TestKit" $dll)) -and !(Test-Path -LiteralPath (Join-Path $system32 $dll))) {
                throw "Missing TestKit dependency: $dll"
            }
        }
    }
    Copy-Item -LiteralPath (Join-Path $PSScriptRoot '../../scripts/benchmark-windows.ps1') -Destination "$root/TestKit"
    foreach ($name in @('RUN_TEST.cmd','START_NHEVIO.cmd','README_VI.md')) {
        Copy-Item -LiteralPath (Join-Path $PSScriptRoot $name) -Destination $root
    }
    Set-Content -LiteralPath "$root/Reports/README.txt" -Value 'Local TestKit reports are written here.' -Encoding ascii
    Write-Manifest $root

    $daily = (New-Item -ItemType Directory -Path (Join-Path $stage 'daily')).FullName
    Copy-Item -LiteralPath "$root/App", "$root/START_NHEVIO.cmd" -Destination $daily -Recurse
    Copy-Item -LiteralPath (Join-Path $PSScriptRoot '../../docs/lite/RUN_LITE_WINDOWS.md') -Destination "$daily/README_VI.md"
    Write-Manifest $daily
    Compress-Archive -Path (Join-Path $daily '*') -DestinationPath $dailyZip -Force
    $dailyUnpacked = Join-Path $stage ('Nhevio ' + [char]0x1EE9 + 'ng d' + [char]0x1EE5 + 'ng')
    Expand-Archive -LiteralPath $dailyZip -DestinationPath $dailyUnpacked
    $dailyEntries = @(Get-ChildItem -LiteralPath $dailyUnpacked -Force | ForEach-Object Name)
    if (Compare-Object @('App','START_NHEVIO.cmd','README_VI.md','SHA256SUMS.txt') $dailyEntries) {
        throw 'Unexpected daily package contents.'
    }
    if (Get-ChildItem -LiteralPath "$dailyUnpacked/App" -File -Recurse | Where-Object Name -Match '(TestKit|^ffmpeg)') {
        throw 'Unexpected development or FFmpeg file in the daily package.'
    }
    Verify-Manifest $dailyUnpacked
    $dailyVersion = Join-Path $stage 'daily-version.txt'
    $versionProbe = Start-Process -FilePath "$dailyUnpacked/App/Nhevio.exe" -ArgumentList '--version' -WorkingDirectory $dailyUnpacked -RedirectStandardOutput $dailyVersion -PassThru
    if (!$versionProbe.WaitForExit(15000)) {
        $versionProbe.Kill()
        $versionProbe.WaitForExit()
        throw 'Daily package version check timed out.'
    }
    $versionProbe.WaitForExit()
    . "$PSScriptRoot/../../packaging/windows/portable-input.ps1"
    $expectedVersion = Get-NhevioVersion
    if ($versionProbe.ExitCode -ne 0 -or (Get-Content -LiteralPath $dailyVersion -Raw).Trim() -cne "Nhevio v$expectedVersion") {
        throw 'Daily package version check failed.'
    }

    Compress-Archive -Path (Join-Path $root '*') -DestinationPath $zip -Force
    $appBytes = (Get-Item -LiteralPath "$root/App/Nhevio.exe").Length
    $kitBytes = (Get-Item -LiteralPath "$root/TestKit/TestKit.exe").Length
    $fixtureBytes = (Get-Item -LiteralPath "$root/TestKit/TestKitFixture.exe").Length
    Write-Output "::notice title=Portable component sizes::App=$appBytes TestKit=$kitBytes fixture=$fixtureBytes"
    $unpacked = Join-Path $stage ('B' + [char]0x1ED9 + ' ki' + [char]0x1EC3 + 'm th' + [char]0x1EED)
    Expand-Archive -LiteralPath $zip -DestinationPath $unpacked
    Verify-Manifest $unpacked
    foreach ($path in @('App/LICENSE-MIT', 'App/LICENSE-APACHE', 'App/CHANGELOG.md',
        'App/VERSION.txt', 'App/branding/logo.svg', 'App/branding/app.ico', 'SHA256SUMS.txt')) {
        if (!(Test-Path -LiteralPath (Join-Path $unpacked $path) -PathType Leaf)) {
            throw "Missing portable deliverable: $path"
        }
    }

    # Verify that selecting a saved-profile copy does not fall back to the new bundle.
    $profileRoot = New-Item -ItemType Directory -Path "${unpacked} profiles"
    foreach ($label in @('original profile', 'rollback copy')) {
        $profile = New-Item -ItemType Directory -Path (Join-Path $profileRoot.FullName $label)
        $stdout = Join-Path $profileRoot.FullName 'data-dir.txt'
        $appPath = Join-Path $unpacked 'App/Nhevio.exe'
        $probeArgs = @('--data-dir', ('"{0}"' -f $profile.FullName), '--print-data-dir')
        $probe = Start-Process -FilePath $appPath -WorkingDirectory $unpacked -ArgumentList $probeArgs -RedirectStandardOutput $stdout -PassThru
        if (!$probe.WaitForExit(15000)) {
            $probe.Kill()
            $probe.WaitForExit()
            throw 'Portable profile selection timed out.'
        }
        $probe.WaitForExit()
        if ($probe.ExitCode -ne 0 -or (Get-Content -LiteralPath $stdout -Raw).Trim() -ne $profile.FullName) {
            throw 'Portable EXE chose an unexpected profile directory.'
        }
    }
    Write-Output '::notice title=Portable profile verification::Explicit Unicode original and rollback directories verified in the extracted bundle'
    & (Join-Path $unpacked 'RUN_TEST.cmd') --ci-preflight
    if ($LASTEXITCODE -ne 0) { throw "Extracted TestKit preflight exited $LASTEXITCODE" }
    $report = @(Get-ChildItem -LiteralPath "$unpacked/Reports" -Directory)
    if ($report.Count -ne 1) { throw 'Expected exactly one extracted preflight report.' }
    $result = Get-Content -LiteralPath "$($report[0].FullName)/BENCHMARK.json" -Raw | ConvertFrom-Json
    if ($result.schema_version -ne 1 -or $result.toolkit_version -ne '2.0.0' -or $result.mode -ne 'ci_preflight' -or
        !($result.steps | Where-Object { $_.name -eq 'package' -and $_.status -eq 'pass' })) {
        throw 'Preflight did not verify the staged package.'
    }
    $handoff = [IO.Compression.ZipFile]::OpenRead("$($report[0].FullName)/AI_HANDOFF.zip")
    try {
        $expected = @('REPORT.html','SUMMARY.md','HARDWARE.json','BENCHMARK.json','METRICS.csv','ERRORS.log','OPTIMIZATION_RECOMMENDATIONS.md')
        if (Compare-Object $expected @($handoff.Entries.FullName)) { throw 'Invalid handoff contents.' }
    } finally { $handoff.Dispose() }
    if ($SmokeFfmpeg) {
        Copy-Item -LiteralPath $SmokeFfmpeg -Destination "$unpacked/App/ffmpeg.exe"
    }
    $automatic = Start-Process -FilePath "$unpacked/TestKit/TestKit.exe" -ArgumentList '--ci-automatic' -PassThru -Wait
    if ($automatic.ExitCode -ne 0) { throw "TestKit automatic pipeline exited $($automatic.ExitCode)" }
    $archive = [IO.Compression.ZipFile]::OpenRead("$unpacked/Reports/AI_HANDOFF_ALL.zip")
    try {
        if (Compare-Object $expected @($archive.Entries.FullName)) { throw 'Invalid automatic handoff contents.' }
        $reader = [IO.StreamReader]::new($archive.GetEntry('BENCHMARK.json').Open())
        try { $automaticReport = $reader.ReadToEnd() | ConvertFrom-Json } finally { $reader.Dispose() }
        if ($automaticReport.mode -ne 'ci_automatic' -or $automaticReport.run_outcome -ne 'pass' -or
            $automaticReport.execution_scope.gui -ne 'not_exercised' -or $automaticReport.execution_scope.live_calls -or
            (Compare-Object @(1000,10000,50000) @($automaticReport.subsystems.datasets)) -or
            !$automaticReport.subsystems.sqlite_quick_check -or !$automaticReport.subsystems.worker_joined -or !$automaticReport.subsystems.synthetic_audio_mp3_bytes) {
            throw 'Automatic workload evidence is incomplete.'
        }
        if ($SmokeFfmpeg -and $automaticReport.media.status -ne 'pass') { throw 'TestKit software H.264 fixture failed.' }
    } finally { $archive.Dispose() }
    if ($EvidenceDirectory) {
        Copy-Item -LiteralPath "$unpacked/Reports/AI_HANDOFF_ALL.zip" -Destination "$EvidenceDirectory/AI_HANDOFF_HEADLESS.zip"
    }
    $cancelled = Start-Process -FilePath "$unpacked/TestKit/TestKit.exe" -ArgumentList '--ci-automatic-cancelled' -PassThru -Wait
    if ($cancelled.ExitCode -ne 0) { throw "TestKit cancellation exited $($cancelled.ExitCode)" }
    $archive = [IO.Compression.ZipFile]::OpenRead("$unpacked/Reports/AI_HANDOFF_ALL.zip")
    try {
        $reader = [IO.StreamReader]::new($archive.GetEntry('BENCHMARK.json').Open())
        try { $partial = $reader.ReadToEnd() | ConvertFrom-Json } finally { $reader.Dispose() }
        if ($partial.run_outcome -ne 'cancelled' -or $partial.sample_count -ne 0 -or
            @($partial.steps | Where-Object { $_.reason -eq 'cancelled' -and $_.status -eq 'skip' }).Count -ne 6) {
            throw 'The partial handoff did not preserve cancellation.'
        }
    } finally { $archive.Dispose() }
    $cancelled = Start-Process -FilePath "$unpacked/TestKit/TestKit.exe" -ArgumentList '--ci-automatic-cancel-after-package' -PassThru -Wait
    if ($cancelled.ExitCode -ne 0) { throw "TestKit in-progress cancellation exited $($cancelled.ExitCode)" }
    $archive = [IO.Compression.ZipFile]::OpenRead("$unpacked/Reports/AI_HANDOFF_ALL.zip")
    try {
        $reader = [IO.StreamReader]::new($archive.GetEntry('BENCHMARK.json').Open())
        try { $partial = $reader.ReadToEnd() | ConvertFrom-Json } finally { $reader.Dispose() }
        if ($partial.run_outcome -ne 'cancelled' -or $partial.sample_count -ne 0 -or
            !($partial.steps | Where-Object { $_.name -eq 'version_runtime' -and $_.status -eq 'pass' }) -or
            !($partial.steps | Where-Object { $_.name -eq 'real_usage' -and $_.status -eq 'skip' }) -or
            @($partial.steps | Where-Object { $_.reason -eq 'cancelled' -and $_.status -eq 'skip' }).Count -ne 4) {
            throw 'The partial handoff discarded completed checks or misreported skipped stages.'
        }
    } finally { $archive.Dispose() }
    Write-Output '::notice title=TestKit automatic verification::Synthetic workload and handoff, cancellation before start and after package verification, Unicode extraction path'
    foreach ($archivePath in @($dailyZip, $zip)) {
        $archiveInfo = Get-Item -LiteralPath $archivePath
        $sha = (Get-FileHash -LiteralPath $archivePath -Algorithm SHA256).Hash.ToLowerInvariant()
        $evidence = '{0} | SHA-256 {1} | {2} bytes' -f $archiveInfo.Name, $sha, $archiveInfo.Length
        if ($env:GITHUB_STEP_SUMMARY) { $evidence >> $env:GITHUB_STEP_SUMMARY }
        Write-Output "::notice title=Nhevio ZIP::$evidence"
    }
} finally {
    Remove-Item -LiteralPath $stage -Recurse -Force
}
