#requires -Version 7.0
[CmdletBinding()]
param(
    [Parameter(Mandatory)][string] $SourceExe,
    [Parameter(Mandatory)][string] $AppDirectory,
    [Parameter(Mandatory)][string] $LogDirectory
)

$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $false

function Assert-Amd64Pe([string] $File) {
    $reader = [IO.BinaryReader]::new([IO.File]::OpenRead($File))
    try {
        if ($reader.ReadUInt16() -ne 0x5A4D) { throw "Invalid MZ header: $File" }
        $reader.BaseStream.Position = 0x3C
        $reader.BaseStream.Position = $reader.ReadUInt32()
        if ($reader.ReadUInt32() -ne 0x4550 -or $reader.ReadUInt16() -ne 0x8664) {
            throw "Expected PE AMD64 (0x8664): $File"
        }
        $reader.BaseStream.Position += 18
        if ($reader.ReadUInt16() -ne 0x20B) { throw "Expected PE32+: $File" }
    } finally {
        $reader.Dispose()
    }
}

function Get-PeDependencies([string] $File, [string] $Report) {
    $imports = & dumpbin /nologo /dependents $File
    if ($LASTEXITCODE -ne 0) { throw "dumpbin failed: $File" }
    $imports | Set-Content -LiteralPath $Report
    foreach ($line in $imports) {
        if ($line -match '^\s+([A-Za-z0-9_.-]+\.dll)\s*$') { $Matches[1] }
    }
}

$source = (Resolve-Path -LiteralPath $SourceExe).Path
Assert-Amd64Pe $source
$log = (New-Item -ItemType Directory -Path $LogDirectory -Force).FullName
$portable = (New-Item -ItemType Directory -Path $AppDirectory -Force).FullName
if (Get-ChildItem -LiteralPath $portable -Force | Select-Object -First 1) {
    throw "App staging directory must be empty: $portable"
}
$repo = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot '../..')).Path
$commit = & git -C $repo rev-parse HEAD
if ($LASTEXITCODE -ne 0 -or $commit -notmatch '^[a-f0-9]{40}$') {
    throw 'Cannot determine the staged build commit.'
}

& dumpbin /nologo /headers $source > (Join-Path $log 'pe-headers.txt')
if ($LASTEXITCODE -ne 0) { throw 'PE inspection failed.' }
$destExe = Join-Path $portable 'Nhevio.exe'
Copy-Item -LiteralPath $source -Destination $destExe
$system32 = Join-Path $env:WINDIR 'System32'
$redist = if ($env:VCToolsRedistDir) { Join-Path $env:VCToolsRedistDir 'x64' }
$pending = [Collections.Generic.Queue[string]]::new()
$seen = [Collections.Generic.HashSet[string]]::new([StringComparer]::OrdinalIgnoreCase)
foreach ($dependency in Get-PeDependencies $destExe (Join-Path $log 'exe-imports.txt')) {
    $pending.Enqueue($dependency)
}
if (!$pending.Count) { throw 'PE import list is empty.' }
while ($pending.Count) {
    $dll = $pending.Dequeue()
    if (!$seen.Add($dll)) { continue }
    if ($dll -match '^(msvcp140(?:_[A-Za-z0-9_]+)?|vcruntime140(?:_1)?|concrt140|vcomp140|vccorlib140)\.dll$') {
        if (!$redist -or !(Test-Path -LiteralPath $redist)) { throw "MSVC redistributable directory missing: $dll" }
        $match = @(Get-ChildItem -LiteralPath $redist -Filter $dll -Recurse -File)
        if ($match.Count -ne 1) { throw "Expected one x64 VS redistributable file: $dll" }
        Assert-Amd64Pe $match[0].FullName
        $path = Join-Path $portable $dll
        Copy-Item -LiteralPath $match[0].FullName -Destination $path
        foreach ($dependency in Get-PeDependencies $path (Join-Path $log "imports-$dll.txt")) {
            $pending.Enqueue($dependency)
        }
    } elseif ($dll -notmatch '^(api-ms-win-|ext-ms-win-)' -and !(Test-Path -LiteralPath (Join-Path $system32 $dll))) {
        throw "Dependency absent from Windows System32 and redistributable allowlist: $dll"
    }
}

$versionFile = Join-Path $log 'smoke.txt'
$process = Start-Process -FilePath $destExe -ArgumentList '--version' -WorkingDirectory $portable `
    -RedirectStandardOutput $versionFile -RedirectStandardError (Join-Path $log 'smoke.stderr') `
    -WindowStyle Hidden -PassThru
if (!$process.WaitForExit(15000)) {
    $process.Kill()
    $process.WaitForExit()
    throw '--version smoke timed out.'
}
$process.WaitForExit()
$version = (Get-Content -LiteralPath $versionFile -Raw).Trim()
$metadata = (Get-Item -LiteralPath $destExe).VersionInfo
. "$PSScriptRoot/portable-input.ps1"
$productVersion = $metadata.ProductVersion
if ($process.ExitCode -ne 0 -or $productVersion -cne (Get-NhevioVersion) -or
    $version -cne "Nhevio v$productVersion") { throw 'Unexpected --version result.' }
if ($metadata.ProductName -cne 'Nhevio' -or $metadata.OriginalFilename -cne 'Nhevio.exe' -or
    $metadata.CompanyName -cne 'Nguyễn Huy Khuê' -or $metadata.LegalCopyright -cnotmatch 'ctdoteam1110') {
    throw 'Expected Nhevio PE version metadata.'
}

Push-Location -LiteralPath $repo
try {
    Copy-Item -LiteralPath README.md, LICENSE-MIT, LICENSE-APACHE, CHANGELOG.md,
        docs/lite/RUN_LITE_WINDOWS.md, RUNTIME_LOG_SPEC.md, OBSERVABILITY_MAP.md -Destination $portable
    $branding = (New-Item -ItemType Directory -Path (Join-Path $portable 'branding')).FullName
    Copy-Item -LiteralPath src/assets/nhevio/logo.svg, src/assets/nhevio/app.ico -Destination $branding
    @("Product=Nhevio", "Version=$productVersion", "Commit=$commit") |
        Set-Content -LiteralPath (Join-Path $portable 'VERSION.txt')
    $licenses = (New-Item -ItemType Directory -Path (Join-Path $portable 'licenses')).FullName
    Copy-Item src/assets/fonts/*.txt, src/assets/emoji/*LICENSE* -Destination $licenses
} finally {
    Pop-Location
}
$coreFiles = Get-ChildItem -LiteralPath $portable -File -Recurse | Sort-Object FullName
$coreFiles | ForEach-Object {
    '{0}  {1}' -f (Get-FileHash -LiteralPath $_.FullName -Algorithm SHA256).Hash.ToLowerInvariant(),
        [IO.Path]::GetRelativePath($portable, $_.FullName).Replace('\', '/')
} | Set-Content -LiteralPath (Join-Path $portable 'SHA256SUMS.txt') -Encoding ascii
$coreFiles | Select-Object Name, Length | Export-Csv -LiteralPath (Join-Path $log 'artifact-files.csv') -NoTypeInformation
