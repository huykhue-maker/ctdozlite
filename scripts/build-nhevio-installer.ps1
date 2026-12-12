#requires -Version 7.0
[CmdletBinding()]
param(
    [string] $PortableZip = 'D:\Nhevio-Development\dist\nhevio-local\f0c211991b49-20261212T154234918Z\verified\Nhevio-Windows-x64-Portable.zip',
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
        if ($item.Name -ine 'ISCC.exe' -or $item.VersionInfo.ProductName.Trim() -cne 'Inno Setup') { continue }
        # ISCC 7.1.1 reports 0.0.0.0 in the PE resource. Query the compiler engine itself.
        $engine = & $item.FullName --version 2>$null
        if ($LASTEXITCODE -eq 0 -and "$engine".Trim() -match '^7\.1\.\d+$') {
            return @{ Path = $item.FullName; Version = "$engine".Trim() }
        }
    }
    throw 'Cần Inno Setup 7.1.x x64 (đã thử 7.1.1). Xem docs/lite/INSTALL_WINDOWS.md hoặc dùng -IsccPath.'
}

if (!(Test-Path -LiteralPath $PortableZip -PathType Leaf)) {
    throw "Không tìm thấy Portable RC.9. Dùng -PortableZip để chỉ định ZIP đã xác minh."
}
$stage = Join-Path ([IO.Path]::GetTempPath()) ("nhevio-setup-" + [guid]::NewGuid())
[void][IO.Directory]::CreateDirectory($stage)
try {
    $payload = Join-Path $stage 'payload'
    Expand-VerifiedPortable $PortableZip $payload $NhevioRelease
    Write-Host "Đã xác minh ZIP, manifest và EXE $($NhevioRelease.Commit)"
    if ($VerifyOnly) { return }
    if (!$IsWindows -or [Runtime.InteropServices.RuntimeInformation]::ProcessArchitecture -ne 'X64') {
        throw 'Cần PowerShell 7 x64 trên Windows.'
    }
    $iscc = Find-InnoCompiler
    $exe = Get-Item -LiteralPath (Join-Path $payload 'App/Nhevio.exe')
    if ($exe.VersionInfo.ProductName -cne 'Nhevio' -or $exe.VersionInfo.ProductVersion -cne $NhevioRelease.Version) {
        throw 'Sai metadata Nhevio.exe.'
    }
    Copy-Item -LiteralPath (Join-Path $repo 'packaging/windows/nhevio.iss') -Destination $stage
    Copy-Item -LiteralPath (Join-Path $repo 'docs/lite/INSTALL_WINDOWS.md') -Destination "$payload/HUONG_DAN.md"
    # The installed manifest omits the portable launcher and includes the installed-mode guide.
    $installed = @(Get-Content -LiteralPath "$payload/SHA256SUMS.txt" | Where-Object { $_ -cmatch '  App/' })
    $installed += (Get-FileHash -LiteralPath "$payload/HUONG_DAN.md").Hash.ToLowerInvariant() + '  HUONG_DAN.md'
    Set-Content -LiteralPath "$payload/SHA256SUMS.txt" -Value $installed -Encoding ascii
    & $iscc.Path (Join-Path $stage 'nhevio.iss')
    if ($LASTEXITCODE -ne 0) { throw "ISCC thất bại ($LASTEXITCODE)." }
    $setup = Get-Item -LiteralPath "$stage/output/Nhevio-Windows-x64-Setup.exe"
    if ($setup.VersionInfo.ProductName.Trim() -cne 'Nhevio' -or $setup.VersionInfo.ProductVersion.Trim() -cne $NhevioRelease.Version) {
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
        compiler = $iscc.Version
        installerSourceSha256 = (Get-FileHash -LiteralPath "$stage/nhevio.iss").Hash
        installedManifestSha256 = (Get-FileHash -LiteralPath "$payload/SHA256SUMS.txt").Hash
        setupSha256 = $hash
        bytes = $setup.Length
    } | ConvertTo-Json | Set-Content -LiteralPath "$out/build.json" -Encoding utf8
    Write-Host "Đã tạo $dest ($($setup.Length) byte)"
    Write-Host "SHA-256 $hash"
    Write-Host "Kiểm thử trong Windows Sandbox theo docs/lite/INSTALL_WINDOWS.md."
} finally {
    Remove-Item -LiteralPath $stage -Recurse -Force
}
