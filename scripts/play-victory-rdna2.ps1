# play-victory-rdna2.ps1 — VIctory launcher for the RDNA 2 rig (RX 6800 XT, Xeon E5-2696 v3 14c/14t, 32 GB).
#
# This is the permanent, central entry point for starting the title with VIctory and for managing the
# settings, profiles and future engine optimizations. It is maintained together with the engine: every
# new verified VICTORY_* switch should be reflected here in the matching profile.
#
# It does NOT delegate to scripts\play-foxhound.ps1. It starts the engine directly with the subcommand
# the binary supports today — `victory.exe play <game.exe> --series-s --framegen ... --fg-type ... --fps ...
# --set VICTORY_X=V` — so the launcher's configuration and the engine's own settings cannot drift apart.
# `victory.exe play` clears stale VICTORY_* variables (keeping only path variables such as VICTORY_HOME,
# VICTORY_GAME_DIR, VICTORY_FIDELITYFX_DIR, VICTORY_LOG) and applies its built-in defaults; `--set`
# overrides are applied on top and written to the engine's own log, so every launcher setting reaches
# the game process.
#
# The console profile and output resolution are FIXED for this rig and cannot be changed by any
# profile or launch option: the launcher always passes `--series-s`, and the title's own Series S
# preset makes the output 1920x1080 (the engine's `--res 1440`/`1080to1440`/`4k` path requires
# Series X, so it is not offered). There is no `-Res` or `-SeriesS` parameter and no menu choice
# that can reach Series X or another resolution.
#
# Usage:
#   scripts\play-victory-rdna2.ps1                      # menu
#   scripts\play-victory-rdna2.ps1 -Profile Normal     # straight start, no menu
#   scripts\play-victory-rdna2.ps1 -Profile Diagnostic # diagnostics build + VICTORY_SHADOW_UNHANDLED=1
#   scripts\play-victory-rdna2.ps1 -Profile Performance
#   scripts\play-victory-rdna2.ps1 -Profile Normal -FrameGen 0   # frame generation off
#   scripts\play-victory-rdna2.ps1 -Profile Normal -NoBackup     # skip the save backup
#   scripts\play-victory-rdna2.ps1 -Check                      # show what would run, do not start
#
# Profiles:
#   Normal       release build, 1920x1080 + Series S, FSR 3.1, FSR 3 frame generation 2x, engine defaults.
#   Diagnostic   diag build, 1920x1080 + Series S, FSR 3.1, FG 2x, VICTORY_SHADOW_UNHANDLED=1.
#   Performance  release build, 1920x1080 + Series S, FSR 3.1, FG 2x, engine defaults.
#
# Windows PowerShell 5.1. Run from a normal (non-elevated) window.

param(
    [ValidateSet('Normal', 'Diagnostic', 'Performance')][string]$Profile = 'Normal',
    [ValidateSet('release', 'diag')][string]$Build = '',
    [ValidateRange(0, 6)][int]$FrameGen = 2,
    [ValidateSet('auto', 'fsr')][string]$FgType = 'auto',
    [ValidateRange(1, 1000)][int]$Fps = 1000,
    [switch]$NoBackup,
    [switch]$Check,
    [string]$GameDir = ''
)

$ErrorActionPreference = 'Stop'

$repo = Split-Path $PSScriptRoot -Parent

# Output encoding: paths and log lines are UTF-8. Restored on exit.
$prevEncoding = [Console]::OutputEncoding
function Reset-Encoding { [Console]::OutputEncoding = $script:prevEncoding }

# ---------------------------------------------------------------------------
# Central configuration.
#
# Every switch the launcher may set lives here, in one place, with its profile,
# value, rationale, and whether it is an engine default (left alone) or a
# launcher override (applied with --set). To add a future engine optimization:
#   1. confirm the switch is read by the code (grep the crate);
#   2. add it to the matching profile below with a one-line rationale;
#   3. the menu, the config echo and the launcher log pick it up automatically.
# Do not set a switch the engine does not read. Do not force an engine default
# that needs no override.
# ---------------------------------------------------------------------------

