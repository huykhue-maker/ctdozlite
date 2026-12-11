[CmdletBinding()]
param(
    [switch] $Build,
    [switch] $Test
)

$ErrorActionPreference = 'Stop'
if ($env:OS -ne 'Windows_NT') {
    throw 'Run this script on Windows x64.'
}

$toolchain = '1.100.1'
$target = 'x86_64-pc-windows-msvc'
$repo = (Resolve-Path (Join-Path $PSScriptRoot '../..')).Path
$null = Get-Command rustup -ErrorAction Stop
$vswhere = Join-Path ${env:ProgramFiles(x86)} 'Microsoft Visual Studio/Installer/vswhere.exe'
if (!(Test-Path -LiteralPath $vswhere -PathType Leaf)) {
    throw 'Install Visual Studio Build Tools with Desktop development with C++ and a Windows SDK.'
}
$vs = & $vswhere -latest -products '*' -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath
if ($LASTEXITCODE -ne 0 -or !$vs) { throw 'MSVC x64 tools are unavailable.' }
Import-Module (Join-Path $vs 'Common7/Tools/Microsoft.VisualStudio.DevShell.dll')
Enter-VsDevShell -VsInstallPath $vs -SkipAutomaticLocation -DevCmdArguments '-arch=x64 -host_arch=x64'
$null = Get-Command cl.exe, cmake -ErrorAction Stop

function Invoke-Checked {
    param([string] $Program, [string[]] $Arguments)
    & $Program @Arguments
    if ($LASTEXITCODE -ne 0) {
        throw "$Program $($Arguments -join ' ') exited $LASTEXITCODE."
    }
}

Push-Location -LiteralPath $repo
try {
    Invoke-Checked rustup @('toolchain', 'install', $toolchain, '--profile', 'minimal', '--target', $target)
    Invoke-Checked rustup @('run', $toolchain, 'cargo', 'fetch', '--locked', '--target', $target)
    $cargo = @('run', $toolchain, 'cargo')
    $lite = @('--locked', '--target', $target, '--no-default-features', '--features', 'lite')
    if ($Build) {
        Invoke-Checked rustup ($cargo + @('build', '--release', '--bin', 'ctdozlite') + $lite)
    }
    if ($Test) {
        Invoke-Checked python @('scripts/check_invariants.py')
        Invoke-Checked rustup ($cargo + @('test', '--no-fail-fast') + $lite)
    }
} finally {
    Pop-Location
}
