#requires -Version 7.0
# Run only in a disposable Windows VM/account. Keep the synthetic profile for inspection.
[CmdletBinding()]
param(
    [Parameter(Mandatory)][string] $Setup,
    [switch] $DisposableProfile,
    [switch] $LaunchGui
)
$ErrorActionPreference = 'Stop'
if (!$IsWindows -or !$DisposableProfile) { throw 'Chỉ chạy trong Windows thử nghiệm sạch với -DisposableProfile.' }
. (Join-Path $PSScriptRoot '../packaging/windows/portable-input.ps1')

function Assert-Check($Ok, [string] $Description) {
    if (!$Ok) { throw "FAIL $Description" }
    Write-Host "PASS $Description"
}

$setupFile = Get-Item -LiteralPath $Setup
$sidecar = Join-Path $setupFile.DirectoryName 'SHA256SUMS.txt'
$build = Get-Content -Raw -LiteralPath (Join-Path $setupFile.DirectoryName 'build.json') | ConvertFrom-Json
$hash = (Get-FileHash -LiteralPath $setupFile.FullName).Hash.ToLowerInvariant()
Assert-Check ($hash -ceq $build.setupSha256 -and $setupFile.Length -eq $build.bytes -and
    (Get-Content -LiteralPath $sidecar -Raw).Trim() -ceq "$hash  $($setupFile.Name)") 'Setup SHA-256'
Assert-Check ($build.binary.Commit -ceq $NhevioRelease.Commit -and $build.binary.ZipHash -ceq $NhevioRelease.ZipHash -and
    $build.binary.ExeHash -ceq $NhevioRelease.ExeHash -and $build.binary.Version -ceq $NhevioRelease.Version) 'RC.9'
$install = Join-Path $env:LOCALAPPDATA ("Ứng dụng kiểm thử " + [guid]::NewGuid() + '\Nhevio')
$exe = Join-Path $install 'App/Nhevio.exe'
$data = Join-Path $env:LOCALAPPDATA 'Nhevio\Data'
$log = Join-Path $data 'logs\NHEVIO_RUNTIME.md'
$key = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\{7DEFC229-A9AB-42FD-98B8-C8959CCD6863}_is1'
$desktop = Join-Path ([Environment]::GetFolderPath('DesktopDirectory')) 'Nhevio.lnk'
$start = Join-Path ([Environment]::GetFolderPath('Programs')) 'Nhevio.lnk'
$startup = Join-Path ([Environment]::GetFolderPath('Startup')) 'Nhevio.lnk'
foreach ($path in $install,$key,$desktop,$start,$startup,$data,"$env:LOCALAPPDATA\ctdozlite") {
    if (Test-Path -LiteralPath $path) { throw 'Đã có bản cài, lối tắt hoặc hồ sơ. Dừng để bảo vệ dữ liệu.' }
}
if (Get-Process Nhevio -ErrorAction SilentlyContinue) { throw 'Nhevio đang chạy.' }
$ws = New-Object -ComObject WScript.Shell

function Invoke-Setup([string] $Path, [string] $Options, [int] $Expected = 0) {
    $p = Start-Process -FilePath $Path -ArgumentList "/VERYSILENT /SUPPRESSMSGBOXES /NORESTART $Options" -PassThru
    if (!$p.WaitForExit(90000)) { throw 'Setup quá thời gian. Kiểm tra máy thử nghiệm.' }
    Assert-Check ($p.ExitCode -eq $Expected) "Setup exit $Expected ($($p.ExitCode))"
}

