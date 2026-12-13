#requires -Version 7.0
# Frozen rollback identity from HANDOVER_HISTORY.md. Never derive pins from an input archive.
$NhevioRc9 = @{
    Version = '0.1.7-rc.9'
    SetupHash = '1bc64601385ec3333a87b9b5b3330cc5496a4c2f27fe5e592f17d5b87341cef8'
    Commit = 'f0c211991b4924f4d105e432b3dbdedbff2ad273'
    ZipHash = 'b17d8841591eb961e27e4e8090bca72567d9e3e4f8ffb4b396e4f65522dbcb51'
    ExeHash = '66e43b26f83edeb30e69fa666031aba15707052b9e4aa4e42eee87c7afdc57b9'
}

function Get-NhevioVersion {
    $branding = Get-Content -LiteralPath "$PSScriptRoot/../../src/branding.rs" -Raw
    $versions = [regex]::Matches($branding, '(?m)^pub const VERSION: &str = "([^"]+)";\r?$')
    if ($versions.Count -ne 1) { throw 'Expected one literal Lite version.' }
    return $versions[0].Groups[1].Value
}

function New-NhevioRelease([string] $Commit, [string] $ZipHash, [string] $ExeHash) {
    if ($Commit -cnotmatch '^[0-9a-f]{40}\z' -or $ZipHash -notmatch '^[0-9a-f]{64}\z' -or
        $ExeHash -notmatch '^[0-9a-f]{64}\z' -or $Commit -match '^0+$' -or
        $ZipHash -match '^0+$' -or $ExeHash -match '^0+$' -or $ZipHash -eq $ExeHash) {
        throw 'Cần Git SHA và hai SHA-256 độc lập cho ZIP và EXE.'
    }
    $version = Get-NhevioVersion
    if ($version -cnotmatch '^0\.1\.7-rc\.10-preview\.([1-9][0-9]{0,2})\z') {
        throw 'Setup chỉ nhận RC.10 Preview. Cần thẩm định riêng cho bản phát hành.'
    }
    return @{
        Version = $version
        NumericVersion = "0.1.7.$(10000 + [int]$Matches[1])"
        Commit = $Commit
        ZipHash = $ZipHash.ToLowerInvariant()
        ExeHash = $ExeHash.ToLowerInvariant()
    }
}

