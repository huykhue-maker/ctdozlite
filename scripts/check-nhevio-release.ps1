#requires -Version 7.0
# Verify one independently reviewed evidence index and local artifacts. Never execute any payload.
[CmdletBinding()]
param(
    [Parameter(Mandatory)][string] $Evidence,
    [Parameter(Mandatory)][string] $EvidenceSha256,
    [Parameter(Mandatory)][string] $PortableZip,
    [Parameter(Mandatory)][string] $TestKitZip,
    [Parameter(Mandatory)][string] $Setup
)
$ErrorActionPreference = 'Stop'
. "$PSScriptRoot/../packaging/windows/portable-input.ps1"
$index = Get-Item -LiteralPath $Evidence
if ($index.Length -gt 1MB) { throw 'Evidence index too large.' }
$bytes = [IO.File]::ReadAllBytes($index.FullName)
$stream = [IO.MemoryStream]::new($bytes)
try {
    if ((Get-FileHash -InputStream $stream).Hash -ine $EvidenceSha256) { throw 'Sai SHA-256 evidence.' }
} finally { $stream.Dispose() }
$report = [Text.Encoding]::UTF8.GetString($bytes) | ConvertFrom-Json -AsHashtable
$release = New-NhevioRelease $report.commit $report.zipSha256 $report.exeSha256
if ($release.Version -cne $report.version) { throw 'Sai phiên bản evidence.' }
& "$PSScriptRoot/build-nhevio-installer.ps1" -VerifyOnly -Commit $release.Commit -PortableZip $PortableZip -ZipSha256 $release.ZipHash -ExeSha256 $release.ExeHash
$build = Get-VerifiedSetup $Setup $report.setupSha256 $release
if ((Get-FileHash -LiteralPath $TestKitZip).Hash -ine $report.testKitSha256) { throw 'Sai SHA-256 TestKit.' }
$kit = [IO.Compression.ZipFile]::OpenRead((Resolve-Path -LiteralPath $TestKitZip).Path)
try {
    foreach ($name in 'TestKit/TestKit.exe','TestKit/TestKitFixture.exe','App/Nhevio.exe','App/VERSION.txt') {
        $entries = @($kit.Entries | Where-Object { $_.FullName.Replace('\','/') -eq $name })
        if ($entries.Count -ne 1 -or $entries[0].Length -eq 0) { throw "Sai TestKit ($name)." }
        if ($name -eq 'App/Nhevio.exe') {
            $exe = $entries[0].Open()
            try {
                if ((Get-FileHash -InputStream $exe).Hash -ine $release.ExeHash) { throw 'Sai EXE TestKit.' }
            } finally { $exe.Dispose() }
        }
        if ($name -eq 'App/VERSION.txt') {
            if ($entries[0].Length -gt 1024) { throw 'Sai VERSION.txt TestKit.' }
            $reader = [IO.StreamReader]::new($entries[0].Open())
            try {
                if ($reader.ReadToEnd().Replace("`r","").TrimEnd() -cne "Product=Nhevio`nVersion=$($release.Version)`nCommit=$($release.Commit)") {
                    throw 'Sai phiên bản TestKit.'
                }
            } finally { $reader.Dispose() }
        }
    }
} finally { $kit.Dispose() }
Assert-ReleaseEvidence $report $index.DirectoryName $build.setupSha256
Write-Output 'PASS evidence index and artifact integrity'
if ($release.Version -match 'preview') { throw 'BLOCKED: Preview không đủ điều kiện phát hành chính thức.' }