# Engine built-in defaults (apps\victory\src\play.rs, SETTINGS). A verified
# snapshot, kept as the single reference for what the engine applies by itself.
# The launcher does NOT set these — victory.exe applies them — so a profile only
# carries launcher overrides. When the engine changes a default, confirm it here
# and in the matching profile; do not duplicate a switch the engine already sets.
$EngineDefaults = [ordered]@{
    'VICTORY_THIN'                  = '1'
    'VICTORY_JOIN_PARTS'            = '8'
    'VICTORY_RELAY'                 = '2'
    'VICTORY_RELAY_COPY'            = '1'
    'VICTORY_WIDE_BACK'             = '1'
    'VICTORY_CARD_REHASH_RUNS'      = '1'
    'VICTORY_JOIN_COPIES'           = '1'
    'VICTORY_CARD_STEPS'            = '2'
    'VICTORY_CARD_BUFFERS_MIN_KB'   = '64'
    'VICTORY_INDIRECT_WINDOW'       = '1'
    'VICTORY_INDIRECT_BATCH'        = '2'
    'VICTORY_UPLOAD_AHEAD'          = '1'
    'VICTORY_SHOW_AFTER'            = '1'
    'VICTORY_MAP_THREADS'           = '1'
    'VICTORY_TEXSPK_PASS_MS'        = '8'
    'VICTORY_PASSES_HOT'            = '1'
    'VICTORY_HELPER_PRIORITY'       = '1'
    'VICTORY_WC_NO_BACK'            = '1'
    'VICTORY_WC_NO_BACK_MIN_KB'     = '1024'
    'VICTORY_SOFT_VIEWS'            = 'copies'
    'VICTORY_TEXTURE_POOL'           = '1'
    'VICTORY_RIPE_BLOCKS'            = '0'
    'VICTORY_TEXTURE_NO_WAIT'       = '1'
    'VICTORY_TEXTURE_CATCHUP'        = '1'
    'VICTORY_TEXTURE_STAGE_MS'       = '24'
    'VICTORY_LEVELS_ON_DEMAND'      = '0'
    'VICTORY_PRELUDE_UPLOADS'       = '1'
    'VICTORY_SHOW_NEW_LATER'        = '1'
    'VICTORY_POOL_SMALL'            = '0'
    'VICTORY_TABLED_REREAD'         = '1'
    'VICTORY_QUEUE_HOST_TEXTURES'   = '0'
    'VICTORY_HEAP_SYNC_FIRST'       = '1'
    'VICTORY_SYNC_IN_PLACE'         = '1'
    'VICTORY_SPANS_QUICK'           = '1'
    'VICTORY_SYNC_FINE'             = '1'
    'VICTORY_HEAP_SYNC_AT_SUBMIT'   = '1'
    'VICTORY_AMBIENT'                = '0.8'
    'VICTORY_AMBIENT_AIR'           = '1'
    'VICTORY_BVH_MISS'               = '1'
    'VICTORY_NAN_SCRUB'              = '1'
    'VICTORY_EARLY_DEPTH'           = '1'
    'VICTORY_LEAVE_OUT'             = '02384a60fda6f2d0,731a39171b568298'
    'VICTORY_PIPELINE_BOOK'         = '1'
    'VICTORY_SLOT_EVICT'            = '1'
    'VICTORY_SAMPLED_MARKS'         = '1'
    'VICTORY_SAMPLED_EVICT'         = '0'
    'VICTORY_ALLOCATOR_TRIM'        = '1'
    'VICTORY_BUDGET_PACK'           = '1'
}

# Profiles. Each is a hashtable of launcher overrides (applied with --set).
# A profile that needs nothing beyond the engine defaults carries an empty
# table. Rationale per switch is inline.
$Profiles = @{
    # Normal play: engine defaults are already tuned for this rig; nothing forced.
    Normal = [ordered]@{
        # (empty: rely on the engine's own defaults)
    }

    # Diagnostics: the diagnostics build already carries --features diagnostics.
    # VICTORY_SHADOW_UNHANDLED=1 turns on the placed-texture format-gate counter
    # (crates\victory-gpu\src\texture.rs) so a run can confirm whether the
    # 28/98-style block-format mismatch is reached at runtime. It only adds
    # logging; it does not change engine behaviour.
    Diagnostic = [ordered]@{
        'VICTORY_SHADOW_UNHANDLED' = '1'
    }

    # Performance comparison baseline: engine defaults, no diagnostics. The
    # thread pools are already auto-sized for 14 physical cores by the engine
    # (pipeline workers = 2/3 of cores clamped, land = cores/4, under = 6),
    # so no worker override is forced here — more workers are not always faster.
    Performance = [ordered]@{
        # (empty: rely on the engine's own defaults)
    }
}

