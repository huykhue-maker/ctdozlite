#requires -Version 7.0
# Run only in a disposable Windows VM/account. Keep the synthetic profile for inspection.
[CmdletBinding()]
param(
    [Parameter(Mandatory)][string] $Setup,
    [Parameter(Mandatory)][string] $SetupSha256,
    [Parameter(Mandatory)][string] $Commit,
    [Parameter(Mandatory)][string] $ZipSha256,
    [Parameter(Mandatory)][string] $ExeSha256,
    [string] $PreviousSetup,
    [switch] $InteractiveRemoval,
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
$NhevioRelease = New-NhevioRelease $Commit $ZipSha256 $ExeSha256
$build = Get-VerifiedSetup $setupFile.FullName $SetupSha256 $NhevioRelease
Assert-Check ($setupFile.VersionInfo.ProductVersion.Trim() -ceq $NhevioRelease.Version -and
    $setupFile.VersionInfo.FileVersion.Trim() -ceq $NhevioRelease.NumericVersion) 'Preview PE'
if ($PreviousSetup) {
    Assert-Check ((Get-FileHash -LiteralPath $PreviousSetup).Hash -ieq $NhevioRc9.SetupHash) 'RC.9 pin'
}
$install = Join-Path $env:LOCALAPPDATA ("Ứng dụng kiểm thử " + [guid]::NewGuid() + '\Nhevio')
$exe = Join-Path $install 'App/Nhevio.exe'
$data = Join-Path $env:LOCALAPPDATA 'Nhevio\Data'
$log = Join-Path $data 'logs\NHEVIO_RUNTIME.md'
$key = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\{7DEFC229-A9AB-42FD-98B8-C8959CCD6863}_is1'
$desktop = Join-Path ([Environment]::GetFolderPath('DesktopDirectory')) 'Nhevio.lnk'
$start = Join-Path ([Environment]::GetFolderPath('Programs')) 'Nhevio.lnk'
$startup = Join-Path ([Environment]::GetFolderPath('Startup')) 'Nhevio.lnk'
foreach ($path in $install,$key,$desktop,$start,$startup,(Split-Path $data),"$env:LOCALAPPDATA\ctdozlite") {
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

$outside = Join-Path $env:LOCALAPPDATA ("Nhevio-fixture-" + [guid]::NewGuid())
[void][IO.Directory]::CreateDirectory($outside)
$canary = Join-Path $outside 'outside.txt'
Set-Content -LiteralPath $canary -Value 'synthetic outside'
$canaryHash = (Get-FileHash -LiteralPath $canary).Hash
$legacy = Join-Path $data 'before-upgrade.txt'
if ($PreviousSetup) {
    Invoke-Setup $PreviousSetup "/DIR=`"$install`""
    Assert-Check ((Get-FileHash -LiteralPath $exe).Hash -ieq $NhevioRc9.ExeHash) 'installed RC.9'
    [void][IO.Directory]::CreateDirectory($data)
    Set-Content -LiteralPath $legacy -Value 'synthetic before'
    $original = (Get-FileHash -LiteralPath $legacy).Hash
    Copy-Item -LiteralPath $data -Destination "$outside/before" -Recurse
    $lock = [IO.File]::Open($exe, 'Open', 'Read', 'Read')
    try { Invoke-Setup $setupFile.FullName '' 7 } finally { $lock.Dispose() }
} else { Write-Host 'SKIP cross-version upgrade and rollback (-PreviousSetup)' }
Invoke-Setup $setupFile.FullName "/DIR=`"$data\invalid`"" 7
Invoke-Setup $setupFile.FullName "/DIR=`"$install`""
Test-Installed
Assert-Check (!(Test-Path -LiteralPath $startup)) 'Startup OFF'
if ($PreviousSetup) {
    Assert-Check ((Get-FileHash -LiteralPath $legacy).Hash -eq $original) 'upgrade before launch'
} else { Assert-Check (!(Test-Path -LiteralPath $data)) 'no profile' }
Invoke-Setup $setupFile.FullName "/DIR=`"$outside\new`"" 7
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
$profileLock = [IO.File]::Open("$data/ctdozlite.lock", 'OpenOrCreate', 'ReadWrite', 'None')
try { Invoke-Setup $setupFile.FullName '' 7 } finally { $profileLock.Dispose() }
$foreign = $ws.CreateShortcut($desktop)
$foreign.TargetPath = "$env:WINDIR\System32\notepad.exe"
$foreign.Save()
try {
    $otherHash = (Get-FileHash -LiteralPath $desktop).Hash
    Invoke-Setup $setupFile.FullName '/TASKS=startup' 7
    Assert-Check ((Get-FileHash -LiteralPath $desktop).Hash -eq $otherHash) 'foreign shortcut preserved'
} finally {
    $foreign.TargetPath = $exe
    $foreign.Save()
}
Invoke-Setup $setupFile.FullName '/TASKS=startup'
Test-Shortcut $startup
Test-Shortcut $start
Assert-Check (!(Test-Path -LiteralPath $desktop)) 'Desktop OFF'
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
if ($PreviousSetup) {
    Move-Item -LiteralPath $data -Destination "$outside/after"
    Invoke-Setup $PreviousSetup "/DIR=`"$install`""
    Copy-Item -LiteralPath "$outside/before" -Destination $data -Recurse
    Assert-Check ((Get-FileHash -LiteralPath $legacy).Hash -eq $original -and
        !(Test-Path -LiteralPath $probe) -and (Get-FileHash -LiteralPath $exe).Hash -ieq $NhevioRc9.ExeHash) 'rollback'
    Test-Shortcut $desktop
    Invoke-Setup "$install/unins000.exe" ''
    Move-Item -LiteralPath $data -Destination "$outside/restored"
    Move-Item -LiteralPath "$outside/after" -Destination $data
}
if ($InteractiveRemoval) {
    foreach ($name in 'accounts/A/db.sqlite-wal','accounts/B/key','cache/temp','logs/synthetic.md') {
        $path = Join-Path $data $name
        [void][IO.Directory]::CreateDirectory((Split-Path $path))
        Set-Content -LiteralPath $path -Value 'synthetic'
    }
    foreach ($erase in $false,$true) {
        Invoke-Setup $setupFile.FullName "/DIR=`"$install`""
        Test-Installed
        if ($erase) { Write-Host 'Xác nhận xóa hai lần CHỈ với hồ sơ tổng hợp.' }
        else { Write-Host 'Đồng ý gỡ và chọn xóa, sau đó từ chối ở xác nhận cuối.' }
        $proc = Start-Process -FilePath "$install/unins000.exe" -PassThru -Wait
        Assert-Check ($proc.ExitCode -eq 0 -and !(Test-Path -LiteralPath $key)) 'interactive uninstall'
        if ($erase) { Assert-Check (!(Test-Path -LiteralPath $data)) 'entire profile removed' }
        else { Assert-Check ((Get-FileHash -LiteralPath $probe).Hash -eq $before) 'consent declined' }
    }
    Invoke-Setup $setupFile.FullName "/DIR=`"$install`""
    Assert-Check (!(Test-Path -LiteralPath $data)) 'reinstall without profile'
    Invoke-Setup "$install/unins000.exe" ''
} else { Write-Host 'SKIP interactive consent (-InteractiveRemoval)' }
Assert-Check ((Get-FileHash -LiteralPath $canary).Hash -eq $canaryHash) 'outside preserved'
