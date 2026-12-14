#requires -Version 7.0
# Scope: candidates just built here. Matching local files are not independent Setup pins.
function Assert-PreviewRevision(
    [string]$Expected, [string]$Head, [string]$Branch, [string]$Origin, [string[]]$Tip, [bool]$Dirty
) {
    if ($Expected -cnotmatch '^[a-f0-9]{40}\z' -or $Expected -match '^0+$' -or $Head -cne $Expected -or
        $Dirty -or $Branch -cne 'refs/heads/lite/implementation' -or
        $Origin -cnotmatch '^https://github\.com/huykhue-maker/ctdozlite(\.git)?\z' -or
        $Tip.Count -ne 1 -or $Tip[0] -cne "$Head`t$Branch") {
        throw 'Preview revision mismatch: verify clean branch, HTTPS origin and pinned SHA.'
    }
}

function Confirm-PreviewSource([string]$Expected) {
    $head = & git rev-parse HEAD
    if ($LASTEXITCODE) { throw 'Cannot read HEAD.' }
    $branch = & git symbolic-ref --quiet HEAD
    if ($LASTEXITCODE) { throw 'Expected an attached Preview branch.' }
    $origin = & git remote get-url origin
    if ($LASTEXITCODE) { throw 'Cannot resolve origin.' }
    $dirty = & git status --porcelain --untracked-files=normal
    if ($LASTEXITCODE) { throw 'Cannot read status.' }
    # Reject the wrong remote before contacting it.
    if ($origin -cnotmatch '^https://github\.com/huykhue-maker/ctdozlite(\.git)?\z') {
        throw 'Unexpected GitHub repository.'
    }
    $tip = & git ls-remote --exit-code origin refs/heads/lite/implementation
    if ($LASTEXITCODE) { throw 'Could not verify GitHub ref.' }
    Assert-PreviewRevision $Expected $head $branch $origin $tip ([bool]$dirty)
}

function Get-PreviewSuite([string]$Path) {
    $result = [ordered]@{passed=0; ignored=0; warning_lines=0}
    foreach ($line in Get-Content -LiteralPath $Path) {
        if ($line -cmatch '^warning[:\[]') { $result.warning_lines++ }
        if ($line -cnotmatch '^test result:') { continue }
        if ($line -cnotmatch '^test result: ok\. (\d+) passed; 0 failed; (\d+) ignored; \d+ measured; 0 filtered out;') {
            throw 'Incomplete or failing test suite.'
        }
        $result.passed += [int]$Matches[1]
        $result.ignored += [int]$Matches[2]
    }
    if (!$result.passed) { throw 'Empty test suite.' }
    return $result
}

function Get-PreviewMeasurements([string[]]$Rows, [string[]]$Runtime) {
    $enabled = 0
    $disabled = 0
    foreach ($line in $Runtime) {
        if ($line -cmatch '^NHEVIO_RUNTIME_AB (.+)$') {
            $sample = $Matches[1] | ConvertFrom-Json
            if ($sample.enabled -isnot [bool]) { throw 'Invalid A/B measurement.' }
            if ($sample.enabled) { $enabled++ } else { $disabled++ }
        }
    }
    $replays = @($Rows -cmatch '\bSQLITE_REPLAY pass=[0-5] rows=2048 elapsed_us=\d+')
    foreach ($pass in 0..5) {
        if (@($replays -cmatch "pass=$pass ").Count -ne 1) { throw 'Missing SQLite replay measurement.' }
    }
    $group = @($Rows -cmatch '\battempts=128 .* written=')
    if ($enabled -ne 3 -or $disabled -ne 3 -or
        @($Rows -cmatch '\bSYNC_V2_BATCH batched=true rows=2048 elapsed_us=\d+ wal_bytes=\d+').Count -ne 3 -or
        @($Rows -cmatch '\bSYNC_V2_BATCH batched=false rows=2048 elapsed_us=\d+ wal_bytes=\d+').Count -ne 3 -or
        $group.Count -ne 1 -or $group[0] -cnotmatch ' written=(\d+) ') {
        throw 'Incomplete synthetic measurements.'
    }
    $written = [int]$Matches[1]
    if ($written -lt 1 -or $written -gt 128) { throw 'Invalid group measurement.' }
    return [ordered]@{runtime_on=$enabled; runtime_off=$disabled; sqlite_replay=6; sqlite_wal=6;
        group_written=$written; group_not_observed=(128 - $written)}
}