# Variables victory.exe keeps when it clears stale VICTORY_* values (the engine's
# KEPT list, apps\victory\src\play.rs): VICTORY_HOME, VICTORY_ADAPTER, VICTORY_CONFIG,
# VICTORY_GAME_DIR, VICTORY_CACHE_DIR, VICTORY_DATA_DIR, VICTORY_STREAMLINE_DIR,
# VICTORY_FIDELITYFX_DIR, VICTORY_LOG, VICTORY_ALLOW_MODDED, VICTORY_MENU_PAD and the
# mouse/wheel vars. Of these the launcher sets only VICTORY_GAME_DIR and
# VICTORY_FIDELITYFX_DIR (above); VICTORY_HOME, VICTORY_CACHE_DIR and VICTORY_DATA_DIR
# are left where the user put them and never overwritten.

# ---------------------------------------------------------------------------
# Logging.
# ---------------------------------------------------------------------------

$launcherLogDir = Join-Path $env:LOCALAPPDATA 'victory\launcher'
function New-LauncherLog {
    New-Item -ItemType Directory -Force -Path $script:launcherLogDir | Out-Null
    $path = Join-Path $script:launcherLogDir ('victory-rdna2-{0:yyyyMMdd-HHmmss}.log' -f (Get-Date))
    $sw = [IO.StreamWriter]::new($path, $false, [Text.UTF8Encoding]::new($false))
    $sw.AutoFlush = $true
    return [pscustomobject]@{ Path = $path; Writer = $sw }
}
function Write-Log($log, $line) {
    if ($null -ne $log) { $log.Writer.WriteLine($line) }
}

# ---------------------------------------------------------------------------
# Hardware / system detection.
# ---------------------------------------------------------------------------

function Get-SystemInfo {
    $os = (Get-CimInstance Win32_OperatingSystem -ErrorAction SilentlyContinue)
    $cs = (Get-CimInstance Win32_ComputerSystem -ErrorAction SilentlyContinue)
    $gpu = (Get-CimInstance Win32_VideoController -ErrorAction SilentlyContinue | Select-Object -First 1)
    [pscustomobject]@{
        OS        = if ($os) { $os.Caption } else { 'unknown' }
        OSBuild   = if ($os) { $os.BuildNumber } else { '0' }
        IsWin10   = if ($os) { ($os.Caption -like '*Windows 10*') } else { $false }
        CPU       = if ($cs) { $cs.Name } else { 'unknown' }
        LogicalCPUs = [Environment]::ProcessorCount
        RAM_GB    = if ($cs) { [math]::Round($cs.TotalPhysicalMemory / 1GB, 1) } else { 0 }
        GPU       = if ($gpu) { $gpu.Name } else { 'no card found' }
        # AdapterRAM is a 32-bit WMI value: it caps at about 4 GB on cards with more
        # (an RX 6800 XT has 16 GB and still reads ~4 GB here). This is a display
        # limitation of the WMI query, not a DXGI budget and not the engine's view:
        # the engine reports the console's own memory split to the title, not the
        # card's VRAM (dxgi.rs, adapter_description).
        GPU_VRAM_GB = if ($gpu) { [math]::Round($gpu.AdapterRAM / 1GB, 1) } else { 0 }
        GPU_VRAM_Note = 'WMI AdapterRAM (32-bit; may be capped for cards over 4 GB)'
    }
}

# ---------------------------------------------------------------------------
# Game / engine location.
# ---------------------------------------------------------------------------

