#requires -Version 7.0
# Exercise the exact production validator against synthetic archives. No real binary is executed.
$ErrorActionPreference = 'Stop'
$repo = (Resolve-Path (Join-Path $PSScriptRoot '..')).Path
. "$repo/packaging/windows/portable-input.ps1"
$version = '0.1.7-rc.10-preview.3'
$stageScript = Get-Content -LiteralPath "$repo/packaging/windows/stage-nhevio.ps1" -Raw
$NhevioRelease = New-NhevioRelease ('a' * 40) ('b' * 64) ('c' * 64)
if ($NhevioRelease.Version -cne $version -or [version]$NhevioRelease.NumericVersion -le [version]'0.1.7.9' -or
    !$stageScript.Contains('Get-NhevioVersion')) { throw 'FAIL version order or staging' }
Write-Output 'PASS Preview / RC.9 order'
foreach ($bad in @(@('', ('b'*64), ('c'*64)), @(('a'*40), ('b'*63), ('c'*64)), @(('a'*40), ('b'*64), ('z'*64)))) {
    $accepted = $false
    try { $null = New-NhevioRelease @bad; $accepted = $true } catch { if ($_.Exception.Message -notmatch 'SHA') { throw } }
    if ($accepted) { throw 'FAIL invalid pins' }
}
Write-Output 'PASS independent pins'
$stage = Join-Path ([IO.Path]::GetTempPath()) ("Nhevio thử nghiệm " + [guid]::NewGuid())
$src = Join-Path $stage 'source'
$exe = "$src/App/Nhevio.exe"
$manifest = "$src/SHA256SUMS.txt"
$archive = "$stage/Portable.zip"

