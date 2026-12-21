# The pictures and short films of one release, off screen, into docs\media\releases\<version>.
# Every version has its own: tools\release-art\<version>\media.psd1 says what to photograph in the demo window,
# cards.html beside it lays that out (its cover is drawn for this version alone). docs\RELEASING.md has the whole story.
#
#   tools\release-media.ps1 -Version 2.4.0                      # everything
#   tools\release-media.ps1 -Version 2.4.0 -Only cover,stats
#   tools\release-media.ps1 -Version 2.4.0 -Reuse               # draw the cards again from the shots already in -Work
#
# Pictures of the Mac's window are taken there (tools/mac/shots.sh, <version>/mac-views) and put into -Work first.
# Needs Python 3.12 with Pillow and numpy, ffmpeg on PATH, Edge; for trophies also rlottie-python.
param(
    [Parameter(Mandatory = $true)][string]$Version,
    [string]$Exe,   # dist\bolttorrent.exe
    [string[]]$Only = @(),
    [string]$Work,
    [switch]$Reuse
)
$ErrorActionPreference = "Stop"
# powershell.exe -File hands "cover,stats" over as one word
$Only = @($Only | ForEach-Object { $_ -split "," })
$root = (Resolve-Path (Join-Path $PSScriptRoot "..")).Path
if (-not $Exe) { $Exe = Join-Path $root "dist\bolttorrent.exe" }
$art = Join-Path $PSScriptRoot "release-art\$Version"
if (-not (Test-Path "$art\cards.html")) { throw "no tools\release-art\$Version\cards.html: this version has no pictures yet (docs\RELEASING.md)" }
if (-not $Work) { $Work = Join-Path $env:TEMP "bolttorrent-release-$Version" }
$Exe, $Work = $Exe, $Work | ForEach-Object { $ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath($_) }
$media = Import-PowerShellDataFile "$art\media.psd1"
$utf8 = New-Object Text.UTF8Encoding $false

# A profile of its own, so nobody's settings show in the pictures (as in tools\readme-media.ps1).
$clean = Join-Path $Work "profile"
New-Item -ItemType Directory -Force (Join-Path $clean "bolttorrent") | Out-Null
[IO.File]::WriteAllText((Join-Path $clean "bolttorrent\window.json"),
    '{"appearance":{"tablo_dark":"night","tablo_light":"paper","classic_dark":"classic-dark","classic_light":"classic-light"}}')
$appData = $env:APPDATA
$env:APPDATA = $clean
# paths in media.psd1 (a layout, a .torrent) are from the repository's folder
Push-Location $root
try {
    if (-not $Reuse) {
        if (-not (Test-Path $Exe)) { throw "$Exe not found: build it with cargo build --release -p bolttorrent-desktop" }
        $program = (Resolve-Path $Exe).Path
        $sizes = @{}
        foreach ($n in $media.Stills.Keys) {
            $size, $view = if ($media.Stills[$n] -match '^(\d+x\d+)\|(.*)$') { $Matches[1], $Matches[2] } else { "1200x800", $media.Stills[$n] }
            if (-not $sizes[$size]) { $sizes[$size] = [ordered]@{} }
            $sizes[$size][$n] = $view
        }
        foreach ($s in $sizes.Keys) {
            $w, $h = $s -split "x"
            & "$PSScriptRoot\gpui-shots.ps1" -Exe $program -Out $Work -Lang en -Width $w -Height $h -Extra $sizes[$s] -Only @($sizes[$s].Keys)
        }
    }
    $films = @{}
    foreach ($n in $media.Films.Keys) {
        $f = $media.Films[$n]
        $films[$n] = @{ pointer = [string]$f.Pointer }
        if ($Reuse) { continue }
        $flags = $f.Flags
        $w, $h = $(if ($f.Size) { $f.Size } else { "1120x740" }) -split "x"
        if ($f.Text) {
            $look = Join-Path $Work "text-$($f.Text).json"
            [IO.File]::WriteAllText($look, "{`"text_size`":$($f.Text)}", $utf8)
            $flags += " --appearance `"$look`""
        }
        & "$PSScriptRoot\gpui-film.ps1" -Exe $program -Out "$Work\films" -Name $n -Lang en -Width $w -Height $h -Span $f.Span -Sheet 8 -Act $f.Act -Flags $flags
    }
    [IO.File]::WriteAllText("$Work\films.json", ($films | ConvertTo-Json -Depth 4), $utf8)
    & py -3.12 -I -X utf8 "$PSScriptRoot\release-art\render.py" $Version --work $Work --out "$root\docs\media\releases\$Version" "--only=$($Only -join ",")"
    if ($LASTEXITCODE) { throw "render.py failed" }
} finally { $env:APPDATA = $appData; Pop-Location }
