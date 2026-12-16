# Pictures of the installer window's screens, taken off screen: the window is created hidden,
# parked outside every monitor and photographed with PrintWindow; nothing shows, nothing takes the
# focus, nothing is installed (the screens show sample data, the computer is not looked at).
#
#   tools\setup-shots.ps1                                  # every screen, ru and en, dark and light
#   tools\setup-shots.ps1 -Only welcome,done -Lang ru -Theme dark
#   tools\setup-shots.ps1 -Exe D:\x\bolttorrent-setup.exe -Out D:\shots
#
# The screens are the ones `bolttorrent-setup.exe --list-screens` names (flows.md codes: I1 … E7).
# Files: <Out>\<screen>-<lang>-<theme>.png. Call it as `& ...\setup-shots.ps1 -Only a,b` so the
# comma list stays an array. -Parallel: how many windows are photographed at once.
param(
    [string]$Exe,
    [string]$Out,
    [ValidateSet("ru", "en", "both")][string]$Lang = "both",
    [ValidateSet("dark", "light", "both")][string]$Theme = "both",
    [string[]]$Only,
    [int]$Parallel = 4
)
$ErrorActionPreference = "Stop"
$root = (Resolve-Path (Join-Path $PSScriptRoot "..")).Path
if (-not $Exe) { $Exe = Join-Path $root "dist\bolttorrent-setup.exe" }
if (-not $Out) { $Out = Join-Path $root "docs\screenshots\setup" }
if (-not (Test-Path $Exe)) { throw "no setup at $Exe (tools\make-setup.ps1 builds it)" }
New-Item -ItemType Directory -Force $Out | Out-Null

# the screens the exe knows (a windowed program: its list comes through a file)
$list = Join-Path $env:TEMP "bolttorrent-setup-screens-$PID.txt"
$p = Start-Process -FilePath $Exe -ArgumentList "--list-screens" -WindowStyle Hidden -PassThru -Wait -RedirectStandardOutput $list
$screens = @(Get-Content $list -Encoding UTF8 | ForEach-Object { ($_ -split "`t")[0] } | Where-Object { $_ })
Remove-Item $list -ErrorAction SilentlyContinue
if (-not $screens) { throw "$Exe --list-screens said nothing (exit $($p.ExitCode))" }
if ($Only) { $screens = $Only }
$langs = if ($Lang -eq "both") { @("ru", "en") } else { @($Lang) }
$themes = if ($Theme -eq "both") { @("dark", "light") } else { @($Theme) }

$jobs = foreach ($l in $langs) { foreach ($t in $themes) { foreach ($s in $screens) { [pscustomobject]@{ s = $s; l = $l; t = $t } } } }
$failed = 0
$running = @()
function Wait-One {
    param([array]$set)
    $done = $set | Where-Object { $_.p.HasExited } | Select-Object -First 1
    if (-not $done) {
        $first = $set[0]
        if (-not $first.p.WaitForExit(30000)) {
            # only the process this script started, by its id
            Stop-Process -Id $first.p.Id -Force
            Write-Warning "$($first.name): no picture within 30 s"
            $script:failed++
            return $first
        }
        $done = $first
    }
    if ($done.p.ExitCode -ne 0 -or -not (Test-Path $done.png)) {
        Write-Warning "$($done.name): exit code $($done.p.ExitCode)"
        $script:failed++
    } else {
        Write-Host "saved $($done.png)"
    }
    return $done
}
foreach ($j in $jobs) {
    while ($running.Count -ge $Parallel) {
        $d = Wait-One $running
        $running = @($running | Where-Object { $_ -ne $d })
    }
    $png = Join-Path $Out "$($j.s)-$($j.l)-$($j.t).png"
    $proc = Start-Process -FilePath $Exe -WindowStyle Hidden -PassThru -ArgumentList @(
        "--offscreen", "--shot", "`"$png`"", "--screen", $j.s, "--lang", $j.l, "--theme", $j.t)
    $null = $proc.Handle
    $running += [pscustomobject]@{ p = $proc; png = $png; name = "$($j.s) ($($j.l), $($j.t))" }
}
while ($running.Count) {
    $d = Wait-One $running
    $running = @($running | Where-Object { $_ -ne $d })
}
if ($failed) { exit 1 }