function Test-Bundle([string] $Case, [string] $Reason, [string] $Extra = '') {
    $zip = [IO.Compression.ZipFile]::Open($archive, 'Create')
    try {
        foreach ($f in Get-ChildItem -Recurse -LiteralPath $src -File) {
            $name = [IO.Path]::GetRelativePath($src, $f.FullName).Replace('\','/')
            if ($Case -eq 'backslash') { $name = $name.Replace('/','\') }
            [void][IO.Compression.ZipFileExtensions]::CreateEntryFromFile($zip, $f.FullName, $name)
        }
        if ($Extra) { [void]$zip.CreateEntry($Extra) }
    } finally { $zip.Dispose() }
    $pin = $NhevioRelease.Clone()
    if ($Case -ne 'outer-sha') { $pin.ZipHash = (Get-FileHash -LiteralPath $archive).Hash }
    if ($Case -ne 'exe-sha') { $pin.ExeHash = (Get-FileHash -LiteralPath $exe).Hash }
    $message = ''
    try { Expand-VerifiedPortable $archive "$stage/$Case" $pin }
    catch { $message = $_.Exception.Message }
    if (($Reason -and $message -notmatch $Reason) -or (!$Reason -and $message)) {
        throw "FAIL $Case ($message)"
    }
    Remove-Item -LiteralPath $archive
    Write-Output "PASS $Case"
}

function Write-Checksums {
    $rows = foreach ($f in Get-ChildItem -LiteralPath $src -File -Recurse) {
        if ($f.Name -eq 'SHA256SUMS.txt') { continue }
        $name = [IO.Path]::GetRelativePath($src, $f.FullName).Replace('\','/')
        (Get-FileHash -LiteralPath $f.FullName).Hash.ToLowerInvariant() + '  ' + $name
    }
    Set-Content -LiteralPath $manifest -Value $rows -Encoding ascii
}

try {
    [void][IO.Directory]::CreateDirectory("$src/App/branding")
    [void][IO.Directory]::CreateDirectory("$src/App/licenses")
    foreach ($name in 'README_VI.md', 'App/README.md', 'App/CHANGELOG.md', 'App/LICENSE-MIT',
        'App/LICENSE-APACHE', 'App/RUN_LITE_WINDOWS.md', 'App/RUNTIME_LOG_SPEC.md',
        'App/OBSERVABILITY_MAP.md', 'App/branding/logo.svg', 'App/branding/app.ico',
        'App/licenses/BeVietnamPro-OFL.txt','App/licenses/OpenSans-OFL.txt',
        'App/licenses/NotoEmoji-OFL.txt','App/licenses/TWEMOJI-LICENSE-GRAPHICS.txt','App/VCRUNTIME140.dll') {
        Set-Content -LiteralPath "$src/$name" -Value 'synthetic fixture'
    }
    Copy-Item -LiteralPath "$repo/tools/windows-testkit/START_NHEVIO.cmd" -Destination $src
    @('Product=Nhevio', "Version=$($NhevioRelease.Version)", "Commit=$($NhevioRelease.Commit)") |
        Set-Content -LiteralPath "$src/App/VERSION.txt"
    $bytes = [byte[]]::new(256)
    ([byte[]](77,90)).CopyTo($bytes, 0)
    $bytes[60] = 96
    ([byte[]](80,69,0,0,100,134)).CopyTo($bytes, 96)
    ([byte[]](11,2)).CopyTo($bytes, 120)
    $bytes[188] = 2
    [IO.File]::WriteAllBytes($exe, $bytes)
    Write-Checksums
    Test-Bundle 'valid' ''
    Test-Bundle 'backslash' ''
    New-InstalledManifest "$stage/valid" "$repo/docs/lite/INSTALL_WINDOWS.md"
    $installRows = @(Get-Content -LiteralPath "$stage/valid/SHA256SUMS.txt")
    if ($installRows.Length -ne 17) { throw 'FAIL installed manifest count' }
    foreach ($row in $installRows) {
        if ($row -cnotmatch '^([0-9a-f]{64})  (App/.+|HUONG_DAN\.md)$' -or
            (Get-FileHash -LiteralPath "$stage/valid/$($Matches[2])").Hash -ine $Matches[1]) {
            throw 'FAIL installed manifest'
        }
    }
    Write-Output 'PASS installed manifest'

    Test-Bundle 'outer-sha' 'SHA-256 ZIP'
    Test-Bundle 'exe-sha' 'binary'
    Test-Bundle 'duplicate' 'Trùng tên' 'app/nHEVIO.exe'
    Test-Bundle 'escape' 'ngoài danh sách' '../escaped.txt'
    Test-Bundle 'absolute' 'ngoài danh sách' 'C:\bad.txt'
    Test-Bundle 'codec' 'ngoài danh sách' 'App/ffmpeg.exe'
    Test-Bundle 'private' 'ngoài danh sách' 'App/session.json'
    Test-Bundle 'dev' 'ngoài danh sách' 'TestKit/TestKit.exe'
    Test-Bundle 'module' 'ngoài danh sách' 'App/zproto.wasm'
    Test-Bundle 'dll' 'ngoài danh sách' 'App/other.dll'
    $rows = Get-Content -LiteralPath $manifest
    Add-Content -LiteralPath $manifest -Value $rows[0]
    Test-Bundle 'manifest-duplicate' 'trùng trong manifest'
    Set-Content -LiteralPath $manifest -Value $rows[1..($rows.Length-1)]
    Test-Bundle 'manifest-missing' 'Manifest thiếu'
    Set-Content -LiteralPath $manifest -Value $rows
    Add-Content -LiteralPath "$src/App/README.md" -Value 'tampered'
    Test-Bundle 'manifest-tamper' 'Sai SHA-256'
    $bytes[188] = 3
    [IO.File]::WriteAllBytes($exe, $bytes)
    Write-Checksums
    Test-Bundle 'console' 'GUI subsystem'
    $bytes[188] = 2
    [IO.File]::WriteAllBytes($exe, $bytes)
    Add-Content -LiteralPath "$src/START_NHEVIO.cmd" -Value 'changed'
    Write-Checksums
    Test-Bundle 'args' 'Launcher'
    Add-Content -LiteralPath "$src/App/VERSION.txt" -Value 'other'
    Write-Checksums
    Test-Bundle 'identity' 'commit'
} finally {
    if (Test-Path -LiteralPath $stage) { Remove-Item -LiteralPath $stage -Recurse -Force }
}

# Guard the current declarative scope. A new shell hook deserves explicit review.
$inno = Get-Content -LiteralPath "$repo/packaging/windows/nhevio.iss" -Raw
$inno += Get-Content -LiteralPath "$repo/packaging/windows/profile-cleanup.iss" -Raw
if ($inno -notmatch '(?m)^PrivilegesRequired=lowest\s*$' -or
    $inno -notmatch '(?m)^SetupArchitecture=x64\s*$' -or
    !$inno.Contains('AppVersion={#ProductVersion}') -or !$inno.Contains('VersionInfoVersion={#NumericVersion}') -or
    $inno -match '(?im)PrivilegesRequiredOverridesAllowed|\[(Registry|UninstallRun|UninstallDelete)\]|\b(Exec|ShellExec|RegWrite\w*|CreateService|Set-MpPreference|Set-ExecutionPolicy)\s*\(') {
    throw 'FAIL policy'
}
$launch = @($inno -split '\r?\n' | Where-Object { $_ -match 'Filename:' })
if ($launch.Count -ne 4 -or ($launch | Where-Object {
    !$_.Contains('Filename: "{#Exe}"; Parameters: "{#Args}"; WorkingDir: "{app}"')
})) { throw 'FAIL direct launch' }
if ($inno -notmatch '(?m)^Name: "startup"; .*Flags: unchecked\s*$' -or
    $inno -notmatch '(?m)^#define Data "\{localappdata\}\\Nhevio\\Data"\s*$' -or
    $inno -notmatch '(?m)^#define Exe "\{app\}\\App\\Nhevio.exe"\s*$') {
    throw 'FAIL installed defaults'
}
Write-Output 'PASS policy / direct launch / defaults'
if (!$inno.Contains('UninstallSilent') -or !$inno.Contains('usPostUninstall') -or
    ([regex]::Matches($inno, 'MB_DEFBUTTON2, IDNO')).Count -ne 2 -or
    $inno -notmatch 'Flags: postinstall nowait skipifsilent unchecked' -or
    !$inno.Contains('ctdozlite.lock') -or !$inno.Contains('ShortcutMatches') -or
    $inno -match '(?i)\bDelTree\s*\(') { throw 'FAIL protected uninstall / upgrade' }
Write-Output 'PASS guarded uninstall / upgrade'

function Assert-Rejected([scriptblock] $Action, [string] $Reason) {
    try { & $Action | Out-Null }
    catch {
        if ($_.Exception.Message -notmatch $Reason) { throw }
        Write-Output "PASS rejected $Reason"
        return
    }
    throw "FAIL expected rejection $Reason"
}

try {
    [void][IO.Directory]::CreateDirectory($stage)
    $setupFile = Join-Path $stage 'Nhevio-Windows-x64-Setup.exe'
    Set-Content -LiteralPath $setupFile -Value 'synthetic only'
    $sha = (Get-FileHash -LiteralPath $setupFile).Hash.ToLowerInvariant()
    "$sha  Nhevio-Windows-x64-Setup.exe" | Set-Content -LiteralPath "$stage/SHA256SUMS.txt"
    $record = @{
        binary = $NhevioRelease.Clone()
        compiler = '7.1.1'
        packagingCommit = $NhevioRelease.Commit
        setupSha256 = $sha
        installedManifestSha256 = 'd' * 64
        installerSourceSha256 = (Get-FileHash "$repo/packaging/windows/nhevio.iss").Hash
        cleanupSourceSha256 = (Get-FileHash "$repo/packaging/windows/profile-cleanup.iss").Hash
        bytes = (Get-Item -LiteralPath $setupFile).Length
    }
    $record | ConvertTo-Json | Set-Content -LiteralPath "$stage/build.json"
    $null = Get-VerifiedSetup $setupFile $sha $NhevioRelease
    Write-Output 'PASS Setup identity'
    Assert-Rejected { Get-VerifiedSetup $setupFile ('a'*64) $NhevioRelease } 'SHA-256 Setup'
    $record.binary.Version = '0.1.7-rc.9'
    $record | ConvertTo-Json | Set-Content -LiteralPath "$stage/build.json"
    Assert-Rejected { Get-VerifiedSetup $setupFile $sha $NhevioRelease } 'Portable .Version'
    $record.packagingCommit = 'e' * 40
    $record | ConvertTo-Json | Set-Content -LiteralPath "$stage/build.json"
    Assert-Rejected { Get-VerifiedSetup $setupFile $sha $NhevioRelease } 'provenance'
    Assert-Rejected { Assert-ReleaseEvidence @{} $stage $sha } 'openBlockers'
    $report = @{ setupSha256 = $sha; openBlockers = 0; checks = @{} }
    Assert-Rejected { Assert-ReleaseEvidence $report $stage $sha } 'regression'
    foreach ($check in $NhevioChecks) {
        Set-Content -LiteralPath "$stage/$check.md" -Value "synthetic $check"
        $report.checks[$check] = @{ status = 'PASS'; sha256 = (Get-FileHash "$stage/$check.md").Hash }
    }
    Assert-ReleaseEvidence $report $stage $sha
    $report.checks.shortcuts.file = '../outside.md'
    Assert-Rejected { Assert-ReleaseEvidence $report $stage $sha } 'Tên biên bản'
    $report.checks.shortcuts.file = 'windows-install.md'
    $report.checks.shortcuts.sha256 = $report.checks['windows-install'].sha256
    Assert-ReleaseEvidence $report $stage $sha
    Write-Output 'PASS complete synthetic index with shared reports'
    Assert-Rejected { Assert-ReleaseEvidence $report $stage ('a'*64) } 'ứng viên'
    $report.checks.rollback.status = 'SKIP'
    Assert-Rejected { Assert-ReleaseEvidence $report $stage $sha } 'rollback'
    $report.checks.rollback.status = 'PASS'
    Add-Content -LiteralPath "$stage/upgrade.md" -Value 'changed'
    Assert-Rejected { Assert-ReleaseEvidence $report $stage $sha } 'bằng chứng'
    $report.openBlockers = 1
    Assert-Rejected { Assert-ReleaseEvidence $report $stage $sha } 'openBlockers'
} finally {
    if (Test-Path -LiteralPath $stage) { Remove-Item -LiteralPath $stage -Recurse -Force }
}