function Expand-VerifiedPortable([string] $Zip, [string] $Target, [hashtable] $Release) {
    $required = @(
        'SHA256SUMS.txt', 'README_VI.md', 'START_NHEVIO.cmd',
        'App/Nhevio.exe', 'App/VERSION.txt', 'App/branding/app.ico', 'App/branding/logo.svg',
        'App/README.md', 'App/LICENSE-MIT', 'App/LICENSE-APACHE', 'App/CHANGELOG.md',
        'App/RUN_LITE_WINDOWS.md', 'App/RUNTIME_LOG_SPEC.md', 'App/OBSERVABILITY_MAP.md',
        'App/licenses/BeVietnamPro-OFL.txt', 'App/licenses/NotoEmoji-OFL.txt',
        'App/licenses/OpenSans-OFL.txt', 'App/licenses/TWEMOJI-LICENSE-GRAPHICS.txt'
    )
    $crt = '^App/(msvcp140(_[A-Za-z0-9_]+)?|vcruntime140(_1)?|concrt140|vcomp140|vccorlib140)\.dll\z'
    # Hash and read a single open handle. Never accept a checksum supplied by the ZIP as its trust anchor.
    $archive = $null
    $stream = [IO.File]::OpenRead((Resolve-Path -LiteralPath $Zip).Path)
    try {
        if ((Get-FileHash -InputStream $stream -Algorithm SHA256).Hash -ine $Release.ZipHash) {
            throw 'SHA-256 ZIP không khớp bản Portable đã xác minh.'
        }
        $stream.Position = 0
        $archive = [IO.Compression.ZipArchive]::new($stream, [IO.Compression.ZipArchiveMode]::Read)
        $names = [Collections.Generic.HashSet[string]]::new([StringComparer]::OrdinalIgnoreCase)
        $files = @{}
        foreach ($entry in $archive.Entries) {
            $name = $entry.FullName.Replace('\','/')
            if (!$names.Add($name)) { throw "Trùng tên trong ZIP ($name)" }
            if ($name -cin @('App/', 'App/branding/', 'App/licenses/') -and $entry.Length -eq 0) { continue }
            if ($name -cnotin $required -and $name -notmatch $crt) { throw "Tệp ngoài danh sách cho phép ($name)" }
            $files[$name] = $entry
        }
        foreach ($name in $required) {
            if (!$files.ContainsKey($name)) { throw "Thiếu tệp ($name)" }
        }
        # Write regular files only, to a fresh tree. Never follow archive links or extract arbitrary paths.
        if (Test-Path -LiteralPath $Target) { throw 'Thư mục staging phải mới.' }
        foreach ($name in $files.Keys) {
            $path = Join-Path $Target $name
            [void][IO.Directory]::CreateDirectory([IO.Path]::GetDirectoryName($path))
            [IO.Compression.ZipFileExtensions]::ExtractToFile($files[$name], $path)
        }
    } finally {
        if ($archive) { $archive.Dispose() }
        $stream.Dispose()
    }
    $files.Remove('SHA256SUMS.txt')
    foreach ($line in Get-Content -LiteralPath (Join-Path $Target 'SHA256SUMS.txt')) {
        if ($line -cnotmatch '^([0-9a-f]{64})  (.+)$') { throw 'Sai cú pháp manifest.' }
        $digest = $Matches[1]
        $name = $Matches[2]
        if (!$files.ContainsKey($name) -or $files[$name].FullName.Replace('\','/') -cne $name) {
            throw "Tệp lạ hoặc trùng trong manifest ($name)"
        }
        if ((Get-FileHash -LiteralPath (Join-Path $Target $name) -Algorithm SHA256).Hash -ine $digest) {
            throw "Sai SHA-256 trong manifest ($name)"
        }
        $files.Remove($name)
    }
    if ($files.Count) { throw 'Manifest thiếu tệp.' }
    $version = Get-Content -LiteralPath (Join-Path $Target 'App/VERSION.txt')
    if (($version -join "`n") -cne "Product=Nhevio`nVersion=$($Release.Version)`nCommit=$($Release.Commit)") {
        throw 'Sai phiên bản hoặc commit trong VERSION.txt.'
    }
    $exe = Join-Path $Target 'App/Nhevio.exe'
    if ((Get-FileHash -LiteralPath $exe -Algorithm SHA256).Hash -ine $Release.ExeHash) {
        throw 'Nhevio.exe không khớp binary đã xác minh.'
    }
    $reader = [IO.BinaryReader]::new([IO.File]::OpenRead($exe))
    try {
        if ($reader.ReadUInt16() -ne 0x5a4d) { throw 'Cần MZ header.' }
        $reader.BaseStream.Position = 0x3c
        $offset = $reader.ReadUInt32()
        $reader.BaseStream.Position = $offset
        if ($reader.ReadUInt32() -ne 0x4550 -or $reader.ReadUInt16() -ne 0x8664) { throw 'Cần PE AMD64.' }
        $reader.BaseStream.Position = $offset + 24
        if ($reader.ReadUInt16() -ne 0x20b) { throw 'Cần PE32+.' }
        $reader.BaseStream.Position = $offset + 24 + 68
        if ($reader.ReadUInt16() -ne 2) { throw 'Cần Windows GUI subsystem.' }
    } finally { $reader.Dispose() }
    $cmd = (Get-Content -LiteralPath (Join-Path $Target 'START_NHEVIO.cmd') -Raw).Trim().Replace("`r",'')
    if ($cmd -cne ('@echo off' + "`n" + 'start "" /d "%~dp0." "%~dp0App\Nhevio.exe" --gui')) {
        throw 'Launcher đã thay đổi. Cần đối chiếu lại shortcut.'
    }
}

function New-InstalledManifest([string] $Payload, [string] $Guide) {
    Copy-Item -LiteralPath $Guide -Destination "$Payload/HUONG_DAN.md"
    # The installed manifest omits the portable launcher and includes the installed-mode guide.
    $installed = @(Get-Content -LiteralPath "$Payload/SHA256SUMS.txt" | Where-Object { $_ -cmatch '  App/' })
    $installed += (Get-FileHash -LiteralPath "$Payload/HUONG_DAN.md").Hash.ToLowerInvariant() + '  HUONG_DAN.md'
    Set-Content -LiteralPath "$Payload/SHA256SUMS.txt" -Value $installed -Encoding ascii
}

function Get-VerifiedSetup([string] $Setup, [string] $SetupHash, [hashtable] $Release) {
    $file = Get-Item -LiteralPath $Setup
    $hash = (Get-FileHash -LiteralPath $file.FullName).Hash.ToLowerInvariant()
    if ($file.Name -cne 'Nhevio-Windows-x64-Setup.exe' -or $hash -ine $SetupHash) {
        throw 'Sai tên hoặc SHA-256 Setup độc lập.'
    }
    $sidecar = Get-Content -LiteralPath "$($file.DirectoryName)/SHA256SUMS.txt" -Raw
    $build = Get-Content -LiteralPath "$($file.DirectoryName)/build.json" -Raw | ConvertFrom-Json
    if ($sidecar.TrimEnd() -cne "$hash  $($file.Name)" -or $hash -cne $build.setupSha256 -or
        $file.Length -ne $build.bytes -or $build.packagingCommit -cne $Release.Commit -or
        $build.compiler -cnotmatch '^7\.1\.[0-9]+\z' -or
        $build.installedManifestSha256 -notmatch '^[a-f0-9]{64}\z' -or
        (Get-FileHash -LiteralPath "$PSScriptRoot/nhevio.iss").Hash -ine $build.installerSourceSha256 -or
        (Get-FileHash -LiteralPath "$PSScriptRoot/profile-cleanup.iss").Hash -ine $build.cleanupSourceSha256) {
        throw 'Sai provenance hoặc checksum Setup.'
    }
    foreach ($field in $Release.Keys) {
        if ($Release[$field] -cne $build.binary.$field) { throw "Sai định danh Portable ($field)." }
    }
    return $build
}

# These are evidence requirements, not a substitute for a reviewer or a release authorization.
$NhevioChecks = @('regression','windows-install','shortcuts','upgrade','rollback','uninstall-keep',
    'uninstall-remove','uninstall-guards','runtime-log','windows-functional','device-sync',
    'security','dependencies','performance','licenses','signature','independent-review','owner-review')

function Assert-ReleaseEvidence([hashtable] $Report, [string] $Directory, [string] $SetupHash) {
    if (($Report.openBlockers -isnot [long] -and $Report.openBlockers -isnot [int]) -or
        $Report.openBlockers -ne 0) { throw 'openBlockers phải bằng 0.' }
    if ($SetupHash -notmatch '^[0-9a-f]{64}\z' -or $SetupHash -ine $Report.setupSha256) {
        throw 'Sai ứng viên Setup.'
    }
    if ($Report.checks -isnot [Collections.IDictionary]) { throw 'Thiếu bảng checks.' }
    foreach ($name in $NhevioChecks) {
        $check = $Report.checks[$name]
        if ('PASS' -cne $check.status -or $check.sha256 -notmatch '^[0-9a-f]{64}\z') {
            throw "Thiếu PASS và SHA-256 ($name)."
        }
        $leaf = if ($check.file) { $check.file } else { "$name.md" }
        if ($leaf -isnot [string] -or $leaf -cnotmatch '^[a-zA-Z0-9_-]{1,80}\.md\z') {
            throw "Tên biên bản không hợp lệ ($name)."
        }
        $file = Get-Item -LiteralPath (Join-Path $Directory $leaf) -ErrorAction Stop
        if ($file.PSIsContainer -or $file.Length -le 0 -or $file.Attributes.HasFlag([IO.FileAttributes]::ReparsePoint) -or
            (Get-FileHash -LiteralPath $file.FullName).Hash -ine $check.sha256) {
            throw "Sai bằng chứng ($name)."
        }
    }
}
