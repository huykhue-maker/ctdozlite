#requires -Version 7.0
[CmdletBinding()]
param(
    [Parameter(Mandatory)][string] $PortableZip,
    [Parameter(Mandatory)][string] $Commit,
    [Parameter(Mandatory)][string] $ZipSha256,
    [Parameter(Mandatory)][string] $ExeSha256,
    [string] $IsccPath,
    [switch] $VerifyOnly
)
$ErrorActionPreference = 'Stop'
$repo = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot '..')).Path
. (Join-Path $repo 'packaging/windows/portable-input.ps1')

function Find-InnoCompiler {
    $paths = if ($IsccPath) {
        $IsccPath
    } else {
        foreach ($base in @($env:ProgramFiles, ${env:ProgramFiles(x86)}, "$env:LOCALAPPDATA\Programs")) {
            if ($base) { Join-Path $base 'Inno Setup 7\ISCC.exe' }
        }
        foreach ($key in @('HKCU:', 'HKLM:')) {
            $reg = "$key\Software\Microsoft\Windows\CurrentVersion\Uninstall\Inno Setup 7_is1"
            $dir = (Get-ItemProperty -LiteralPath $reg -ErrorAction SilentlyContinue).InstallLocation
            if ($dir) { Join-Path $dir 'ISCC.exe' }
        }
        (Get-Command ISCC.exe -CommandType Application -ErrorAction SilentlyContinue).Source
    }
    foreach ($path in $paths) {
        if (!$path -or !(Test-Path -LiteralPath $path -PathType Leaf)) { continue }
        $item = Get-Item -LiteralPath $path
        if ($item.Name -ine 'ISCC.exe' -or ([string]$item.VersionInfo.ProductName).Trim() -cne 'Inno Setup') { continue }
        # ISCC 7.1.1 reports 0.0.0.0 in the PE resource. Query the compiler engine itself.
        $engine = & $item.FullName --version 2>$null
        if ($LASTEXITCODE -eq 0 -and "$engine".Trim() -match '^7\.1\.\d+$') {
            return @{ Path = $item.FullName; Version = "$engine".Trim() }
        }
    }
    throw 'Cần Inno Setup 7.1.x x64 (đã thử 7.1.1). Xem docs/lite/INSTALL_WINDOWS.md hoặc dùng -IsccPath.'
}

$NhevioRelease = New-NhevioRelease $Commit $ZipSha256 $ExeSha256
$head = & git -C $repo rev-parse HEAD
if ($LASTEXITCODE -ne 0 -or $head -cne $Commit) { throw 'Checkout phải khớp commit đã xác minh của Portable.' }
$changes = & git -C $repo status --porcelain --untracked-files=no
if ($LASTEXITCODE -ne 0 -or $changes) { throw 'Cần checkout sạch trước khi đóng gói.' }
if (!(Test-Path -LiteralPath $PortableZip -PathType Leaf)) {
    throw "Không tìm thấy Portable RC.10 Preview. Dùng -PortableZip để chỉ định ZIP đã xác minh."
}
$stage = Join-Path ([IO.Path]::GetTempPath()) ("nhevio-setup-" + [guid]::NewGuid())
[void][IO.Directory]::CreateDirectory($stage)
try {
    $payload = Join-Path $stage 'payload'
    Expand-VerifiedPortable $PortableZip $payload $NhevioRelease
    Write-Host "Đã xác minh ZIP, manifest và EXE $($NhevioRelease.Commit)"
    if ($IsWindows) {
        $exe = Get-Item -LiteralPath (Join-Path $payload 'App/Nhevio.exe')
        if ($exe.VersionInfo.ProductName -cne 'Nhevio' -or $exe.VersionInfo.ProductVersion -cne $NhevioRelease.Version) {
            throw 'Sai metadata Nhevio.exe.'
        }
    }
    if ($VerifyOnly) { return }
    if (!$IsWindows -or [Runtime.InteropServices.RuntimeInformation]::ProcessArchitecture -ne 'X64') {
        throw 'Cần PowerShell 7 x64 trên Windows.'
    }
    $iscc = Find-InnoCompiler
    Copy-Item -LiteralPath (Join-Path $repo 'packaging/windows/nhevio.iss') -Destination $stage
    Copy-Item -LiteralPath (Join-Path $repo 'packaging/windows/profile-cleanup.iss') -Destination $stage
    New-InstalledManifest $payload (Join-Path $repo 'docs/lite/INSTALL_WINDOWS.md')
    & $iscc.Path "/DProductVersion=$($NhevioRelease.Version)" "/DNumericVersion=$($NhevioRelease.NumericVersion)" (Join-Path $stage 'nhevio.iss')
    if ($LASTEXITCODE -ne 0) { throw "ISCC thất bại ($LASTEXITCODE)." }
    $setup = Get-Item -LiteralPath "$stage/output/Nhevio-Windows-x64-Setup.exe"
    if ($setup.VersionInfo.FileVersion.Trim() -cne $NhevioRelease.NumericVersion -or
        $setup.VersionInfo.ProductName.Trim() -cne 'Nhevio' -or $setup.VersionInfo.ProductVersion.Trim() -cne $NhevioRelease.Version) {
        throw 'Sai metadata Setup.'
    }
    $hash = (Get-FileHash -LiteralPath $setup.FullName -Algorithm SHA256).Hash.ToLowerInvariant()
    $stamp = [datetime]::UtcNow.ToString('yyyyMMddTHHmmssfffZ')
    $out = (New-Item -ItemType Directory -Path "$repo/dist/nhevio-installer/$($NhevioRelease.Version)-$stamp").FullName
    $dest = Join-Path $out $setup.Name
    [IO.File]::Copy($setup.FullName, $dest, $false)
    if ((Get-FileHash -LiteralPath $dest).Hash -ine $hash) { throw 'Sai SHA-256 sau khi sao chép Setup.' }
    "$hash  $($setup.Name)" | Set-Content -LiteralPath "$out/SHA256SUMS.txt" -Encoding ascii
    @{
        binary = $NhevioRelease
        packagingCommit = $head
        compiler = $iscc.Version
        installerSourceSha256 = (Get-FileHash -LiteralPath "$stage/nhevio.iss").Hash
        cleanupSourceSha256 = (Get-FileHash -LiteralPath "$stage/profile-cleanup.iss").Hash
        installedManifestSha256 = (Get-FileHash -LiteralPath "$payload/SHA256SUMS.txt").Hash
        setupSha256 = $hash
        bytes = $setup.Length
    } | ConvertTo-Json | Set-Content -LiteralPath "$out/build.json" -Encoding utf8
    $null = Get-VerifiedSetup $dest $hash $NhevioRelease
    Write-Host "Đã tạo $dest ($($setup.Length) byte)"
    Write-Host "SHA-256 $hash"
    Write-Host "Kiểm thử trên Windows với tài khoản tạm theo docs/lite/INSTALL_WINDOWS.md."
} finally {
    Remove-Item -LiteralPath $stage -Recurse -Force
}