function Test-GameDir([string]$d) {
    if (-not $d -or -not (Test-Path -LiteralPath (Join-Path $d 'game_scarlett_master.exe'))) { return $false }
    return (Test-Path -LiteralPath (Join-Path $d 'shaders.rpf')) -or
           (Test-Path -LiteralPath (Join-Path $d 'MicrosoftGame.config'))
}
function Find-GameDir {
    $txt = Join-Path $repo 'game_dir.txt'
    if (Test-Path -LiteralPath $txt) {
        $d = (Get-Content -LiteralPath $txt -Encoding UTF8 -TotalCount 1).Trim().Trim('"')
        if (Test-GameDir $d) { return $d }
    }
    foreach ($drive in (Get-PSDrive -PSProvider FileSystem | Where-Object { $null -ne $_.Free })) {
        $cands = @(Get-ChildItem -LiteralPath $drive.Root -Directory -ErrorAction SilentlyContinue)
        $cands += @($cands | ForEach-Object { Get-ChildItem -LiteralPath $_.FullName -Directory -ErrorAction SilentlyContinue })
        foreach ($c in $cands) { if (Test-GameDir $c.FullName) { return $c.FullName } }
    }
    return $null
}

# The engine binary for a build.
function Get-VictoryExe([string]$build) {
    $rel = if ($build -eq 'diag') { 'diag' } else { 'release' }
    $p = Join-Path $repo "target\$rel\victory.exe"
    if (Test-Path -LiteralPath $p) { return $p }
    return $null
}

# ---------------------------------------------------------------------------
# AMD FidelityFX (FSR 3.1 upscaler + FSR 3 frame generation).
# ---------------------------------------------------------------------------

function Find-FidelityFX {
    # Where victory.exe looks, in its order (apps\victory\src\play.rs, fidelityfx_dir):
    # VICTORY_FIDELITYFX_DIR, else %LOCALAPPDATA%\victory\amd-fidelityfx, else beside the binary.
    $candidates = @()
    if ($env:VICTORY_FIDELITYFX_DIR) {
        $candidates += $env:VICTORY_FIDELITYFX_DIR
    }
    $candidates += (Join-Path $env:LOCALAPPDATA 'victory\amd-fidelityfx')
    $candidates += (Join-Path $repo 'amd-sdk\FidelityFX\bin')
    foreach ($c in $candidates) {
        if (Test-Path -LiteralPath (Join-Path $c 'amd_fidelityfx_framegeneration_dx12.dll')) {
            return $c
        }
    }
    return $null
}

# ---------------------------------------------------------------------------
# Preflight checks.
# ---------------------------------------------------------------------------

function Assert-Preflight {
    param($sys, $victoryExe, $build, $gameExe, $fxDir, $framegenOn)
    $errors = @()

    if (-not $sys.IsWin10) {
        $errors += "Windows 10 is required (found: $($sys.OS) build $($sys.OSBuild))."
    }
    if (-not $victoryExe) {
        $errors += "victory.exe was not found for build '$build'. Build it first: " +
            "cargo build --locked --release -p victory   (or  --profile diag -p victory --features diagnostics)."
    }
    if (-not $gameExe) {
        $errors += "game_scarlett_master.exe was not found. Put the game folder's full path on the first line of game_dir.txt."
    }
    if ($framegenOn -and -not $fxDir) {
        # Not a hard error: victory.exe play offers to fetch AMD's files (victory get-fsr).
        Write-Host 'AMD FidelityFX files not found: frame generation needs them. victory.exe will offer to fetch them (Get-AMD-FSR.cmd does it on its own).'
    }
    # D3D12 / Shader Model 6.6: Windows 10's own D3D12 stops at SM 6.5; the title needs 6.6.
    # victory.exe looks for the D3D12 Agility SDK (D3D12Core.dll) in a D3D12 folder beside the
    # binary and fetches it (victory get-d3d12) where it is missing. Check it here without
    # starting the engine; the launcher does not download or replace any runtime file itself.
    if ($victoryExe) {
        $d3d12 = Join-Path (Split-Path $victoryExe -Parent) 'D3D12\D3D12Core.dll'
        if (-not (Test-Path -LiteralPath $d3d12)) {
            Write-Host "D3D12 Agility SDK runtime (D3D12\D3D12Core.dll) not found beside victory.exe: victory.exe play will fetch it, or the Windows 10 runtime (SM 6.5) is used."
        } else {
            Write-Host "D3D12 Agility SDK runtime found: $d3d12"
        }
    }
    if (Get-Process victory -ErrorAction SilentlyContinue) {
        $errors += 'victory is already running. Close it first.'
    }
    return $errors
}

