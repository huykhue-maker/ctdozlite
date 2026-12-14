#requires -Version 7.0
[CmdletBinding()]
param(
    [ValidateRange(1, 32)][int] $Jobs = 1,
    [switch] $PreflightOnly,
    [switch] $FullRegression,
    [string] $SmokeFfmpeg,
    [ValidatePattern('^[a-f0-9]{40}\z')][string] $PreviewSha,
    [string] $PreviewFfmpegZip,
    [switch] $PreviewDesktop
)

$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $false
$toolchain = '1.100.1'
$target = 'x86_64-pc-windows-msvc'
$repo = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot '..')).Path

if (!$IsWindows -or [Runtime.InteropServices.RuntimeInformation]::ProcessArchitecture -ne 'X64') {
    throw 'PowerShell 7 x64 trên Windows là bắt buộc.'
}

if ($PreviewSha -and [Runtime.InteropServices.RuntimeInformation]::OSArchitecture -ne 'X64') {
    throw 'Preview yêu cầu Windows x64.'
}
if ($PreviewSha -and ($SmokeFfmpeg -or $PreflightOnly -or $Jobs -ne 1)) {
    throw 'Dùng -PreviewSha riêng, có thể thêm -PreviewFfmpegZip. Không nhận EXE rời.'
}
if ($PreviewDesktop -and !$PreviewSha) { throw '-PreviewDesktop yêu cầu -PreviewSha.' }
if ($PreviewFfmpegZip) {
    if (!$PreviewSha) { throw '-PreviewFfmpegZip yêu cầu -PreviewSha.' }
    $PreviewFfmpegZip = (Resolve-Path -LiteralPath $PreviewFfmpegZip).Path
}

$rustupCommand = Get-Command rustup.exe -ErrorAction SilentlyContinue
$rustup = if ($rustupCommand) { $rustupCommand.Source } else { Join-Path $env:USERPROFILE '.cargo/bin/rustup.exe' }
if (!(Test-Path -LiteralPath $rustup -PathType Leaf)) {
    throw 'Thiếu Rustup x64. Xem docs/lite/setup-windows.ps1.'
}
$compiler = & $rustup run $toolchain rustc -vV
if ($LASTEXITCODE -ne 0 -or $compiler -notcontains "host: $target") {
    throw "Thiếu Rust $toolchain cho $target. Xem docs/lite/setup-windows.ps1."
}
$vswhere = Join-Path ${env:ProgramFiles(x86)} 'Microsoft Visual Studio/Installer/vswhere.exe'
if (!(Test-Path -LiteralPath $vswhere -PathType Leaf)) {
    throw 'Thiếu Visual Studio Build Tools với MSVC x64, Windows SDK và CMake.'
}
$vs = & $vswhere -latest -products '*' -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath
if ($LASTEXITCODE -ne 0 -or !$vs) { throw 'Thiếu MSVC x64.' }
Import-Module (Join-Path $vs 'Common7/Tools/Microsoft.VisualStudio.DevShell.dll')
Enter-VsDevShell -VsInstallPath $vs -SkipAutomaticLocation -DevCmdArguments '-arch=x64 -host_arch=x64'
$null = Get-Command git.exe, cl.exe, link.exe, rc.exe, dumpbin.exe, cmake.exe, python.exe
if (!$env:WindowsSDKVersion) { throw 'Không tìm thấy Windows SDK trong môi trường MSVC.' }
if ($SmokeFfmpeg) { $SmokeFfmpeg = (Resolve-Path -LiteralPath $SmokeFfmpeg).Path }

$cargo = @('run', $toolchain, 'cargo')
$nativeJobs = $env:CMAKE_BUILD_PARALLEL_LEVEL
$testThreads = $env:RUST_TEST_THREADS
$previewEnv = @{}
if ($PreviewSha) {
    . "$repo/packaging/windows/preview-checks.ps1"
    . "$repo/packaging/windows/portable-input.ps1"
    $FullRegression = $true
    foreach ($key in 'LOCALAPPDATA','APPDATA','CARGO_TARGET_DIR','CARGO_NET_OFFLINE','CARGO_TERM_COLOR') {
        $previewEnv[$key] = [Environment]::GetEnvironmentVariable($key, 'Process')
    }
}
$env:CMAKE_BUILD_PARALLEL_LEVEL = "$Jobs"
$env:RUST_TEST_THREADS = "$Jobs"

function Invoke-Logged([string] $Name, [string] $Program, [string[]] $Arguments) {
    $clock = [Diagnostics.Stopwatch]::StartNew()
    & $Program @Arguments 2>&1 | Tee-Object -FilePath (Join-Path $log "$Name.txt") | Out-Host
    $code = $LASTEXITCODE
    Add-Content -LiteralPath $steps -Value ("{0}`t{1}`t{2:f3}" -f $Name, $code, $clock.Elapsed.TotalSeconds)
    if ($code -ne 0) { throw "$Name lỗi $code. Xem $log." }
}