function Test-Shortcut([string] $Path) {
    if (!(Test-Path -LiteralPath $Path -PathType Leaf)) { throw 'Thiếu lối tắt.' }
    $link = $ws.CreateShortcut($Path)
    Assert-Check ($link.TargetPath -ieq $exe -and $link.WorkingDirectory -ieq $install -and
        $link.Arguments -ieq "--gui --data-dir `"$data`"" -and
        ($link.IconLocation -replace ',\s*0$','') -ieq $exe) 'Shortcut / --gui / --data-dir / icon'
}

function Test-Installed {
    $info = Get-ItemProperty -LiteralPath $key
    Assert-Check ($info.DisplayVersion -ceq $NhevioRelease.Version -and
        $info.Publisher -ceq 'Nguyễn Huy Khuê' -and $info.InstallLocation.TrimEnd('\') -ieq $install) 'HKCU / Apps'
    $list = Join-Path $install 'SHA256SUMS.txt'
    Assert-Check ((Get-FileHash -LiteralPath $list).Hash -ieq $build.installedManifestSha256) 'manifest'
    $verified = @()
    foreach ($line in Get-Content -LiteralPath $list) {
        if ($line -cnotmatch '^([0-9a-f]{64})  (App/[a-zA-Z0-9_/.-]+|HUONG_DAN\.md)$') { throw 'Sai manifest.' }
        $name = $Matches[2]
        $expected = $Matches[1]
        if ($name.Contains('..') -or $name -in $verified -or
            (Get-FileHash -LiteralPath (Join-Path $install $name)).Hash -ine $expected) { throw 'Lỗi SHA-256 tệp cài đặt.' }
        $verified += $name
    }
    $actual = @(Get-ChildItem -LiteralPath "$install/App" -File -Recurse -Force | ForEach-Object {
        [IO.Path]::GetRelativePath($install, $_.FullName).Replace('\','/')
    })
    Assert-Check (!(Compare-Object $verified ($actual + 'HUONG_DAN.md')) -and
        (Get-FileHash -LiteralPath $exe).Hash -ieq $NhevioRelease.ExeHash) 'App / SHA-256'
    Test-Shortcut $desktop
    Test-Shortcut $start
}

function Test-Gui([string] $Link) {
    Start-Process -FilePath $Link
    $watch = [Diagnostics.Stopwatch]::StartNew()
    do {
        Start-Sleep -Milliseconds 250
        $apps = @(Get-Process Nhevio -ErrorAction SilentlyContinue | Where-Object Path -EQ $exe)
    } until (($apps.Count -eq 1 -and $apps[0].MainWindowHandle -ne 0) -or $watch.Elapsed.TotalSeconds -gt 30)
    Assert-Check ($apps.Count -eq 1 -and $apps[0].MainWindowHandle -ne 0) 'GUI'
    Write-Host 'Không đăng nhập. Kiểm tra Taskbar rồi nhấn Ctrl+Q trong Nhevio hoặc chọn Thoát từ khay.'
    if (!$apps[0].WaitForExit(120000)) { throw 'Đang chờ thoát. Không ép dừng ứng dụng.' }
    Assert-Check ($apps[0].ExitCode -eq 0 -and
        (Select-String -LiteralPath $log -SimpleMatch $NhevioRelease.Commit -Quiet)) 'Runtime Log / commit'
}

Invoke-Setup $setupFile.FullName "/DIR=`"$data\invalid`"" 7
Invoke-Setup $setupFile.FullName "/DIR=`"$install`""
Test-Installed
Assert-Check (!(Test-Path -LiteralPath $startup) -and !(Test-Path -LiteralPath $data)) 'Startup OFF / no profile'
if ($LaunchGui) {
    Test-Gui $desktop
    Test-Gui $start
} else { Write-Host 'SKIP GUI / Runtime Log (-LaunchGui)' }

[void][IO.Directory]::CreateDirectory($data)
$probe = Join-Path $data ('fixture-' + [guid]::NewGuid() + '.txt')
Set-Content -LiteralPath $probe -Value 'synthetic fixture'
$before = (Get-FileHash -LiteralPath $probe).Hash
if ($LaunchGui) { $logBefore = (Get-FileHash -LiteralPath $log).Hash }
$lock = [IO.File]::Open($exe, 'Open', 'Read', 'Read')
try { Invoke-Setup $setupFile.FullName '' 7 } finally { $lock.Dispose() }
Invoke-Setup $setupFile.FullName '/TASKS=desktopicon,startup'
Test-Shortcut $startup
Test-Installed
Invoke-Setup $setupFile.FullName '/TASKS=desktopicon'
Assert-Check (!(Test-Path -LiteralPath $startup)) 'Startup OFF'
Assert-Check ((Get-FileHash -LiteralPath $probe).Hash -eq $before) 'profile / reinstall'
$uninstaller = @(Get-ChildItem -LiteralPath $install -Filter 'unins*.exe' -File)
if ($uninstaller.Count -ne 1) { throw 'Không xác định được trình gỡ cài đặt.' }
Invoke-Setup $uninstaller[0].FullName ''
Assert-Check (!(Test-Path -LiteralPath $exe) -and !(Test-Path -LiteralPath $desktop) -and
    !(Test-Path -LiteralPath $start) -and !(Test-Path -LiteralPath $startup) -and
    !(Test-Path -LiteralPath $key)) 'uninstall'
Assert-Check ((Get-FileHash -LiteralPath $probe).Hash -eq $before) 'profile / uninstall'
if ($LaunchGui) { Assert-Check ((Get-FileHash -LiteralPath $log).Hash -eq $logBefore) 'Runtime Log / uninstall' }
Write-Host 'Hoàn tất. Hồ sơ tổng hợp vẫn còn trong máy thử nghiệm.'
