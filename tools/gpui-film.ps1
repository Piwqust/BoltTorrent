# Frame-by-frame pictures of the GPUI window (bolttorrent.exe) while a short script plays: to see
# how something moves without anything appearing on screen. The program films itself: it runs
# with --offscreen (window parked off screen, no focus, no taskbar button), plays --act and
# grabs the window with PrintWindow as fast as it can between --film-span's ends. Then
# film_sheet.py lays the frames out on a contact sheet and joins them into an .mp4.
#
#   tools\gpui-film.ps1 -Name settings-open -Act "600 open settings; 1500 close" -Span 500-2000
#   tools\gpui-film.ps1 -Name menu -Act "800 menu 400,420; 1600 key escape" -Slow 3 -Flags "--look classic"
#   tools\gpui-film.ps1 -Name dialog -Act "600 open remove" -Crop 300,200,900,600
#
# Pointer acts are in logical pixels of the window (1200x820 by default). -Slow stretches the
# window's own animations (motion::d), so the frames land closer together in animation time;
# the sheet and the video show animation time (wall time / slow).
param(
    [string]$Exe = (Join-Path $PSScriptRoot "..\dist\bolttorrent.exe"),
    [string]$Out = (Join-Path $env:TEMP "bolttorrent-film"),
    [Parameter(Mandatory = $true)][string]$Name,
    [string]$Act = "",
    [string]$Span = "0-2500",
    [double]$Slow = 1,
    # Extra flags, as on the command line: "--look classic --mode intake --theme light".
    [string]$Flags = "",
    [int]$Width = 1200,
    [int]$Height = 820,
    [ValidateSet("en", "ru")][string]$Lang = "ru",
    # x,y,w,h in the frames' pixels: the sheet and video show only this part.
    [string]$Crop = "",
    # Frames on the sheet (evenly picked); 0: all.
    [int]$Sheet = 16,
    [int]$TimeoutSec = 90
)
$ErrorActionPreference = "Stop"
if (-not (Test-Path $Exe)) { throw "$Exe not found: build it with cargo build -p bolttorrent-desktop" }
$dir = Join-Path $Out $Name
if (Test-Path $dir) { Get-ChildItem $dir -Filter "f*.png" | Remove-Item }
New-Item -ItemType Directory -Force $dir | Out-Null
$dir = (Resolve-Path $dir).Path

$flagList = @("--demo", "--offscreen", "--film", $dir, "--film-span", $Span,
    "--size", "${Width}x${Height}", "--lang", $Lang, "--slow", "$Slow")
if ($Act) { $flagList += @("--act", $Act) }
if ($Flags -notmatch "--look") { $flagList += @("--look", "tablo") }
if ($Flags -notmatch "--layout") { $flagList += @("--layout", "default") }
$argLine = ($flagList | ForEach-Object { if ($_ -match '\s') { '"' + $_ + '"' } else { $_ } }) -join " "
if ($Flags) { $argLine += " " + $Flags }

$p = Start-Process -FilePath $Exe -ArgumentList $argLine -WindowStyle Hidden -PassThru
$null = $p.Handle
if (-not $p.WaitForExit($TimeoutSec * 1000)) {
    Stop-Process -Id $p.Id -Force
    throw "FAIL $Name (no frames after $TimeoutSec s; stopped process $($p.Id))"
}
if ($p.ExitCode -ne 0) { throw "FAIL $Name (exit $($p.ExitCode))" }
$n = (Get-ChildItem $dir -Filter "f*.png").Count
if ($n -eq 0) { throw "FAIL $Name (no frames)" }

$py = @("-3.12", "-I", (Join-Path $PSScriptRoot "film_sheet.py"), $dir, "--slow", "$Slow", "--sheet", "$Sheet")
if ($Crop) { $py += @("--crop", $Crop) }
& py @py
if ($LASTEXITCODE -ne 0) { throw "FAIL $Name (film_sheet.py)" }
Write-Host "ok   $Name ($n frames) -> $dir"