# ---------------------------------------------------------------------------
# Save backup.
# ---------------------------------------------------------------------------

function Get-DataDir($victoryExe) {
    # `victory config` prints the resolved config; the save directory is its data_dir.
    Push-Location $repo
    try {
        $out = & $victoryExe config 2>&1
        if ($LASTEXITCODE -ne 0) { return $null }
        $line = $out | Select-String '^data_dir\s+: (.+)$'
        if (-not $line) { return $null }
        return $ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath(
            (Join-Path $line.Matches[0].Groups[1].Value '7952987A'))
    } finally { Pop-Location }
}

function Backup-Saves($src, $log) {
    if (-not (Test-Path -LiteralPath $src)) {
        Write-Host ("No saves at {0}: nothing to back up." -f $src)
        return $true
    }
    $root = if (Test-Path 'D:\') { 'D:\victory-save-backups' } else { Join-Path $env:USERPROFILE 'victory-save-backups' }
    $dst = Join-Path $root ('7952987A-{0:yyyyMMdd-HHmmss}-before-rdna2' -f (Get-Date))
    New-Item -ItemType Directory -Force -Path $root | Out-Null
    Copy-Item -LiteralPath $src -Destination $dst -Recurse -Force
    $files = @(Get-ChildItem -LiteralPath $src -Recurse -File -Force)
    $bad = 0
    foreach ($f in $files) {
        $t = Join-Path $dst $f.FullName.Substring($src.Length)
        try {
            if (-not (Test-Path -LiteralPath $t) -or
                (Get-FileHash -LiteralPath $f.FullName).Hash -ne (Get-FileHash -LiteralPath $t).Hash) { $bad++ }
        } catch { $bad++ }
    }
    Write-Log $log "backup: $($files.Count) files -> $dst"
    if ($bad) {
        Write-Host "Save backup check failed ($bad of $($files.Count) files). Not starting."
        return $false
    }
    Write-Host "Saves backed up and checked: $dst ($($files.Count) files)"
    return $true
}

# ---------------------------------------------------------------------------
# Configuration table + environment.
# ---------------------------------------------------------------------------

# Build the effective launcher overrides for a profile, and set the kept
# path variables in this process's environment before the game starts.
function Set-LauncherEnvironment {
    param($profileSwitches, $gameExe, $fxDir)

    # Path variables the engine keeps: set them here so they reach the game.
    $env:VICTORY_GAME_DIR = Split-Path $gameExe -Parent
    if ($fxDir) { $env:VICTORY_FIDELITYFX_DIR = $fxDir }
    # VICTORY_HOME stays wherever the user or the engine put it; do not override.
    # VICTORY_LOG_FILE is set by victory.exe play itself.

    # The profile's tunable switches are passed to victory.exe play with --set
    # (authoritative: the engine applies them and writes them to its own log).
    # They are also recorded here for the launcher log; the engine clears them
    # from its environment and re-applies them from --set, so the game gets them.
    $setArgs = @()
    foreach ($k in $profileSwitches.Keys) {
        $setArgs += @('--set', "$k=$($profileSwitches[$k])")
    }
    return $setArgs
}

function Format-ConfigTable {
    param($profile, $profileSwitches, $sys, $build, $gameExe, $fxDir, $framegenX)
    $lines = @()
    $lines += '=' * 72
    $lines += "Profile : $profile   Build: $build"
    $lines += "Game    : $gameExe"
    $lines += "GPU     : $($sys.GPU) ($($sys.GPU_VRAM_GB) GB, $($sys.GPU_VRAM_Note))   CPU: $($sys.LogicalCPUs) logical, $($sys.RAM_GB) GB RAM"
    $lines += "Console : Xbox Series S (fixed)   Output: 1920x1080 (fixed)"
    $lines += "FSR 3.1 : on (VICTORY_FSR_PATH=1, the title's own FidelityFX)"
    if ($framegenX -ge 2) {
        $lines += "FrameGen: AMD FSR 3, $framegenX x (VICTORY_FSR_FRAMEGEN=1, VICTORY_FRAMEGEN_X=$framegenX)"
        $lines += "FidelityFX: $fxDir"
    } else {
        $lines += "FrameGen: off"
    }
    $lines += '-' * 72
    $lines += 'Launcher overrides (applied with --set, reach the game process):'
    if ($profileSwitches.Count -eq 0) {
        $lines += '  (none: engine defaults are used)'
    } else {
        foreach ($k in $profileSwitches.Keys) {
            $lines += "  $k = $($profileSwitches[$k])"
        }
    }
    $lines += '-' * 72
    $lines += 'Path variables set in this process (kept by the engine, inherited):'
    foreach ($v in @('VICTORY_GAME_DIR', 'VICTORY_FIDELITYFX_DIR')) {
        $val = [Environment]::GetEnvironmentVariable($v, 'Process')
        if ($val) { $lines += "  $v = $val" }
    }
    $lines += '=' * 72
    return $lines
}

# ---------------------------------------------------------------------------
# Launch.
# ---------------------------------------------------------------------------

function Start-Game {
    param($victoryExe, $gameExe, $framegen, $fgType, $fps, $setArgs, $log)

    # Console and resolution are fixed: always Series S (the title's Series S preset
    # makes the output 1920x1080). `--res` is not passed: its values (1440/1080to1440/4k)
    # take the Series X 1440p path, which is not this rig's target.
    $args = @('play', $gameExe, '--series-s', '--fg-type', $fgType, '--fps', [string]$fps)
    if ($framegen -ge 2) { $args += @('--framegen', [string]$framegen) }
    foreach ($a in $setArgs) { $args += $a }

    Write-Log $log "stage: launching victory.exe (Series S, 1920x1080)"
    Write-Log $log "launch: $victoryExe $($args -join ' ')"
    Write-Host "Starting VIctory (Series S, 1920x1080): $($args -join ' ')"
    Write-Host "victory.exe's own output is shown live below (preload progress, notes, errors)."
    Write-Host '-' * 72

    $psi = [Diagnostics.ProcessStartInfo]::new($victoryExe, $args)
    $psi.UseShellExecute = $false
    $psi.CreateNoWindow = $true
    $psi.RedirectStandardOutput = $true
    $psi.RedirectStandardError = $true
    $psi.StandardOutputEncoding = [Text.UTF8Encoding]::new($false)
    $psi.StandardErrorEncoding = [Text.UTF8Encoding]::new($false)
    $psi.WorkingDirectory = $repo
    $p = [Diagnostics.Process]::Start($psi)

    # Stream stdout line by line, live: victory.exe play echoes the settings it
    # applied, then a first start with frame generation runs a (long) shader
    # preload, then the title runs. Showing each line as it comes is what makes a
    # long preload, a note or an error visible instead of a silent wait. stderr
    # is drained in the background so a full pipe cannot block the process.
    $errTask = $p.StandardError.ReadToEndAsync()
    while ($null -ne ($line = $p.StandardOutput.ReadLine())) {
        if ($line) { Write-Host $line; Write-Log $log $line }
    }
    $p.WaitForExit()
    $err = $errTask.Result
    if ($err) {
        foreach ($l in ($err -split [Environment]::NewLine)) { if ($l) { Write-Host $l; Write-Log $log $l } }
    }
    $code = $p.ExitCode
    Write-Log $log "stage: victory.exe exited with code $code"
    if ($code -ne 0) {
        Write-Log $log "stage: failure - victory.exe ended with code $code; the game did not run to a clean exit. See the lines above for the stage that failed."
        Write-Host "victory.exe exited with code $code - the game did not run cleanly. See the output above for the failing stage."
    } else {
        Write-Log $log "stage: victory.exe ended cleanly (code 0)"
    }
    return $code
}

# ---------------------------------------------------------------------------
# Menu.
# ---------------------------------------------------------------------------

function Show-Menu {
    Write-Host ''
    Write-Host 'VIctory RDNA 2 launcher'
    Write-Host '1. NORMAL       - ordinary play (FSR 3.1, FSR 3 frame generation 2x)'
    Write-Host '2. DIAGNOSTIC   - data collection (diag build, VICTORY_SHADOW_UNHANDLED=1)'
    Write-Host '3. PERFORMANCE  - performance comparison (engine defaults, no diagnostics)'
    Write-Host '4. FSR FRAME GENERATION - on/off and amount'
    Write-Host '5. CONFIG CONTROL - show the active configuration'
    Write-Host '6. EXIT'
    Write-Host ''
    Write-Host 'Fixed for this rig: Xbox Series S console, 1920x1080 output (cannot be changed).'
    Write-Host ''
}

function Read-Choice($prompt, $valid) {
    $c = Read-Host $prompt
    while ($c -notin $valid) {
        Write-Host "Enter one of: $($valid -join ', ')"
        $c = Read-Host $prompt
    }
    return $c
}

# ---------------------------------------------------------------------------
# Main.
# ---------------------------------------------------------------------------

try {
    [Console]::OutputEncoding = [Text.UTF8Encoding]::new($false)

    $sys = Get-SystemInfo
    $log = New-LauncherLog

    Write-Log $log "# VIctory RDNA 2 launcher"
    Write-Log $log "# time: $(Get-Date -Format o)"
    Write-Log $log "# OS: $($sys.OS) build $($sys.OSBuild)   CPU: $($sys.CPU) ($($sys.LogicalCPUs) logical, $($sys.RAM_GB) GB RAM)"
    Write-Log $log "# GPU: $($sys.GPU) ($($sys.GPU_VRAM_GB) GB)"

    # Resolve the profile and its options from the menu or the parameters.
    $framegenOn = ($FrameGen -ge 2)

    # Game dir.
    if (-not $GameDir) { $GameDir = Find-GameDir }
    $gameExe = $null
    if (Test-GameDir $GameDir) { $gameExe = (Resolve-Path -LiteralPath (Join-Path $GameDir 'game_scarlett_master.exe')).ProviderPath }

    # Build: pick from the parameter, else the profile's usual build.
    if (-not $Build) {
        $Build = if ($Profile -eq 'Diagnostic') { 'diag' } else { 'release' }
    }
    $victoryExe = Get-VictoryExe $Build

    $fxDir = Find-FidelityFX

    # -Check: show what would run and stop.
    if ($Check) {
        $fsrLine  = if ($fxDir) { "present ($fxDir)" } else { 'not yet' }
        $fgLine   = if ($framegenOn) { "on, $FrameGen x" } else { 'off' }
        $gameLine = if ($gameExe) { $gameExe } else { 'NOT FOUND' }
        $engLine  = if ($victoryExe) { $victoryExe } else { 'NOT FOUND (build it)' }
        Write-Host "repo:     $repo"
        Write-Host "profile:  $Profile   build: $Build"
        Write-Host "game:     $gameLine"
        Write-Host "engine:   $engLine"
        Write-Host "GPU:      $($sys.GPU)"
        Write-Host "console:  Xbox Series S (fixed)   output: 1920x1080 (fixed)"
        Write-Host "FSR 3:    $fsrLine"
        Write-Host "framegen: $fgLine"
        Write-Host "OS:       $($sys.OS) build $($sys.OSBuild)"
        exit 0
    }

    # Menu (only when no -Profile was given on the command line).
    if (-not $PSBoundParameters.ContainsKey('Profile')) {
        Show-Menu
        $pick = Read-Choice 'Choose [1-6]: ' @('1','2','3','4','5','6')
        switch ($pick) {
            '1' { $Profile = 'Normal' }
            '2' { $Profile = 'Diagnostic'; $Build = 'diag' }
            '3' { $Profile = 'Performance' }
            '4' {
                $fg = Read-Choice 'Frame generation [0=off, 2=2x, 3=3x, 4=4x]: ' @('0','2','3','4')
                $FrameGen = [int]$fg
                $framegenOn = ($FrameGen -ge 2)
                Write-Host "Frame generation set to $FrameGen x."
                $pick = Read-Choice 'Now choose a profile [1-6]: ' @('1','2','3','6')
                switch ($pick) {
                    '1' { $Profile = 'Normal' }
                    '2' { $Profile = 'Diagnostic'; $Build = 'diag' }
                    '3' { $Profile = 'Performance' }
                    '6' { exit 0 }
                }
            }
            '5' {
                # CONFIG CONTROL: the console (Xbox Series S) and the output
                # (1920x1080) are fixed for this rig, so there is nothing to set
                # here. Show the active configuration, then choose a profile.
                $profileSwitches = $Profiles[$Profile]
                $setArgs = Set-LauncherEnvironment $profileSwitches $gameExe $fxDir
                $table = Format-ConfigTable $Profile $profileSwitches $sys $Build $gameExe $fxDir $FrameGen
                $table | ForEach-Object { Write-Host $_ }
                $pick = Read-Choice 'Now choose a profile [1-6]: ' @('1','2','3','6')
                switch ($pick) {
                    '1' { $Profile = 'Normal' }
                    '2' { $Profile = 'Diagnostic'; $Build = 'diag' }
                    '3' { $Profile = 'Performance' }
                    '6' { exit 0 }
                }
            }
            '6' { exit 0 }
        }
    }

    # Re-resolve the engine build: the menu may have changed $Build (e.g. to
    # diag), so recompute the binary from the build actually chosen.
    $victoryExe = Get-VictoryExe $Build

    # Profile switches.
    $profileSwitches = $Profiles[$Profile]
    $setArgs = Set-LauncherEnvironment $profileSwitches $gameExe $fxDir

    # Preflight.
    $errs = Assert-Preflight $sys $victoryExe $Build $gameExe $fxDir $framegenOn
    if ($errs) {
        $errs | ForEach-Object { Write-Host "ERROR: $_"; Write-Log $log "ERROR: $_" }
        exit 1
    }

    # Config table, before the game starts.
    $table = Format-ConfigTable $Profile $profileSwitches $sys $Build $gameExe $fxDir $FrameGen
    $table | ForEach-Object { Write-Host $_; Write-Log $log $_ }
    Write-Host "Launcher log: $($log.Path)"
    Write-Log $log "launcher log: $($log.Path)"

    # Log the full effective configuration (launcher overrides + kept path vars).
    Write-Log $log "profile switches (--set): $(($profileSwitches.GetEnumerator() | ForEach-Object { "$($_.Name)=$($_.Value)" }) -join ' ')"
    Write-Log $log "kept path vars: VICTORY_GAME_DIR=$env:VICTORY_GAME_DIR VICTORY_FIDELITYFX_DIR=$env:VICTORY_FIDELITYFX_DIR"
    Write-Log $log "engine defaults relied on (no override): $($EngineDefaults.Count) switches, snapshot of apps\victory\src\play.rs SETTINGS"
    Write-Log $log "gpu vram: $($sys.GPU_VRAM_GB) GB ($($sys.GPU_VRAM_Note)); the engine reports the console's memory split to the title, not this card's VRAM"

    # Save backup.
    if (-not $NoBackup) {
        if (-not $victoryExe) {
            Write-Host 'victory.exe missing: cannot read the save directory for backup. Skip with -NoBackup.'
            Write-Log $log 'backup skipped: victory.exe missing'
        } else {
            $src = Get-DataDir $victoryExe
            if (-not $src) {
                Write-Host 'Could not determine the save directory for backup. Skip with -NoBackup.'
                Write-Log $log 'backup skipped: data_dir not found'
            } elseif (-not (Backup-Saves $src $log)) {
                exit 1
            }
        }
    } else {
        Write-Log $log 'backup skipped by request (-NoBackup)'
    }

    # Launch.
    $code = Start-Game $victoryExe $gameExe $FrameGen $FgType $Fps $setArgs $log
    Write-Log $log "launcher exit code: $code"
    exit $code
}
catch {
    Write-Host "Launcher error: $($_.Exception.Message)"
    if ($log) { Write-Log $log "FATAL: $($_.Exception.Message)" }
    exit 1
}
finally {
    Reset-Encoding
    if ($log) { $log.Writer.Dispose() }
}