function Assert-PreviewKit([string]$Path, [hashtable]$Expected) {
    $pending = $Expected.Clone()
    $zip = [IO.Compression.ZipFile]::OpenRead($Path)
    try {
        foreach ($entry in $zip.Entries) {
            $name = $entry.FullName.Replace('\','/')
            if (!$Expected.ContainsKey($name)) { continue }
            if (!$pending.ContainsKey($name)) { throw 'Duplicate TestKit identity.' }
            $stream = $entry.Open()
            try {
                if ((Get-FileHash -InputStream $stream -Algorithm SHA256).Hash -ine $pending[$name]) {
                    throw 'TestKit identity mismatch.'
                }
            } finally { $stream.Dispose() }
            $pending.Remove($name)
        }
        if ($pending.Count) { throw 'Missing TestKit identity.' }
    } finally { $zip.Dispose() }
}

function Expand-PreviewFfmpeg([string]$ArchivePath, [string]$Destination) {
    # Same archive as .github/workflows/windows-lite.yml. Never execute an unpinned local EXE.
    $stream = [IO.File]::OpenRead((Resolve-Path -LiteralPath $ArchivePath).Path)
    try {
        if ((Get-FileHash -InputStream $stream -Algorithm SHA256).Hash -ine
            'b9bbbb3acece000cbeec994f856649354e52c773807841e78908374b24d658fd') {
            throw 'FFmpeg archive checksum mismatch.'
        }
        $stream.Position = 0
        $zip = [IO.Compression.ZipArchive]::new($stream, [IO.Compression.ZipArchiveMode]::Read)
        try {
            $ff = @($zip.Entries | Where-Object Name -eq 'ffmpeg.exe')
            if ($ff.Count -ne 1) { throw 'Expected one pinned ffmpeg.exe.' }
            [IO.Compression.ZipFileExtensions]::ExtractToFile($ff[0], $Destination)
        } finally { $zip.Dispose() }
    } finally { $stream.Dispose() }
}

function Assert-PreviewProfile([string]$Trial) {
    $trialProfile = (New-Item -ItemType Directory -Path "$Trial/.temporary-profile").FullName
    $stdout = "$Trial/selected.txt"
    $process = Start-Process -FilePath "$Trial/Portable/App/Nhevio.exe" -WorkingDirectory "$Trial/Portable" `
        -ArgumentList @('--data-dir', ('"{0}"' -f $trialProfile), '--print-data-dir') -PassThru -RedirectStandardOutput $stdout
    try {
        if (!$process.WaitForExit(15000)) {
            $process.Kill()
            $process.WaitForExit()
            throw 'Preview profile smoke timed out.'
        }
        $process.WaitForExit()
        if ($process.ExitCode -ne 0 -or (Get-Content -LiteralPath $stdout -Raw).Trim() -ine $trialProfile) {
            throw 'Unexpected Preview profile.'
        }
        Remove-Item -LiteralPath $stdout
    } finally { $process.Dispose() }
}

function Assert-PreviewRender([object]$Evidence) {
    foreach ($key in 'frames','peak_image_textures') {
        if ($Evidence.$key -isnot [int] -and $Evidence.$key -isnot [long]) { throw 'Missing interactive counters.' }
    }
    if ($Evidence.render_scope -cne 'interactive_egui' -or $Evidence.frames -lt 1 -or
        $Evidence.peak_image_textures -lt 1 -or $Evidence.sqlite_quick_check -isnot [bool] -or
        !$Evidence.sqlite_quick_check -or $Evidence.worker_joined -isnot [bool] -or !$Evidence.worker_joined -or
        $Evidence.texture_handles_released -isnot [bool] -or !$Evidence.texture_handles_released -or
        ($Evidence.datasets -join ',') -cne '1000,10000,50000') { throw 'Missing interactive fixture evidence.' }
}

function Invoke-PreviewRender([string]$Fixture, [string]$Scratch, [string]$Log) {
    # The packaged fixture exits by itself; never send input to the desktop or an unrelated process.
    $directory = (New-Item -ItemType Directory -Path $Scratch).FullName
    $process = Start-Process -FilePath $Fixture -WorkingDirectory $directory -PassThru `
        -RedirectStandardError "$Log/render.stderr" -ArgumentList @(('"{0}"' -f $directory), '12', '1000,10000,50000')
    try {
        if (!$process.WaitForExit(120000)) {
            $process.Kill()
            $process.WaitForExit()
            throw 'Interactive fixture timed out.'
        }
        $process.WaitForExit()
        if ($process.ExitCode -ne 0 -or (Get-Content -LiteralPath "$directory/status" -Raw) -cne 'complete' -or
            (Test-Path -LiteralPath "$directory/session.json")) { throw 'Interactive fixture failed.' }
        Assert-PreviewRender (Get-Content -LiteralPath "$directory/evidence.json" -Raw | ConvertFrom-Json)
        Copy-Item -LiteralPath "$directory/evidence.json" -Destination "$Log/render.json"
    } finally { $process.Dispose() }
}
