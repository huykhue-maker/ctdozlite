#requires -Version 7.0
# Only the local RC.9 build audited in HANDOVER.md is accepted by the build entry point.
$NhevioRelease = @{
    Version = '0.1.7-rc.9'
    Commit = 'f0c211991b4924f4d105e432b3dbdedbff2ad273'
    ZipHash = 'b17d8841591eb961e27e4e8090bca72567d9e3e4f8ffb4b396e4f65522dbcb51'
    ExeHash = '66e43b26f83edeb30e69fa666031aba15707052b9e4aa4e42eee87c7afdc57b9'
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