function Get-TargetDirectory([string] $Manifest) {
    $metadata = & $rustup @cargo metadata --locked --no-deps --format-version 1 --manifest-path $Manifest
    if ($LASTEXITCODE -ne 0) { throw "Cargo metadata lỗi: $Manifest" }
    ($metadata | ConvertFrom-Json).target_directory
}

function Assert-Source([string] $ExpectedCommit) {
    $current = & git rev-parse HEAD
    if ($LASTEXITCODE -ne 0 -or $current -ne $ExpectedCommit) {
        throw 'HEAD đã thay đổi trong lượt build.'
    }
    $trackedChanges = & git status --porcelain --untracked-files=no
    if ($LASTEXITCODE -ne 0 -or $trackedChanges) {
        throw 'Cần cây làm việc sạch đối với tệp Git đã theo dõi để xác minh nguồn gốc build.'
    }
}

Push-Location -LiteralPath $repo
try {
    $commit = & git rev-parse HEAD
    if ($LASTEXITCODE -ne 0 -or $commit -notmatch '^[a-f0-9]{40}$') { throw 'Không xác định được commit.' }
    if ($PreviewSha) { Confirm-PreviewSource $PreviewSha }
    $compiler | Write-Output
    Write-Output "MSVC $env:VCToolsVersion, Windows SDK $env:WindowsSDKVersion, Cargo jobs $Jobs"
    & cmake --version
    if ($LASTEXITCODE -ne 0) { throw 'CMake không chạy được.' }
    & python --version
    if ($LASTEXITCODE -ne 0) { throw 'Python không chạy được.' }
    if ($PreflightOnly) { return }
    Assert-Source $commit

    $stamp = [DateTime]::UtcNow.ToString('yyyyMMddTHHmmssfffZ')
    $runs = (New-Item -ItemType Directory -Path (Join-Path $repo 'dist/nhevio-local') -Force).FullName
    $run = (New-Item -ItemType Directory -Path (Join-Path $runs "$($commit.Substring(0,12))-$stamp")).FullName
    $log = (New-Item -ItemType Directory -Path (Join-Path $run 'evidence')).FullName
    $steps = Join-Path $log 'steps.tsv'
    Set-Content -LiteralPath $steps -Value "step`texit_code`tseconds"
    Write-Output "Kết quả build và kiểm thử: $run"
    @(
        "Commit=$commit"
        "Target=$target"
        "Rust=$toolchain"
        "MSVC=$env:VCToolsVersion"
        "WindowsSDK=$env:WindowsSDKVersion"
        "Jobs=$Jobs"
        "Cargo.lock SHA-256=$((Get-FileHash -LiteralPath Cargo.lock).Hash)"
        "TestKit Cargo.lock SHA-256=$((Get-FileHash -LiteralPath tools/windows-testkit/Cargo.lock).Hash)"
    ) | Set-Content -LiteralPath (Join-Path $log 'provenance.txt')

    if ($PreviewSha) {
        $env:LOCALAPPDATA = (New-Item -ItemType Directory -Path "$run/test-local").FullName
        $env:APPDATA = (New-Item -ItemType Directory -Path "$run/test-roaming").FullName
        # Honour existing offline policies. Warm both lockfiles before isolating the test run.
        foreach ($project in 'app','kit') {
            $manifest = if ($project -eq 'app') { 'Cargo.toml' } else { 'tools/windows-testkit/Cargo.toml' }
            Invoke-Logged "fetch-$project" $rustup ($cargo + @('fetch','--locked','--target',$target,'--manifest-path',$manifest))
        }
        $env:CARGO_NET_OFFLINE = 'true'
        $env:CARGO_TERM_COLOR = 'never'
        $env:CARGO_TARGET_DIR = (New-Item -ItemType Directory -Path (Join-Path $repo "target/nv-$stamp")).FullName
        if ($PreviewFfmpegZip) {
            $SmokeFfmpeg = Join-Path $run 'ffmpeg.exe'
            Expand-PreviewFfmpeg $PreviewFfmpegZip $SmokeFfmpeg
        } else { Write-Output 'SKIP H.264: không có ZIP FFmpeg đã ghim. Chỉ kiểm tra phần không cần codec.' }
        Invoke-Logged 'preview-checks' 'pwsh' @('-NoProfile','-NonInteractive','-File','tests/preview-checks.ps1')
    }

    $targetFlags = @('--locked', '--target', $target)
    $compileFlags = $targetFlags + @('--jobs', "$Jobs")
    $lite = @('--no-default-features', '--features', 'lite')
    $kitManifest = 'tools/windows-testkit/Cargo.toml'
    $kit = @('--manifest-path', $kitManifest)
    $appTargetDir = Get-TargetDirectory 'Cargo.toml'
    $kitTargetDir = Get-TargetDirectory $kitManifest
    Invoke-Logged 'installer-input' 'pwsh' @('-NoProfile', '-NonInteractive', '-File', 'tests/installer-input.ps1')
    Invoke-Logged 'invariants' 'python' @('scripts/check_invariants.py')
    Invoke-Logged 'lite-dependency-tree' $rustup ($cargo + @('tree') + $targetFlags + $lite + @('-e', 'normal,build'))
    $tree = Get-Content -LiteralPath (Join-Path $log 'lite-dependency-tree.txt') -Raw
    if ($tree -match '\b(rhai|ratatui|crossterm|calamine|hayro|resvg|pdf-extract|zip) v[0-9]' -or
        $tree -notmatch '\bwasmtime v50\.0\.4\b') { throw 'Đồ thị dependency Lite khác yêu cầu của bản Windows x64.' }

    Invoke-Logged 'lite-release' $rustup ($cargo + @('build', '--release', '--bin', 'ctdozlite') + $compileFlags + $lite)
    Invoke-Logged 'lite-tests' $rustup ($cargo + @('test', '--no-fail-fast') + $compileFlags + $lite)
    Invoke-Logged 'runtime-log-ab' $rustup ($cargo + @('test', '--lib') + $compileFlags + $lite +
        @('lifecycle_diagnostics::tests::runtime_log_headless_ab', '--', '--exact', '--ignored', '--nocapture'))
    if (@(Select-String -LiteralPath (Join-Path $log 'runtime-log-ab.txt') -Pattern '^NHEVIO_RUNTIME_AB ').Count -ne 6) {
        throw 'Fixture Runtime Log A/B cần sáu mẫu.'
    }
    Invoke-Logged 'testkit-tests' $rustup ($cargo + @('test', '--no-fail-fast') + $compileFlags + $kit + @('--', '--nocapture'))
    Invoke-Logged 'testkit-release' $rustup ($cargo + @('build', '--release') + $compileFlags + $kit)
    Invoke-Logged 'fixture-release' $rustup ($cargo + @('build', '--release', '--bin', 'TestKitFixture') + $compileFlags +
        @('--no-default-features', '--features', 'lite,testkit-fixtures'))
    if ($FullRegression) {
        Invoke-Logged 'full-tests' $rustup ($cargo + @('test', '--no-fail-fast') + $compileFlags)
    }

    if ($PreviewSha) {
        Invoke-Logged 'measurements' $rustup ($cargo + @('test') + $compileFlags + $lite +
            @('--lib', '--test', 'rc10_correctness_log', '--test', 'sqlite_replay_benchmark',
                '--', '--ignored', '--skip', 'runtime_log_headless_ab', '--test-threads=1', '--nocapture'))
        $measurements = Get-PreviewMeasurements (Get-Content -LiteralPath "$log/measurements.txt") (Get-Content -LiteralPath "$log/runtime-log-ab.txt")
        Invoke-Logged 'testkit-export' $rustup ($cargo + @('test','--release') + $compileFlags + $kit +
            @('synthetic_report_export_cost','--','--ignored','--nocapture'))
        $exports = @(Select-String -LiteralPath "$log/testkit-export.txt" -Pattern '"task":"write_files"')
        if ($exports.Count -ne 1 -or $exports[0].Line -notmatch '"iterations":51[,}]' -or
            $exports[0].Line -notmatch '"rows":900[,}]') { throw 'Missing TestKit export measurement.' }
        $suites = [ordered]@{}
        foreach ($edition in 'lite','full','testkit') {
            $suites[$edition] = Get-PreviewSuite "$log/$edition-tests.txt"
        }
    }

    $appStage = Join-Path $run 'app-stage'
    $candidateDirectory = Join-Path $run 'candidates'
    $sourceExe = Join-Path $appTargetDir "$target/release/ctdozlite.exe"
    $kitExe = Join-Path $kitTargetDir "$target/release/TestKit.exe"
    $fixtureExe = Join-Path $appTargetDir "$target/release/TestKitFixture.exe"
    Assert-Source $commit
    & ./packaging/windows/stage-nhevio.ps1 -SourceExe $sourceExe -AppDirectory $appStage -LogDirectory $log
    $package = @{
        AppDirectory = $appStage
        TestKitExe = $kitExe
        FixtureExe = $fixtureExe
        OutputDirectory = $candidateDirectory
        EvidenceDirectory = $log
    }
    if ($SmokeFfmpeg) { $package.SmokeFfmpeg = $SmokeFfmpeg }
    & ./tools/windows-testkit/package.ps1 @package |
        Tee-Object -FilePath (Join-Path $log 'package.txt') | Out-Host
    Assert-Source $commit

    $archiveNames = @('Nhevio-Windows-x64-Portable.zip', 'Nhevio-Windows-x64-Developer-TestKit.zip')
    $checksums = foreach ($name in $archiveNames) {
        $archive = Join-Path $candidateDirectory $name
        '{0}  {1}' -f (Get-FileHash -LiteralPath $archive -Algorithm SHA256).Hash.ToLowerInvariant(), $name
    }
    $checksums | Set-Content -LiteralPath (Join-Path $candidateDirectory 'SHA256SUMS.txt') -Encoding ascii
    $candidates = Get-Item -LiteralPath $candidateDirectory
    if ($candidates.Parent.FullName -ne $run -or $candidates.Attributes.HasFlag([IO.FileAttributes]::ReparsePoint)) {
        throw 'Thư mục ZIP không nằm trong lượt build.'
    }
    if ($PreviewSha) {
        # Use only this run's outputs. Validate the actual EXEs before promoting the ZIPs.
        $trial = (New-Item -ItemType Directory -Path "$run/try").FullName
        $appHash = (Get-FileHash -LiteralPath $sourceExe).Hash
        $dailyHash = ($checksums[0] -split '  ')[0]
        $kitHash = ($checksums[1] -split '  ')[0]
        $release = New-NhevioRelease $PreviewSha $dailyHash $appHash
        Expand-VerifiedPortable "$candidateDirectory/$($archiveNames[0])" "$trial/Portable" $release
        Assert-PreviewKit "$candidateDirectory/$($archiveNames[1])" @{
            'App/Nhevio.exe' = $appHash
            'App/VERSION.txt' = (Get-FileHash -LiteralPath "$trial/Portable/App/VERSION.txt").Hash
            'TestKit/TestKit.exe' = (Get-FileHash -LiteralPath $kitExe).Hash
            'TestKit/TestKitFixture.exe' = (Get-FileHash -LiteralPath $fixtureExe).Hash
        }
        Assert-PreviewProfile $trial
        $desktop = 'not_run'
        if ($PreviewDesktop) {
            Expand-Archive -LiteralPath "$candidateDirectory/$($archiveNames[1])" -DestinationPath "$trial/Kit"
            Invoke-PreviewRender "$trial/Kit/TestKit/TestKitFixture.exe" "$run/render-data" $log
            $desktop = 'synthetic_render_pass'
        }
        Confirm-PreviewSource $PreviewSha
        $h264 = if ($SmokeFfmpeg) { 'synthetic_pass' } else { 'skipped_no_pinned_archive' }
        [ordered]@{
            scope='windows_preview_synthetic_only'; commit=$PreviewSha; version=$release.Version
            target=$target; rust=$toolchain; msvc=$env:VCToolsVersion; sdk=$env:WindowsSDKVersion
            os_build=[Environment]::OSVersion.Version.ToString(); ended_utc=[datetime]::UtcNow.ToString('o')
            portable_sha256=$dailyHash; developer_testkit_sha256=$kitHash; exe_sha256=$release.ExeHash
            regression=$suites; measurements=$measurements; testkit_export='synthetic_pass'
            explicit_profile='pass'; h264=$h264; desktop=$desktop; product_gui='not_run'; live_device='not_run'; setup='not_built'
        } | ConvertTo-Json -Depth 5 | Set-Content -LiteralPath "$log/preview.json"
        Copy-Item -LiteralPath "$repo/packaging/windows/try-preview.cmd" -Destination "$trial/TRY_NHEVIO.cmd"
    }
    $verified = $candidates | Rename-Item -NewName 'verified' -PassThru
    if ($PreviewSha) {
        Write-Output "Preview: $log/preview.json | H.264: $h264 | Fixture: $desktop | Product GUI: NOT RUN | Setup: NOT BUILT"
        Write-Output "Mở thử bằng hồ sơ riêng: $trial/TRY_NHEVIO.cmd"
    }
    foreach ($name in $archiveNames) { Write-Output (Join-Path $verified.FullName $name) }
    $checksums | Write-Output
} finally {
    Pop-Location
    $env:CMAKE_BUILD_PARALLEL_LEVEL = $nativeJobs
    $env:RUST_TEST_THREADS = $testThreads
    foreach ($key in $previewEnv.Keys) {
        [Environment]::SetEnvironmentVariable($key, $previewEnv[$key], 'Process')
    }
}
