#requires -Version 7.0
# Exercise the exact production validator against synthetic archives. No real binary is executed.
$ErrorActionPreference = 'Stop'
$repo = (Resolve-Path (Join-Path $PSScriptRoot '..')).Path
. "$repo/packaging/windows/portable-input.ps1"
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
if ($inno -notmatch '(?m)^PrivilegesRequired=lowest\s*$' -or
    $inno -notmatch '(?m)^SetupArchitecture=x64\s*$' -or
    !$inno.Contains('#define ProductVersion "' + $NhevioRelease.Version + '"') -or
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
